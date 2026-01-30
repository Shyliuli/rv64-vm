/// CPU 模块
/// 实现 RISC-V RV64I 的 CPU 核心

use crate::instruction::{decode, Instruction};
use crate::memory::Memory;

pub struct Cpu {
    /// 32 个通用寄存器 x0-x31
    regs: [u64; 32],
    /// 程序计数器
    pc: u64,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            regs: [0; 32],
            pc: 0,
        }
    }

    /// 读取寄存器
    pub fn read_reg(&self, idx: usize) -> u64 {
        if idx >= 32 {
            panic!("Invalid register index: {}", idx);
        }
        self.regs[idx]
    }

    /// 写入寄存器（x0 写入会被忽略）
    pub fn write_reg(&mut self, idx: usize, value: u64) {
        if idx >= 32 {
            panic!("Invalid register index: {}", idx);
        }
        if idx != 0 {
            self.regs[idx] = value;
        }
    }

    /// 获取 PC
    pub fn pc(&self) -> u64 {
        self.pc
    }

    /// 设置 PC
    pub fn set_pc(&mut self, pc: u64) {
        self.pc = pc;
    }

    /// 执行单条指令，返回是否继续执行
    pub fn step(&mut self, mem: &mut Memory) -> bool {
        // 检查 PC 对齐（指令必须 4 字节对齐）
        if self.pc % 4 != 0 {
            panic!("Misaligned PC: {:#x}", self.pc);
        }

        // 检查 PC 是否越界
        let pc_usize = self.pc as usize;
        if pc_usize + 4 > mem.size() {
            
            panic!("PC out of bounds: {:#x}", self.pc);
        }

        // 取指（32 位指令）
        let inst_word = mem.read_32(pc_usize);

        // 保存当前 PC（用于分支/跳转指令）
        let current_pc = self.pc;

        // PC 指向下一条指令
        self.pc += 4;

        // 解码
        let inst = decode(inst_word);

        // 执行
        self.execute(inst, current_pc, mem)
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
                let result = if self.read_reg(rs1) < self.read_reg(rs2) { 1 } else { 0 };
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
                let result = if (self.read_reg(rs1) as i64) < imm { 1 } else { 0 };
                self.write_reg(rd, result);
            }
            Instruction::Sltiu { rd, rs1, imm } => {
                let result = if self.read_reg(rs1) < (imm as u64) { 1 } else { 0 };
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
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_8(addr) as i8 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lh { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_16(addr) as i16 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lw { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_32(addr) as i32 as i64 as u64;
                self.write_reg(rd, data);
            }
            Instruction::Ld { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_64(addr);
                self.write_reg(rd, data);
            }
            Instruction::Lbu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_8(addr) as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lhu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_16(addr) as u64;
                self.write_reg(rd, data);
            }
            Instruction::Lwu { rd, rs1, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let data = mem.read_32(addr) as u64;
                self.write_reg(rd, data);
            }

            // ========== S-type Store ==========
            Instruction::Sb { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let value = (self.read_reg(rs2) & 0xFF) as u8;
                mem.write_8(addr, value);
            }
            Instruction::Sh { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let value = (self.read_reg(rs2) & 0xFFFF) as u16;
                mem.write_16(addr, value);
            }
            Instruction::Sw { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
                let value = (self.read_reg(rs2) & 0xFFFF_FFFF) as u32;
                mem.write_32(addr, value);
            }
            Instruction::Sd { rs1, rs2, imm } => {
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as usize;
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
        }
        true // 继续执行
    }

    #[allow(dead_code)]
    /// 运行直到停止
    pub fn run(&mut self, mem: &mut Memory) {
        while self.step(mem) {}
    }
}


