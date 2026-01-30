# 架构决策记录

## 模块结构

```
src/
├── main.rs          # 入口 + 测试
├── memory.rs        # 内存模块
├── cpu.rs           # CPU 模块
├── instruction.rs   # 指令定义 + 解码
└── vm.rs            # VM 组合模块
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

## 类型约定

| 用途 | 类型 | 说明 |
|------|------|------|
| 寄存器索引 | `usize` | rd, rs1, rs2 |
| 寄存器值 | `u64` | 64 位无符号 |
| 立即数 | `i64` | 已符号扩展 |
| 内存地址 | `usize` | 主机地址空间 |
| PC | `u64` | 64 位程序计数器 |

---
**最后更新**: 2026-01-30
