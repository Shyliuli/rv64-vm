# 架构决策记录

## 项目方向

**用户模式模拟器**（User-mode Emulator）

类似 qemu-user，只模拟用户态指令，系统调用转发给宿主机处理。

最终目标：在用户态跑起来 Python。

**优势**：
- 不需要实现特权模式、虚拟内存、外设
- 更快看到成果
- 专注于指令集本身

**限制**：
- 只能运行静态链接程序（暂时）
- 依赖宿主机 Linux 系统调用

## 模块结构

```
src/
├── main.rs          # 入口
├── memory.rs        # 内存模块
├── cpu.rs           # CPU 模块（含指令缓存）
├── instruction.rs   # 指令定义 + 解码
├── elf.rs           # ELF 加载器
└── vm.rs            # VM 组合模块

benchmark/           # 性能测试
├── run_benchmark.sh # 测试脚本
├── bench.c          # C 版本
├── bench.py         # Python 版本
├── Bench.java       # Java 版本
├── bench_rv.c       # RV64 裸机版本
└── bench_rv_qemu.c  # QEMU 版本
```

## 关键设计决策

### 1. 内存访问

**决策**: 使用 `from_le_bytes`/`to_le_bytes` 而非 unsafe 指针

**原因**:
- 更安全，避免未定义行为
- 代码更清晰
- 性能差异可忽略

**代码示例**:
```rust
pub fn read_32(&self, addr: usize) -> u32 {
    u32::from_le_bytes([
        self.mem[addr],
        self.mem[addr + 1],
        self.mem[addr + 2],
        self.mem[addr + 3],
    ])
}
```

### 2. x0 寄存器处理

**决策**: 在 `write_reg` 中静默忽略对 x0 的写入

**原因**:
- 符合 RISC-V 规范（x0 硬连线为 0）
- 简化指令执行代码（不需要每条指令检查 rd）
- 允许使用 x0 作为"丢弃结果"的目标

**代码**:
```rust
pub fn write_reg(&mut self, idx: usize, value: u64) {
    if idx != 0 {
        self.regs[idx] = value;
    }
}
```

### 3. 立即数符号扩展

**决策**: 在解码阶段完成符号扩展，存储为 `i64`

**原因**:
- 执行阶段代码更简洁
- 避免重复的符号扩展逻辑
- `i64` 可以直接参与有符号运算

**技巧**: 使用算术移位实现符号扩展
```rust
// 12 位符号扩展
let imm = ((imm_raw as i32) << 20 >> 20) as i64;
```

### 4. PC 更新时机

**决策**: 在执行指令前将 PC 指向下一条指令

**原因**:
- JAL/JALR 需要保存"返回地址"（下一条指令地址）
- 分支指令需要知道"当前指令地址"来计算目标

**实现**:
```rust
let current_pc = self.pc;  // 保存当前 PC
self.pc += 4;              // 指向下一条
self.execute(inst, current_pc, mem);  // 传入当前 PC
```

### 5. 指令类型判断

**决策**: 通过 opcode 判断指令类型，再分发到对应解码函数

**原因**:
- 结构清晰
- 便于扩展新指令类型
- 符合 RISC-V 指令格式设计

**代码**:
```rust
fn inst_type(inst: u32) -> InstType {
    let opcode = inst & 0b111_1111;
    match opcode {
        0b0110011 => InstType::R,
        0b0010011 => InstType::I,
        // ...
    }
}
```

### 6. 内存地址映射（用户模式）

**决策**: 使用基地址偏移方案

**背景**:
ELF 程序的加载地址可能是 `0x10000`、`0x80000000` 等任意值。
如果直接用虚拟地址作为数组索引，可能需要分配巨大的内存。

**方案**:
```rust
struct Memory {
    base_addr: u64,   // ELF 最低加载地址
    mem: Vec<u8>,     // 从 base_addr 开始的连续内存
}

impl Memory {
    fn translate(&self, vaddr: u64) -> usize {
        (vaddr - self.base_addr) as usize
    }

    fn read_8(&self, vaddr: u64) -> u8 {
        self.mem[self.translate(vaddr)]
    }
}
```

**原因**:
- 用户态程序地址空间连续，不会同时出现 0x10000 和 0x80000000
- 实现简单，性能好
- 对于全系统模拟可以后续改用稀疏内存（HashMap<页号, 页数据>）

**替代方案（未采用）**:
- 稀疏内存：用 HashMap 按需分配页，适合全系统模拟
- 直接分配：对于低地址（<1GB）直接分配，简单但浪费

## 类型约定

| 用途 | 类型 | 说明 |
|------|------|------|
| 寄存器索引 | `usize` | rd, rs1, rs2 |
| 寄存器值 | `u64` | 64 位无符号 |
| 立即数 | `i64` | 已符号扩展 |
| 虚拟地址 | `u64` | 客户机地址空间 |
| 数组索引 | `usize` | 主机内存索引 |
| PC | `u64` | 64 位程序计数器 |

## 性能优化

### 7. 指令缓存

**决策**: 使用 64K 条目的直接映射缓存存储已解码指令

**原因**:
- 指令解码是热点操作，每条指令都需要解码
- 缓存已解码的 `Instruction` 枚举，避免重复解码
- 直接映射简单高效，64K 条目覆盖 256KB 代码空间

**实现**:
```rust
const ICACHE_SIZE: usize = 65536;
const ICACHE_MASK: usize = ICACHE_SIZE - 1;

struct ICacheEntry {
    pc: u64,           // 用于验证缓存有效性
    inst: Instruction, // 已解码的指令
}

// 查找缓存
let cache_idx = (pc as usize >> 2) & ICACHE_MASK;
if self.icache[cache_idx].pc == pc {
    // 缓存命中
    self.icache[cache_idx].inst
} else {
    // 缓存未命中，解码并存入
    let inst = decode(mem.read_32(pc));
    self.icache[cache_idx] = ICacheEntry { pc, inst };
    inst
}
```

### 8. 基本块执行

**决策**: 当指令在缓存中时，连续执行多条指令直到分支/跳转

**原因**:
- 减少 step() 调用开销
- 利用缓存局部性
- 对于直线代码（如循环体）效果显著

**实现**:
```rust
pub fn step(&mut self, mem: &mut Memory) -> u64 {
    let mut count = 0u64;
    loop {
        // 执行一条指令
        count += 1;

        // 如果 PC 被改变（分支/跳转），退出
        if self.pc != current_pc + 4 { break; }

        // 如果下一条指令不在缓存中，退出
        if self.icache[next_idx].pc != self.pc { break; }
    }
    count  // 返回执行的指令数
}
```

**性能数据**:
- O2 优化代码：~213 MIPS
- O0 无优化代码：~240 MIPS（分支更少，基本块更长）

### 9. C 扩展（压缩指令）

**决策**: 将 16 位压缩指令解码为等价的 32 位指令，复用现有执行逻辑

**原因**:
- 避免为每条压缩指令单独实现执行逻辑
- 代码复用，减少维护成本
- 压缩指令本质上是 32 位指令的子集

**实现**:
```rust
// 判断是否为压缩指令（低 2 位不是 11）
fn is_compressed(inst: u16) -> bool {
    (inst & 0b11) != 0b11
}

// 解码压缩指令为等价的 32 位指令
pub fn decode_compressed(inst: u16) -> Instruction {
    // C.ADDI4SPN -> ADDI rd', x2, imm
    // C.LW -> LW rd', imm(rs1')
    // C.J -> JAL x0, offset
    // ...
}
```

**支持的压缩指令**:
- **Quadrant 0** (opcode=00): C.ADDI4SPN, C.FLD, C.LW, C.LD, C.FSD, C.SW, C.SD
- **Quadrant 1** (opcode=01): C.ADDI, C.ADDIW, C.LI, C.ADDI16SP, C.LUI, C.SRLI, C.SRAI, C.ANDI, C.SUB, C.XOR, C.OR, C.AND, C.SUBW, C.ADDW, C.J, C.BEQZ, C.BNEZ
- **Quadrant 2** (opcode=10): C.SLLI, C.FLDSP, C.LWSP, C.LDSP, C.JR, C.MV, C.JALR, C.ADD, C.FSDSP, C.SWSP, C.SDSP

**注意事项**:
- 压缩指令使用 3 位寄存器编码（x8-x15），需要加 8 转换为实际寄存器号
- PC 增量为 2 而非 4
- 指令缓存需要按 2 字节对齐索引

### 10. 内存分段模型

**决策**: 将内存分为四个独立区域：main、brk、mmap、stack

**背景**:
Linux 用户态程序的地址空间布局：
```
高地址
┌─────────────────┐ STACK_BASE + STACK_SIZE
│      栈         │ ← 向下增长
├─────────────────┤ STACK_BASE (0x7FFF_FFF0_0000)
│     (空隙)      │
├─────────────────┤ MMAP_BASE + mmap_data.len()
│     mmap        │ ← 独立区域
├─────────────────┤ MMAP_BASE (0x7FF0_0000_0000)
│     (空隙)      │
├─────────────────┤ brk_top
│      brk        │ ← 向上增长
├─────────────────┤ brk_base
│     main        │ (ELF 代码/数据)
└─────────────────┘ main_base
低地址
```

**原因**:
- brk 和 mmap 有不同的分配策略，需要分离
- brk 是连续向上增长的，不需要页位图
- mmap 是离散分配的，需要页位图跟踪
- MAP_FIXED 可以在任意区域分配（包括 brk 区域内）

**实现**:
```rust
struct Memory {
    // main 区域：ELF 代码/数据
    main_base: u64,
    main: Vec<u8>,

    // brk 区域：堆，向上增长
    brk_base: u64,
    brk_data: Vec<u8>,
    brk_top: u64,

    // mmap 区域：独立高地址区域
    mmap_data: Vec<u8>,
    mmap_pages: Vec<bool>,  // 页位图

    // stack 区域
    stack: Vec<u8>,
}
```

**MAP_FIXED 处理**:
- 如果地址在 brk 区域内：内存已存在，直接返回成功
- 如果地址在 mmap 区域：在 mmap_pages 中标记为已使用
- 其他地址：直接返回成功（忽略权限）

### 11. CSR 指令支持

**决策**: 支持用户模式可读的 CSR，写入操作静默忽略

**支持的 CSR**:
| CSR 地址 | 名称 | 说明 |
|----------|------|------|
| 0x001 | fflags | 浮点异常标志（返回 0） |
| 0x002 | frm | 浮点舍入模式（返回 0 = RNE） |
| 0x003 | fcsr | 浮点控制状态（返回 0） |
| 0xC00 | cycle | CPU 周期计数 |
| 0xC01 | time | 实时时钟（lazy 更新） |
| 0xC02 | instret | 已执行指令计数 |

**实现**:
```rust
fn read_csr(&self, csr: u32) -> u64 {
    match csr {
        0x001 | 0x002 | 0x003 => 0,  // 浮点 CSR
        0xC00 => self.csr_cycle,
        0xC01 => get_monotonic_time_ns(),  // lazy
        0xC02 => self.csr_instret,
        _ => 0,
    }
}
```

**注意**:
- cycle 和 instret 在每条指令执行后递增
- time 使用 lazy 更新，只在读取时获取当前时间
- 用户模式 CSR 是只读的，写入操作被忽略

### 12. 日志系统

**决策**: 使用 `log` + `env_logger`，通过环境变量控制日志级别

**用法**:
```bash
# 正常运行（无日志）
./rv64-vm program.elf

# 调试模式（显示系统调用）
RUST_LOG=debug ./rv64-vm program.elf

# 只显示警告
RUST_LOG=warn ./rv64-vm program.elf
```

**原因**:
- 不影响正常运行性能
- 调试时可以看到系统调用序列
- 标准的 Rust 日志方案

---
**最后更新**: 2026-02-01
