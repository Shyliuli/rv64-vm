use crate::host::HostContext;
/// CPU 模块
/// 实现 RISC-V RV64IMFD 的 CPU 核心
use crate::instruction::{decode, decode_compressed, Instruction};
use crate::memory::Memory;
use crate::syscall;

/// FCLASS 辅助函数（单精度）
fn fclass_f32(bits: u32) -> u64 {
    let sign = (bits >> 31) & 1;
    let exp = (bits >> 23) & 0xFF;
    let frac = bits & 0x7F_FFFF;

    if exp == 0xFF {
        if frac == 0 {
            if sign == 1 {
                1 << 0
            } else {
                1 << 7
            } // ±Inf
        } else if (frac >> 22) & 1 == 0 {
            1 << 8 // signaling NaN
        } else {
            1 << 9 // quiet NaN
        }
    } else if exp == 0 {
        if frac == 0 {
            if sign == 1 {
                1 << 3
            } else {
                1 << 4
            } // ±0
        } else {
            if sign == 1 {
                1 << 2
            } else {
                1 << 5
            } // subnormal
        }
    } else {
        if sign == 1 {
            1 << 1
        } else {
            1 << 6
        } // normal
    }
}

/// FCLASS 辅助函数（双精度）
fn fclass_f64(bits: u64) -> u64 {
    let sign = (bits >> 63) & 1;
    let exp = (bits >> 52) & 0x7FF;
    let frac = bits & 0xF_FFFF_FFFF_FFFF;

    if exp == 0x7FF {
        if frac == 0 {
            if sign == 1 {
                1 << 0
            } else {
                1 << 7
            }
        } else if (frac >> 51) & 1 == 0 {
            1 << 8
        } else {
            1 << 9
        }
    } else if exp == 0 {
        if frac == 0 {
            if sign == 1 {
                1 << 3
            } else {
                1 << 4
            }
        } else {
            if sign == 1 {
                1 << 2
            } else {
                1 << 5
            }
        }
    } else {
        if sign == 1 {
            1 << 1
        } else {
            1 << 6
        }
    }
}

/// 指令缓存大小（必须是 2 的幂）- 256K 条目
const ICACHE_SIZE: usize = 262144;
const ICACHE_MASK: usize = ICACHE_SIZE - 1;

/// 指令缓存条目
#[derive(Clone, Copy)]
struct ICacheEntry {
    pc: u64,
    inst: Instruction,
    len: u8,
}

/// CPU 停止原因
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuState {
    /// 正常运行中
    Running,
    /// 遇到 ecall，需要处理系统调用
    Ecall,
    Halt,
}

pub struct Cpu {
    /// 32 个通用寄存器 x0-x31
    regs: [u64; 32],
    /// 32 个浮点寄存器 f0-f31（用 u64 存储位模式）
    fregs: [u64; 32],
    /// 程序计数器
    pc: u64,
    /// 指令缓存（直接映射）
    icache: Vec<ICacheEntry>,
    /// CPU 状态
    pub state: CpuState,
    /// CSR: cycle 计数器（每条指令 +1）
    csr_cycle: u64,
    /// CSR: instret 计数器（每条指令 +1）
    csr_instret: u64,
}

impl Cpu {
    pub fn new() -> Self {
        // 初始化缓存，使用无效的 PC (u64::MAX) 表示空条目
        let empty_entry = ICacheEntry {
            pc: u64::MAX,
            inst: Instruction::Add {
                rd: 0,
                rs1: 0,
                rs2: 0,
            }, // 占位
            len: 4,
        };
        Self {
            regs: [0; 32],
            fregs: [0; 32],
            pc: 0,
            icache: vec![empty_entry; ICACHE_SIZE],
            state: CpuState::Running,
            csr_cycle: 0,
            csr_instret: 0,
        }
    }

    /// 读取寄存器
    pub fn read_reg(&self, idx: usize) -> u64 {
        self.regs[idx]
    }

    /// 写入寄存器（x0 写入会被忽略）
    pub fn write_reg(&mut self, idx: usize, value: u64) {
        if idx != 0 {
            self.regs[idx] = value;
        }
    }

    /// 读取 CSR 寄存器
    /// 支持用户模式可读的 CSR：cycle, time, instret, 浮点 CSR
    fn read_csr(&self, csr: u32) -> u64 {
        match csr {
            // 浮点 CSR
            0x001 => 0, // fflags (浮点异常标志，简化实现返回 0)
            0x002 => 0, // frm (浮点舍入模式，0 = RNE 最近偶数舍入)
            0x003 => 0, // fcsr (fflags | frm << 5)
            // 性能计数器
            0xC00 => self.csr_cycle, // cycle
            0xC01 => {
                // time (lazy: 返回当前时间纳秒)
                let mut ts = libc::timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                };
                unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
                (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
            }
            0xC02 => self.csr_instret, // instret
            0xC80 => self.csr_cycle,   // cycleh (RV32 高 32 位，RV64 等同 cycle)
            0xC81 => {
                // timeh
                let mut ts = libc::timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                };
                unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
                ((ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)) >> 32
            }
            0xC82 => self.csr_instret, // instreth
            _ => {
                log::warn!("读取未知 CSR: {:#x}", csr);
                0
            }
        }
    }

    /// 读取浮点寄存器为 f32
    fn read_freg_f32(&self, idx: usize) -> f32 {
        f32::from_bits(self.fregs[idx] as u32)
    }

    /// 写入浮点寄存器（f32，NaN-boxing）
    fn write_freg_f32(&mut self, idx: usize, value: f32) {
        // NaN-boxing: 高 32 位全 1
        self.fregs[idx] = 0xFFFF_FFFF_0000_0000 | (value.to_bits() as u64);
    }

    /// 读取浮点寄存器为 f64
    fn read_freg_f64(&self, idx: usize) -> f64 {
        f64::from_bits(self.fregs[idx])
    }

    /// 写入浮点寄存器（f64）
    fn write_freg_f64(&mut self, idx: usize, value: f64) {
        self.fregs[idx] = value.to_bits();
    }

    /// 获取 PC
    pub fn pc(&self) -> u64 {
        self.pc
    }

    /// 设置 PC
    pub fn set_pc(&mut self, pc: u64) {
        self.pc = pc;
    }

    /// 执行指令，返回执行的指令数（0 表示停止）
    /// 当指令在缓存中时，会连续执行后续缓存指令，直到缓存未命中或 PC 被改变

    pub fn step(&mut self, mem: &mut Memory) -> u64 {
        let mut count = 0u64;
        loop {
            let current_pc = self.pc;

            // 查找指令缓存
            let cache_idx = (current_pc as usize >> 1) & ICACHE_MASK;
            let (inst, inst_len) = if self.icache[cache_idx].pc == current_pc {
                (self.icache[cache_idx].inst, self.icache[cache_idx].len)
            } else {
                //缓存机制：直接覆盖
                let inst16 = mem.read_16(current_pc);
                let (inst, inst_len) = if inst16 & 0b11 != 0b11 {
                    (decode_compressed(inst16), 2u8)
                } else {
                    let inst_word = mem.read_32(current_pc);
                    (decode(inst_word), 4u8)
                };
                self.icache[cache_idx] = ICacheEntry {
                    pc: current_pc,
                    inst,
                    len: inst_len,
                };
                (inst, inst_len)
            };

            self.pc += inst_len as u64;
            count += 1;

            // 更新 CSR 计数器
            self.csr_cycle += 1;
            self.csr_instret += 1;

            let continue_exec = self.execute(inst, current_pc, mem);

            if !continue_exec {
                return count;
            }

            // 如果 PC 被改变了（分支/跳转），退出循环
            if self.pc != current_pc + inst_len as u64 {
                break;
            }

            // 检查下一条指令是否在缓存中，不在则退出
            let next_cache_idx = (self.pc as usize >> 1) & ICACHE_MASK;
            if self.icache[next_cache_idx].pc != self.pc {
                break;
            }
        }
        count
    }

    /// 执行指令
    /// current_pc: 当前指令的 PC（用于 AUIPC, JAL, 分支等）
    fn execute(&mut self, inst: Instruction, current_pc: u64, mem: &mut Memory) -> bool {
        match inst {
            // ========== R-type ==========
            Instruction::Add { rd, rs1, rs2 } => {
                let result = self.read_reg(rs1).wrapping_add(self.read_reg(rs2));
                self.write_reg(rd, result);
            }
            Instruction::Sub { rd, rs1, rs2 } => {
                let result = self.read_reg(rs1).wrapping_sub(self.read_reg(rs2));
                self.write_reg(rd, result);
            }
            Instruction::And { rd, rs1, rs2 } => {
                let result = self.read_reg(rs1) & self.read_reg(rs2);
                self.write_reg(rd, result);
            }
            Instruction::Or { rd, rs1, rs2 } => {
                let result = self.read_reg(rs1) | self.read_reg(rs2);
                self.write_reg(rd, result);
            }
            Instruction::Xor { rd, rs1, rs2 } => {
                let result = self.read_reg(rs1) ^ self.read_reg(rs2);
                self.write_reg(rd, result);
            }
            Instruction::Sll { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b11_1111; // RV64 取低 6 位
                let result = self.read_reg(rs1) << shamt;
                self.write_reg(rd, result);
            }
            Instruction::Srl { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b11_1111;
                let result = self.read_reg(rs1) >> shamt;
                self.write_reg(rd, result);
            }
            Instruction::Sra { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b11_1111;
                let result = ((self.read_reg(rs1) as i64) >> shamt) as u64;
                self.write_reg(rd, result);
            }
            Instruction::Slt { rd, rs1, rs2 } => {
                let val1 = self.read_reg(rs1) as i64;
                let val2 = self.read_reg(rs2) as i64;
                let result = if val1 < val2 { 1 } else { 0 };
                self.write_reg(rd, result);
            }
            Instruction::Sltu { rd, rs1, rs2 } => {
                let result = if self.read_reg(rs1) < self.read_reg(rs2) {
                    1
                } else {
                    0
                };
                self.write_reg(rd, result);
            }

            // ========== RV64I R-type 32位运算 ==========
            Instruction::Addw { rd, rs1, rs2 } => {
                let result = (self.read_reg(rs1) as i32).wrapping_add(self.read_reg(rs2) as i32);
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Subw { rd, rs1, rs2 } => {
                let result = (self.read_reg(rs1) as i32).wrapping_sub(self.read_reg(rs2) as i32);
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Sllw { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b1_1111; // 取低 5 位
                let result = (self.read_reg(rs1) as u32) << shamt;
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::Srlw { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b1_1111;
                let result = (self.read_reg(rs1) as u32) >> shamt;
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::Sraw { rd, rs1, rs2 } => {
                let shamt = self.read_reg(rs2) & 0b1_1111;
                let result = (self.read_reg(rs1) as i32) >> shamt;
                self.write_reg(rd, result as i64 as u64);
            }

            // ========== I-type 立即数运算 ==========
            Instruction::Addi { rd, rs1, imm } => {
                let result = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                self.write_reg(rd, result);
            }
            Instruction::Andi { rd, rs1, imm } => {
                let result = self.read_reg(rs1) & (imm as u64);
                self.write_reg(rd, result);
            }
            Instruction::Ori { rd, rs1, imm } => {
                let result = self.read_reg(rs1) | (imm as u64);
                self.write_reg(rd, result);
            }
            Instruction::Xori { rd, rs1, imm } => {
                let result = self.read_reg(rs1) ^ (imm as u64);
                self.write_reg(rd, result);
            }
            Instruction::Slti { rd, rs1, imm } => {
                let result = if (self.read_reg(rs1) as i64) < imm {
                    1
                } else {
                    0
                };
                self.write_reg(rd, result);
            }
            Instruction::Sltiu { rd, rs1, imm } => {
                let result = if self.read_reg(rs1) < (imm as u64) {
                    1
                } else {
                    0
                };
                self.write_reg(rd, result);
            }
            Instruction::Slli { rd, rs1, shamt } => {
                let result = self.read_reg(rs1) << shamt;
                self.write_reg(rd, result);
            }
            Instruction::Srli { rd, rs1, shamt } => {
                let result = self.read_reg(rs1) >> shamt;
                self.write_reg(rd, result);
            }
            Instruction::Srai { rd, rs1, shamt } => {
                let result = ((self.read_reg(rs1) as i64) >> shamt) as u64;
                self.write_reg(rd, result);
            }

            // ========== RV64I I-type 32位立即数运算 ==========
            Instruction::Addiw { rd, rs1, imm } => {
                let result = (self.read_reg(rs1) as i32).wrapping_add(imm as i32);
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Slliw { rd, rs1, shamt } => {
                let result = (self.read_reg(rs1) as u32) << shamt;
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::Srliw { rd, rs1, shamt } => {
                let result = (self.read_reg(rs1) as u32) >> shamt;
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::Sraiw { rd, rs1, shamt } => {
                let result = (self.read_reg(rs1) as i32) >> shamt;
                self.write_reg(rd, result as i64 as u64);
            }

            // ========== I-type Load ==========
            Instruction::Lb { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_8(addr) as i8 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lh { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_16(addr) as i16 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lw { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_32(addr) as i32 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Ld { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_64(addr);
                self.write_reg(rd, data);
            }
            Instruction::Lbu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_8(addr) as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lhu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_16(addr) as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lwu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_32(addr) as u64;
                self.write_reg(rd, data);
            }

            // ========== S-type Store ==========
            Instruction::Sb { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let value = (self.read_reg(rs2) & 0xFF) as u8;
                mem.write_8(addr, value);
            }
            Instruction::Sh { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let value = (self.read_reg(rs2) & 0xFFFF) as u16;
                mem.write_16(addr, value);
            }
            Instruction::Sw { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let value = (self.read_reg(rs2) & 0xFFFF_FFFF) as u32;
                mem.write_32(addr, value);
            }
            Instruction::Sd { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                mem.write_64(addr, self.read_reg(rs2));
            }

            // ========== B-type 分支 ==========
            Instruction::Beq { rs1, rs2, imm } => {
                if self.read_reg(rs1) == self.read_reg(rs2) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }
            Instruction::Bne { rs1, rs2, imm } => {
                if self.read_reg(rs1) != self.read_reg(rs2) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }
            Instruction::Blt { rs1, rs2, imm } => {
                if (self.read_reg(rs1) as i64) < (self.read_reg(rs2) as i64) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }
            Instruction::Bge { rs1, rs2, imm } => {
                if (self.read_reg(rs1) as i64) >= (self.read_reg(rs2) as i64) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }
            Instruction::Bltu { rs1, rs2, imm } => {
                if self.read_reg(rs1) < self.read_reg(rs2) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }
            Instruction::Bgeu { rs1, rs2, imm } => {
                if self.read_reg(rs1) >= self.read_reg(rs2) {
                    self.pc = (current_pc as i64).wrapping_add(imm) as u64;
                }
            }

            // ========== J-type 跳转 ==========
            Instruction::Jal { rd, imm } => {
                self.write_reg(rd, self.pc);
                self.pc = (current_pc as i64).wrapping_add(imm) as u64;
            }

            // ========== U-type ==========
            Instruction::Lui { rd, imm } => {
                // imm 已经是左移 12 位后的值
                self.write_reg(rd, imm as u64);
            }
            Instruction::Auipc { rd, imm } => {
                let result = (current_pc as i64).wrapping_add(imm) as u64;
                self.write_reg(rd, result);
            }

            // ========== I-type JALR ==========
            Instruction::Jalr { rd, rs1, imm } => {
                // 保存返回地址
                let return_addr = self.pc;
                // 计算目标地址，最低位清零
                let target = ((self.read_reg(rs1) as i64).wrapping_add(imm) as u64) & !1;
                self.write_reg(rd, return_addr);
                self.pc = target;
            }

            // ========== M 扩展 ==========
            Instruction::Mul { rd, rs1, rs2 } => {
                // 低 64 位（wrapping 乘法）
                let result = self.read_reg(rs1).wrapping_mul(self.read_reg(rs2));
                self.write_reg(rd, result);
            }
            Instruction::Mulh { rd, rs1, rs2 } => {
                // 高 64 位（有符号×有符号）
                let a = self.read_reg(rs1) as i64 as i128;
                let b = self.read_reg(rs2) as i64 as i128;
                let result = ((a * b) >> 64) as u64;
                self.write_reg(rd, result);
            }
            Instruction::Mulhsu { rd, rs1, rs2 } => {
                // 高 64 位（有符号×无符号）
                let a = self.read_reg(rs1) as i64 as i128;
                let b = self.read_reg(rs2) as u128 as i128;
                let result = ((a * b) >> 64) as u64;
                self.write_reg(rd, result);
            }
            Instruction::Mulhu { rd, rs1, rs2 } => {
                // 高 64 位（无符号×无符号）
                let a = self.read_reg(rs1) as u128;
                let b = self.read_reg(rs2) as u128;
                let result = ((a * b) >> 64) as u64;
                self.write_reg(rd, result);
            }
            Instruction::Div { rd, rs1, rs2 } => {
                // 有符号除法
                let a = self.read_reg(rs1) as i64;
                let b = self.read_reg(rs2) as i64;
                let result = if b == 0 {
                    u64::MAX // 除以 0 返回 -1
                } else if a == i64::MIN && b == -1 {
                    a as u64 // 溢出情况：返回被除数
                } else {
                    (a / b) as u64
                };
                self.write_reg(rd, result);
            }
            Instruction::Divu { rd, rs1, rs2 } => {
                // 无符号除法
                let a = self.read_reg(rs1);
                let b = self.read_reg(rs2);
                let result = if b == 0 { u64::MAX } else { a / b };
                self.write_reg(rd, result);
            }
            Instruction::Rem { rd, rs1, rs2 } => {
                // 有符号取余
                let a = self.read_reg(rs1) as i64;
                let b = self.read_reg(rs2) as i64;
                let result = if b == 0 {
                    a as u64 // 除以 0 返回被除数
                } else if a == i64::MIN && b == -1 {
                    0 // 溢出情况：返回 0
                } else {
                    (a % b) as u64
                };
                self.write_reg(rd, result);
            }
            Instruction::Remu { rd, rs1, rs2 } => {
                // 无符号取余
                let a = self.read_reg(rs1);
                let b = self.read_reg(rs2);
                let result = if b == 0 { a } else { a % b };
                self.write_reg(rd, result);
            }

            // ========== M 扩展 32位变体 ==========
            Instruction::Mulw { rd, rs1, rs2 } => {
                let result = (self.read_reg(rs1) as i32).wrapping_mul(self.read_reg(rs2) as i32);
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Divw { rd, rs1, rs2 } => {
                let a = self.read_reg(rs1) as i32;
                let b = self.read_reg(rs2) as i32;
                let result = if b == 0 {
                    -1i32
                } else if a == i32::MIN && b == -1 {
                    a
                } else {
                    a / b
                };
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Divuw { rd, rs1, rs2 } => {
                let a = self.read_reg(rs1) as u32;
                let b = self.read_reg(rs2) as u32;
                let result = if b == 0 { u32::MAX } else { a / b };
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::Remw { rd, rs1, rs2 } => {
                let a = self.read_reg(rs1) as i32;
                let b = self.read_reg(rs2) as i32;
                let result = if b == 0 {
                    a
                } else if a == i32::MIN && b == -1 {
                    0
                } else {
                    a % b
                };
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::Remuw { rd, rs1, rs2 } => {
                let a = self.read_reg(rs1) as u32;
                let b = self.read_reg(rs2) as u32;
                let result = if b == 0 { a } else { a % b };
                self.write_reg(rd, result as i32 as i64 as u64);
            }

            // ========== SYSTEM ==========
            Instruction::Ecall => {
                // 遇到 ecall，设置状态并暂停执行
                self.state = CpuState::Ecall;
                return false;
            }

            Instruction::Ebreak => {
                log::info!("EBREAK at PC={:#x}, halting", self.pc - 2);
                self.state = CpuState::Halt;
                return false;
            }

            // ========== CSR 指令 ==========
            Instruction::Csrrs { rd, rs1, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                // 如果 rs1 != 0，则 csr |= rs1（用户模式 CSR 只读，忽略写入）
                let _ = rs1;
            }
            Instruction::Csrrw { rd, rs1, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                // csr = rs1（用户模式 CSR 只读，忽略写入）
                let _ = rs1;
            }
            Instruction::Csrrc { rd, rs1, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                // csr &= ~rs1（用户模式 CSR 只读，忽略写入）
                let _ = rs1;
            }
            Instruction::Csrrsi { rd, uimm, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                let _ = uimm;
            }
            Instruction::Csrrwi { rd, uimm, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                let _ = uimm;
            }
            Instruction::Csrrci { rd, uimm, csr } => {
                let val = self.read_csr(csr);
                self.write_reg(rd, val);
                let _ = uimm;
            }

            // ========== A 扩展（原子操作）==========
            // 单核模拟器中，LR/SC 可以简化实现：LR 总是成功加载，SC 总是成功存储
            Instruction::LrW { rd, rs1 } => {
                let addr = self.read_reg(rs1);
                let data = mem.read_32(addr) as i32 as i64 as u64;
                self.write_reg(rd, data);
                // 记录保留地址（简化实现：单核不需要真正跟踪）
            }
            Instruction::ScW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let value = self.read_reg(rs2) as u32;
                mem.write_32(addr, value);
                self.write_reg(rd, 0); // 0 表示成功
            }
            Instruction::LrD { rd, rs1 } => {
                let addr = self.read_reg(rs1);
                let data = mem.read_64(addr);
                self.write_reg(rd, data);
            }
            Instruction::ScD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let value = self.read_reg(rs2);
                mem.write_64(addr, value);
                self.write_reg(rd, 0); // 0 表示成功
            }
            // AMO 指令：原子地读取-修改-写入
            Instruction::AmoswapW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr) as i32 as i64 as u64;
                mem.write_32(addr, self.read_reg(rs2) as u32);
                self.write_reg(rd, old);
            }
            Instruction::AmoaddW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old.wrapping_add(self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            Instruction::AmoxorW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old ^ (self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            Instruction::AmoandW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old & (self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            Instruction::AmoorW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old | (self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            Instruction::AmominW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr) as i32;
                let new = old.min(self.read_reg(rs2) as i32);
                mem.write_32(addr, new as u32);
                self.write_reg(rd, old as i64 as u64);
            }
            Instruction::AmomaxW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr) as i32;
                let new = old.max(self.read_reg(rs2) as i32);
                mem.write_32(addr, new as u32);
                self.write_reg(rd, old as i64 as u64);
            }
            Instruction::AmominuW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old.min(self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            Instruction::AmomaxuW { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_32(addr);
                let new = old.max(self.read_reg(rs2) as u32);
                mem.write_32(addr, new);
                self.write_reg(rd, old as i32 as i64 as u64);
            }
            // 64 位 AMO
            Instruction::AmoswapD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                mem.write_64(addr, self.read_reg(rs2));
                self.write_reg(rd, old);
            }
            Instruction::AmoaddD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old.wrapping_add(self.read_reg(rs2));
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::AmoxorD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old ^ self.read_reg(rs2);
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::AmoandD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old & self.read_reg(rs2);
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::AmoorD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old | self.read_reg(rs2);
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::AmominD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr) as i64;
                let new = old.min(self.read_reg(rs2) as i64);
                mem.write_64(addr, new as u64);
                self.write_reg(rd, old as u64);
            }
            Instruction::AmomaxD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr) as i64;
                let new = old.max(self.read_reg(rs2) as i64);
                mem.write_64(addr, new as u64);
                self.write_reg(rd, old as u64);
            }
            Instruction::AmominuD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old.min(self.read_reg(rs2));
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::AmomaxuD { rd, rs1, rs2 } => {
                let addr = self.read_reg(rs1);
                let old = mem.read_64(addr);
                let new = old.max(self.read_reg(rs2));
                mem.write_64(addr, new);
                self.write_reg(rd, old);
            }
            Instruction::Fence => {
                // 单核模拟器中，FENCE 是空操作
            }

            // ========== F 扩展（单精度浮点）==========
            Instruction::Flw { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_32(addr);
                self.write_freg_f32(rd, f32::from_bits(data));
            }
            Instruction::Fsw { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let value = self.read_freg_f32(rs2).to_bits();
                mem.write_32(addr, value);
            }
            Instruction::FaddS { rd, rs1, rs2 } => {
                let result = self.read_freg_f32(rs1) + self.read_freg_f32(rs2);
                self.write_freg_f32(rd, result);
            }
            Instruction::FsubS { rd, rs1, rs2 } => {
                let result = self.read_freg_f32(rs1) - self.read_freg_f32(rs2);
                self.write_freg_f32(rd, result);
            }
            Instruction::FmulS { rd, rs1, rs2 } => {
                let result = self.read_freg_f32(rs1) * self.read_freg_f32(rs2);
                self.write_freg_f32(rd, result);
            }
            Instruction::FdivS { rd, rs1, rs2 } => {
                let result = self.read_freg_f32(rs1) / self.read_freg_f32(rs2);
                self.write_freg_f32(rd, result);
            }
            Instruction::FsqrtS { rd, rs1 } => {
                let result = self.read_freg_f32(rs1).sqrt();
                self.write_freg_f32(rd, result);
            }
            Instruction::FsgnjS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let result = a.copysign(b);
                self.write_freg_f32(rd, result);
            }
            Instruction::FsgnjnS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let result = a.copysign(-b);
                self.write_freg_f32(rd, result);
            }
            Instruction::FsgnjxS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1).to_bits();
                let b = self.read_freg_f32(rs2).to_bits();
                let result = f32::from_bits(a ^ (b & 0x8000_0000));
                self.write_freg_f32(rd, result);
            }
            Instruction::FminS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let result = a.min(b);
                self.write_freg_f32(rd, result);
            }
            Instruction::FmaxS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let result = a.max(b);
                self.write_freg_f32(rd, result);
            }
            Instruction::FeqS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                self.write_reg(rd, if a == b { 1 } else { 0 });
            }
            Instruction::FltS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                self.write_reg(rd, if a < b { 1 } else { 0 });
            }
            Instruction::FleS { rd, rs1, rs2 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                self.write_reg(rd, if a <= b { 1 } else { 0 });
            }
            Instruction::FclassS { rd, rs1 } => {
                let f = self.read_freg_f32(rs1);
                let bits = f.to_bits();
                let result = fclass_f32(bits);
                self.write_reg(rd, result);
            }
            Instruction::FcvtWS { rd, rs1 } => {
                let f = self.read_freg_f32(rs1);
                let result = f as i32;
                self.write_reg(rd, result as i64 as u64);
            }
            Instruction::FcvtWuS { rd, rs1 } => {
                let f = self.read_freg_f32(rs1);
                let result = f as u32;
                self.write_reg(rd, result as i32 as i64 as u64);
            }
            Instruction::FcvtLS { rd, rs1 } => {
                let f = self.read_freg_f32(rs1);
                let result = f as i64;
                self.write_reg(rd, result as u64);
            }
            Instruction::FcvtLuS { rd, rs1 } => {
                let f = self.read_freg_f32(rs1);
                let result = f as u64;
                self.write_reg(rd, result);
            }
            Instruction::FcvtSW { rd, rs1 } => {
                let i = self.read_reg(rs1) as i32;
                self.write_freg_f32(rd, i as f32);
            }
            Instruction::FcvtSWu { rd, rs1 } => {
                let i = self.read_reg(rs1) as u32;
                self.write_freg_f32(rd, i as f32);
            }
            Instruction::FcvtSL { rd, rs1 } => {
                let i = self.read_reg(rs1) as i64;
                self.write_freg_f32(rd, i as f32);
            }
            Instruction::FcvtSLu { rd, rs1 } => {
                let i = self.read_reg(rs1);
                self.write_freg_f32(rd, i as f32);
            }
            Instruction::FmvXW { rd, rs1 } => {
                let bits = self.read_freg_f32(rs1).to_bits();
                self.write_reg(rd, bits as i32 as i64 as u64);
            }
            Instruction::FmvWX { rd, rs1 } => {
                let bits = self.read_reg(rs1) as u32;
                self.write_freg_f32(rd, f32::from_bits(bits));
            }
            Instruction::FmaddS { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let c = self.read_freg_f32(rs3);
                self.write_freg_f32(rd, a.mul_add(b, c));
            }
            Instruction::FmsubS { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let c = self.read_freg_f32(rs3);
                self.write_freg_f32(rd, a.mul_add(b, -c));
            }
            Instruction::FnmsubS { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let c = self.read_freg_f32(rs3);
                self.write_freg_f32(rd, (-a).mul_add(b, c));
            }
            Instruction::FnmaddS { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f32(rs1);
                let b = self.read_freg_f32(rs2);
                let c = self.read_freg_f32(rs3);
                self.write_freg_f32(rd, (-a).mul_add(b, -c));
            }

            // ========== D 扩展（双精度浮点）==========
            Instruction::Fld { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let data = mem.read_64(addr);
                self.write_freg_f64(rd, f64::from_bits(data));
            }
            Instruction::Fsd { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let value = self.read_freg_f64(rs2).to_bits();
                mem.write_64(addr, value);
            }
            Instruction::FaddD { rd, rs1, rs2 } => {
                let result = self.read_freg_f64(rs1) + self.read_freg_f64(rs2);
                self.write_freg_f64(rd, result);
            }
            Instruction::FsubD { rd, rs1, rs2 } => {
                let result = self.read_freg_f64(rs1) - self.read_freg_f64(rs2);
                self.write_freg_f64(rd, result);
            }
            Instruction::FmulD { rd, rs1, rs2 } => {
                let result = self.read_freg_f64(rs1) * self.read_freg_f64(rs2);
                self.write_freg_f64(rd, result);
            }
            Instruction::FdivD { rd, rs1, rs2 } => {
                let result = self.read_freg_f64(rs1) / self.read_freg_f64(rs2);
                self.write_freg_f64(rd, result);
            }
            Instruction::FsqrtD { rd, rs1 } => {
                let result = self.read_freg_f64(rs1).sqrt();
                self.write_freg_f64(rd, result);
            }
            Instruction::FsgnjD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_freg_f64(rd, a.copysign(b));
            }
            Instruction::FsgnjnD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_freg_f64(rd, a.copysign(-b));
            }
            Instruction::FsgnjxD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1).to_bits();
                let b = self.read_freg_f64(rs2).to_bits();
                let result = f64::from_bits(a ^ (b & 0x8000_0000_0000_0000));
                self.write_freg_f64(rd, result);
            }
            Instruction::FminD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_freg_f64(rd, a.min(b));
            }
            Instruction::FmaxD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_freg_f64(rd, a.max(b));
            }
            Instruction::FeqD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_reg(rd, if a == b { 1 } else { 0 });
            }
            Instruction::FltD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_reg(rd, if a < b { 1 } else { 0 });
            }
            Instruction::FleD { rd, rs1, rs2 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                self.write_reg(rd, if a <= b { 1 } else { 0 });
            }
            Instruction::FclassD { rd, rs1 } => {
                let bits = self.read_freg_f64(rs1).to_bits();
                let result = fclass_f64(bits);
                self.write_reg(rd, result);
            }
            Instruction::FcvtWD { rd, rs1 } => {
                let f = self.read_freg_f64(rs1);
                self.write_reg(rd, (f as i32) as i64 as u64);
            }
            Instruction::FcvtWuD { rd, rs1 } => {
                let f = self.read_freg_f64(rs1);
                self.write_reg(rd, (f as u32) as i32 as i64 as u64);
            }
            Instruction::FcvtLD { rd, rs1 } => {
                let f = self.read_freg_f64(rs1);
                self.write_reg(rd, (f as i64) as u64);
            }
            Instruction::FcvtLuD { rd, rs1 } => {
                let f = self.read_freg_f64(rs1);
                self.write_reg(rd, f as u64);
            }
            Instruction::FcvtDW { rd, rs1 } => {
                let i = self.read_reg(rs1) as i32;
                self.write_freg_f64(rd, i as f64);
            }
            Instruction::FcvtDWu { rd, rs1 } => {
                let i = self.read_reg(rs1) as u32;
                self.write_freg_f64(rd, i as f64);
            }
            Instruction::FcvtDL { rd, rs1 } => {
                let i = self.read_reg(rs1) as i64;
                self.write_freg_f64(rd, i as f64);
            }
            Instruction::FcvtDLu { rd, rs1 } => {
                let i = self.read_reg(rs1);
                self.write_freg_f64(rd, i as f64);
            }
            Instruction::FcvtSD { rd, rs1 } => {
                let d = self.read_freg_f64(rs1);
                self.write_freg_f32(rd, d as f32);
            }
            Instruction::FcvtDS { rd, rs1 } => {
                let s = self.read_freg_f32(rs1);
                self.write_freg_f64(rd, s as f64);
            }
            Instruction::FmvXD { rd, rs1 } => {
                let bits = self.read_freg_f64(rs1).to_bits();
                self.write_reg(rd, bits);
            }
            Instruction::FmvDX { rd, rs1 } => {
                let bits = self.read_reg(rs1);
                self.write_freg_f64(rd, f64::from_bits(bits));
            }
            Instruction::FmaddD { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                let c = self.read_freg_f64(rs3);
                self.write_freg_f64(rd, a.mul_add(b, c));
            }
            Instruction::FmsubD { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                let c = self.read_freg_f64(rs3);
                self.write_freg_f64(rd, a.mul_add(b, -c));
            }
            Instruction::FnmsubD { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                let c = self.read_freg_f64(rs3);
                self.write_freg_f64(rd, (-a).mul_add(b, c));
            }
            Instruction::FnmaddD { rd, rs1, rs2, rs3 } => {
                let a = self.read_freg_f64(rs1);
                let b = self.read_freg_f64(rs2);
                let c = self.read_freg_f64(rs3);
                self.write_freg_f64(rd, (-a).mul_add(b, -c));
            }
        }
        true // 继续执行
    }

    #[allow(dead_code)]
    /// 运行直到停止
    pub fn run(
        &mut self,
        mem: &mut Memory,
        fd_table: &mut syscall::FdTable,
        exe_path: &str,
        host: &mut HostContext,
    ) -> u64 {
        let mut count = 0u64;
        loop {
            count += self.step(mem);
            if self.state == CpuState::Ecall {
                // a7=x17 系统调用号, a0-a5=x10-x15 参数
                let syscall_num = self.read_reg(17); // a7
                let a0 = self.read_reg(10);
                let a1 = self.read_reg(11);
                let a2 = self.read_reg(12);
                let a3 = self.read_reg(13);
                let a4 = self.read_reg(14);
                let a5 = self.read_reg(15);

                if let Some((ret, should_halt)) =
                    host.handle_custom_syscall(syscall_num, a0, a1, a2, a3, a4, a5, mem)
                {
                    self.write_reg(10, ret);
                    if should_halt {
                        self.state = CpuState::Halt;
                    } else {
                        self.state = CpuState::Running;
                    }
                    if self.state == CpuState::Halt {
                        break;
                    }
                    continue;
                }

                let (ret, should_halt) = syscall::handle_syscall(
                    syscall_num,
                    a0,
                    a1,
                    a2,
                    a3,
                    a4,
                    a5,
                    mem,
                    fd_table,
                    exe_path,
                );

                // 返回值写入 a0
                self.write_reg(10, ret);

                if should_halt {
                    self.state = CpuState::Halt;
                } else {
                    self.state = CpuState::Running;
                }
            }
            if self.state == CpuState::Halt {
                break;
            }
        }
        count
    }
}
