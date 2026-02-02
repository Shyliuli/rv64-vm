# RV64-VM

一个教育性质的 RISC-V RV64 用户态模拟器，使用 Rust 从零实现。类似 qemu-user，可运行静态链接的 Linux 用户态程序。

## 当前状态：ch3 - MicroPython 里程碑

成功运行 MicroPython 解释器，通过 93% 的内置测试（780/837）。

### MicroPython 测试结果

```
platform=linux arch=rv64imc thread=unsafe float=64-bit unicode
837 tests performed (26227 individual testcases)
780 tests passed
100 tests skipped
57 tests failed
```

运行测试：
```bash
./test-mpy.sh
```

### 已实现功能

**指令集**
- RV64I 基础指令集（47 条）
- M 扩展：乘除法（16 条）
- A 扩展：原子操作（LR/SC, AMO 系列）
- F/D 扩展：单/双精度浮点
- C 扩展：压缩指令（16-bit）
- Zicsr：CSR 指令

**系统调用**（21 个）
- 进程：exit, exit_group, set_tid_address, futex, set_robust_list, rseq
- I/O：read, write, writev, ioctl
- 文件：openat, close, fstat, newfstatat, readlinkat, getcwd
- 内存：brk, mmap, munmap, mprotect
- 杂项：clock_gettime, getrandom, prlimit64, riscv_hwprobe, rt_sigaction

**其他**
- ELF 加载器（静态链接可执行文件）
- 指令缓存（256K 条目）
- 分段内存模型（main + brk + mmap + stack）

## 快速开始

```bash
# 编译
cargo build --release

# 运行程序
./target/release/rv64-vm <elf-file>

# 运行 CoreMark 基准测试
./target/release/rv64-vm benchmark/coremark.exe
```

## 基准测试

对比 rv64-vm 与 qemu-user 的性能：

```bash
make -f bench.mk
```

### CoreMark 结果

```
$ ./target/release/rv64-vm benchmark/coremark.exe
CoreMark 1.0 : 423.220710 / GCC15.1.0 ... / Heap
程序结束（共执行 2374659300 条指令）
```

## 项目结构

```
src/
├── main.rs        # 入口
├── vm.rs          # VM 组合模块
├── cpu.rs         # CPU（含指令缓存）
├── memory.rs      # 分段内存
├── instruction.rs # 指令定义与解码
├── elf.rs         # ELF 加载器
└── syscall/       # 系统调用处理
    ├── mod.rs     # 分发
    ├── fd.rs      # 文件描述符表
    ├── fs.rs      # 文件系统
    ├── io.rs      # I/O
    ├── mem.rs     # 内存管理
    ├── misc.rs    # 杂项
    └── process.rs # 进程

llm/               # AI 辅助开发文档
├── STATE.md       # 当前状态
├── ROADMAP.md     # 路线图
├── CHECKLIST.md   # 检查清单
└── ARCHITECTURE.md # 架构决策
```

## 下一步

- 网络支持（socket, poll/select）
- 更多文件系统调用
- 信号处理

## 许可证

MIT
