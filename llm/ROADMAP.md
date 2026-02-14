# RV64-VM 路线图

## 目标
实现一个用户模式 RISC-V 模拟器（类似 qemu-user），能运行静态链接的 Linux 用户态程序，最终在用户态跑起来 Python

## 设计理念

用户模式模拟器 vs 全系统模拟器：
- **用户模式**：只模拟用户态指令，系统调用转发给宿主机处理
- **全系统**：模拟完整硬件，包括特权模式、虚拟内存，外设等

先做用户模式的好处：
1. 更快看到成果（运行真实程序）
2. 不需要实现复杂的特权架构
3. 专注于指令集本身的理解
4. 为后续全系统模拟打下基础

## 阶段规划

### 阶段 1：基础指令集 ✅
**目标**: 实现核心指令，能运行简单程序

- [x] 基础框架（Memory, CPU, VM）
- [x] 指令解码框架（R/I/S/B/U/J 六种类型）
- [x] 基础指令执行
- [x] 单元测试

### 阶段 2：完整 RV64I + M 扩展 ✅
**目标**: 实现完整的 RV64I 基础指令集和 M 扩展

- [x] 完整 RV64I 指令集（47 条）
- [x] M 扩展（乘除法，16 条）

### 阶段 3：ELF 加载器 ✅
**目标**: 能加载静态链接的 RV64 ELF 可执行文件

- [x] 解析 ELF 头
- [x] 加载 LOAD 段到内存
- [x] 设置入口点（entry point）
- [x] 初始化栈
- [x] 指令缓存优化
- [x] 基本块执行优化
- [x] Benchmark 测试套件

### 阶段 4：系统调用转发 ✅
**目标**: 实现 ECALL，将系统调用转发到宿主机

- [x] ECALL 指令实现
- [x] 基础系统调用：exit, write, read
- [x] 内存相关：brk
- [x] 内存相关：mmap/munmap/mprotect（简化）
- [x] 常用文件/时间/线程系统调用（openat, close, fstat, futex, clock_gettime 等）

### 阶段 5：CPython 里程碑 ✅
**目标**: 继续补齐运行真实程序所需能力（参数/envp、更多系统调用、更多程序）

- [x] 运行 "Hello, World!"
- [x] 运行 CoreMark
- [x] 运行 MicroPython
- [x] 命令行参数/环境变量
- [x] 更多系统调用支持（lseek, stat, getcwd, pselect6, uname, renameat2, fchownat 等）
- [x] **运行 CPython 3.15 解释器** ✅

### 阶段 6：网络与信号（待完成）
**目标**: 补齐 POSIX 兼容性

- [ ] socket/connect/bind/listen/accept
- [ ] poll/select
- [ ] 信号处理（sigaction, kill）

## 扩展（可选）

### 指令集扩展
- [x] M 扩展（乘除法）✅
- [x] A 扩展（原子操作）✅
- [x] F/D 扩展（浮点）✅
- [x] C 扩展（压缩指令）✅

### 功能扩展
- [ ] 调试器支持（GDB stub）
- [ ] 系统调用 trace（类似 strace）
- [x] 性能计数器（MIPS 输出）✅

### 未来：全系统模拟
完成用户模式后，可以继续扩展为全系统模拟器：
- [ ] 特权模式（M/S/U-mode）
- [ ] CSR 寄存器
- [ ] 虚拟内存（Sv39/Sv48）
- [ ] 外设（UART, CLINT, PLIC）
- [ ] 运行 Linux 内核

---
**最后更新**: 2026-02-14
