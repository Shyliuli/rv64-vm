# RV64-VM

一个教育性质的 RISC-V RV64 用户态模拟器，使用 Rust 从零实现。类似 qemu-user，可运行静态链接的 Linux 用户态程序。

## 当前状态：ch4 - CPython 里程碑

成功运行 CPython 3.15 交互式解释器，支持 REPL 输入输出。

### CPython 运行结果

```bash
$ ./cpy-rv64.sh
Python 3.15.0a5+ (heads/main-dirty:957f9fe, Feb  6 2026, 16:01:39) [GCC 15.1.0] on linux
Type "help", "copyright", "credits" or "license" for more information.
>>> print("Hello from RV64!")
Hello from RV64!
>>> 1 + 1
2
>>> exit()
```

运行测试：
```bash
# 交互式 REPL
./cpy-rv64.sh

# 单行命令
./cpy-rv64.sh -c "print(1+1)"

# 运行脚本
./cpy-rv64.sh script.py
```

### 已实现功能

**指令集**
- RV64I 基础指令集（47 条）
- M 扩展：乘除法（16 条）
- A 扩展：原子操作（LR/SC, AMO 系列）
- F/D 扩展：单/双精度浮点
- C 扩展：压缩指令（16-bit）
- Zicsr：CSR 指令

**系统调用**（32+ 个）
- 进程：exit, exit_group, set_tid_address, futex, set_robust_list, rseq
- I/O：read, write, readv, writev, lseek, pselect6, ioctl
- 文件：openat, close, fstat, newfstatat, readlinkat, getcwd, faccessat, mkdirat, unlinkat, fchownat, renameat2, getdents64, fcntl, pipe2
- 内存：brk, mmap, munmap, mprotect, madvise
- 杂项：clock_gettime, getrandom, prlimit64, riscv_hwprobe, rt_sigaction, rt_sigprocmask, uname, prctl
- 进程 ID：getpid, getppid, getuid, geteuid, getgid, getegid, gettid, sysinfo

**其他**
- ELF 加载器（静态链接可执行文件）
- 指令缓存（256K 条目）
- 分段内存模型（main + brk + mmap + stack）
- 文件描述符表（保护 stdin/stdout/stderr）

## 快速开始

```bash
# 编译
cargo build --release

# 运行程序
./target/release/rv64-vm <elf-file>

# 运行 CPython
./cpy-rv64.sh

# 运行 MicroPython
./mpy-rv64.sh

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
├── host.rs        # 主机交互（SDL framebuffer）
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
- 信号处理
- 完整 POSIX 兼容

## 许可证

MIT
