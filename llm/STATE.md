# 当前项目状态

## 项目方向
**用户模式模拟器**（类似 qemu-user）- 运行静态链接的 Linux 用户态程序，最终目标在用户态跑起来 Python

## 当前阶段
**阶段 4：CPython 里程碑** - ✅ 已完成

## 已完成工作

### 阶段 1-2：RV64I + M 扩展 ✅

#### 基础框架
- [x] 项目初始化（Cargo.toml）
- [x] 模块结构设计
  - `src/memory.rs` - 内存模块
  - `src/cpu.rs` - CPU 模块（含指令缓存）
  - `src/instruction.rs` - 指令定义和解码
  - `src/elf.rs` - ELF 加载器
  - `src/vm.rs` - VM 组合模块
  - `src/main.rs` - 入口
  - `src/syscall.rs` - 系统调用处理

#### 指令集
- [x] 完整 RV64I 指令集（47 条指令）
- [x] M 扩展（乘除法，16 条指令）

### 阶段 3：ELF 加载器 ✅

#### ELF 解析 (`src/elf.rs`)
- [x] 验证 ELF 头（64 位、小端、RISC-V、可执行文件）
- [x] 解析 Program Header Table
- [x] 筛选 PT_LOAD 段
- [x] 计算内存范围（base_addr, end_addr）
- [x] 加载段到内存（处理 BSS）

#### 运行环境
- [x] 分配栈空间（8MB）
- [x] 设置 SP 寄存器
- [x] 设置 PC 为入口点
- [x] auxv 设置（AT_PAGESZ, AT_PHDR, AT_PHNUM, AT_PHENT）

### 阶段 4：系统调用 + CPython ✅

#### 系统调用模块 (`src/syscall/`)
模块已重构为多文件结构：
- `mod.rs` - 系统调用分发
- `fd.rs` - 文件描述符表管理
- `fs.rs` - 文件系统（openat, close, fstat, readlinkat）
- `io.rs` - I/O（read, write, writev, ioctl）
- `mem.rs` - 内存管理（brk, mmap, munmap）
- `misc.rs` - 杂项（clock_gettime, getrandom, prlimit64, riscv_hwprobe）
- `process.rs` - 进程/线程（set_tid_address, futex, set_robust_list, rseq）

已实现的系统调用：
- [x] exit (93) / exit_group (94)
- [x] read (63) / readv (65) / write (64) / writev (66) / pselect6 (72)
- [x] ioctl (29)
- [x] mkdirat (34) / unlinkat (35) / fchownat (54)
- [x] openat (56) / close (57)
- [x] fstat (80) / newfstatat (79)
- [x] readlinkat (78) - 支持 /proc/self/exe
- [x] faccessat (48)
- [x] renameat2 (276)
- [x] getdents64 (61)
- [x] fcntl (25) / pipe2 (59)
- [x] getcwd (17)
- [x] brk (214)
- [x] mmap (222) - 支持 MAP_FIXED 和普通分配
- [x] munmap (215)
- [x] mprotect (226) - 忽略
- [x] madvise (233) - 忽略
- [x] clock_gettime (113)
- [x] set_tid_address (96)
- [x] futex (98)
- [x] set_robust_list (99)
- [x] rseq (293) - 返回 ENOSYS
- [x] getrandom (278)
- [x] prlimit64 (261)
- [x] riscv_hwprobe (258)
- [x] uname (160)
- [x] prctl (167)
- [x] getpid (172) / getppid (173) / gettid (178)
- [x] getuid (174) / geteuid (175) / getgid (176) / getegid (177)
- [x] sysinfo (179)
- [x] rt_sigaction (134) / rt_sigprocmask (135)

#### 内存管理 (`src/memory.rs`)
- [x] 分段内存模型：main + brk + mmap + stack
- [x] brk 区域：从 ELF 结束后向上增长
- [x] mmap 区域：独立高地址区域（MMAP_BASE = 0x7FF0_0000_0000）
- [x] MAP_FIXED 支持（包括在 brk 区域内）

#### A 扩展（原子操作）✅
- [x] LR.W / LR.D（Load-Reserved）
- [x] SC.W / SC.D（Store-Conditional）
- [x] AMOSWAP.W/D, AMOADD.W/D, AMOXOR.W/D
- [x] AMOAND.W/D, AMOOR.W/D
- [x] AMOMIN.W/D, AMOMAX.W/D, AMOMINU.W/D, AMOMAXU.W/D
- [x] FENCE

#### CSR 指令 ✅
- [x] CSRRS, CSRRW, CSRRC
- [x] CSRRSI, CSRRWI, CSRRCI
- [x] 支持的 CSR：
  - fflags (0x001), frm (0x002), fcsr (0x003) - 浮点控制
  - cycle (0xC00), time (0xC01), instret (0xC02) - 性能计数器

#### F/D 扩展（浮点）✅
- [x] 单精度浮点（F 扩展）
- [x] 双精度浮点（D 扩展）

#### C 扩展（压缩指令）✅
- [x] RV64C 解码与执行（压缩指令 16-bit）

#### 性能优化

#### 指令缓存 (`src/cpu.rs`)
- [x] 256K 条目直接映射缓存
- [x] 缓存已解码的 `Instruction` 枚举
- [x] 基本块连续执行

#### 文件描述符表 (`src/syscall/fd.rs`)
- [x] 保护 stdin/stdout/stderr（映射到高位 fd）
- [x] dup/dup3 支持

#### 日志系统
- [x] 使用 `log` + `env_logger`
- [x] 通过 `RUST_LOG=debug` 环境变量控制

## 里程碑

✅ **Hello World 运行成功！**

✅ **CoreMark 运行成功！**
```
$ ./target/release/rv64-vm benchmark/coremark.exe
2K performance run parameters for coremark.
CoreMark Size    : 666
Total ticks      : 14177
Total time (secs): 14.177000
Iterations/Sec   : 423.220710
Iterations       : 6000
...
Correct operation validated. See README.md for run and reporting rules.
CoreMark 1.0 : 423.220710 / GCC15.1.0 ... / Heap
程序结束（共执行 2374659300 条指令）
```

✅ **MicroPython 运行成功！**

✅ **CPython 运行成功！**

## 待完成工作

### 短期
- [ ] 命令行参数传递（argc/argv）- 已部分支持
- [ ] 环境变量传递（envp）- 已部分支持

### 中期
- [x] 更多文件系统调用（lseek, stat, getcwd 等）
- [x] 运行更多真实程序（BusyBox 子集）
- [x] pselect6 支持

### 长期
- [x] 在用户态跑起来 Python（MicroPython）
- [x] 在用户态跑起来 CPython

---

**最后更新**: 2026-02-14
