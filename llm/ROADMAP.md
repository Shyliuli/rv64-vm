# RV64-VM 路线图

## 目标
实现一个能运行 Linux 的 RV64I 虚拟机

## 阶段规划

### 阶段 1：基础指令集 ✅
**目标**: 实现核心指令，能运行简单程序

- [x] 基础框架（Memory, CPU, VM）
- [x] 指令解码框架（R/I/S/B/U/J 六种类型）
- [x] 基础指令执行（ADD, SUB, AND, SLL, SLT, ADDI, LB, SH, BEQ, JAL, JALR, LUI, AUIPC）
- [x] 单元测试

### 阶段 2：完整 RV64I
**目标**: 实现完整的 RV64I 基础指令集

- [ ] 扩充算术/逻辑指令（OR, XOR, SRL, SRA, SLTU, ANDI, ORI, XORI...）
- [ ] 扩充访存指令（LH, LW, LD, LBU, LHU, LWU, SB, SW, SD）
- [ ] 扩充分支指令（BNE, BLT, BGE, BLTU, BGEU）
- [ ] 系统指令（ECALL, EBREAK）
- [ ] 加载 ELF 文件

### 阶段 3：特权模式
**目标**: 实现 M-mode 和 S-mode

- [ ] CSR 寄存器
- [ ] 异常处理
- [ ] 中断处理
- [ ] M-mode / S-mode / U-mode 切换

### 阶段 4：虚拟内存
**目标**: 实现 Sv39/Sv48 页表

- [ ] 页表结构
- [ ] 地址翻译
- [ ] TLB（可选）
- [ ] 页错误处理

### 阶段 5：外设
**目标**: 实现基本外设支持

- [ ] UART（串口）
- [ ] CLINT（定时器/软中断）
- [ ] PLIC（外部中断）
- [ ] VirtIO（可选）

### 阶段 6：运行 Linux
**目标**: 启动 Linux 内核

- [ ] 设备树（DTB）
- [ ] OpenSBI 或自制 SBI
- [ ] Linux 内核启动
- [ ] 用户态程序

## 扩展（可选）

- [ ] M 扩展（乘除法）
- [ ] A 扩展（原子操作）
- [ ] F/D 扩展（浮点）
- [ ] C 扩展（压缩指令）
- [ ] 调试器支持（GDB stub）
- [ ] 性能优化（JIT？）

---
**最后更新**: 2026-01-30
