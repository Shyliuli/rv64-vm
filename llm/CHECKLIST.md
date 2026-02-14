# 阶段检查清单

## 阶段 1：基础指令集实现 ✅ 完成

### 已完成
- [x] Memory 结构体（多宽度读写，对齐检查）
- [x] CPU 结构体（32 寄存器 + PC、x0 特殊处理）
- [x] VM 组合结构
- [x] 指令解码框架（6 种类型：R/I/S/B/U/J）
- [x] 立即数符号扩展
- [x] 基础指令执行

---

## 阶段 2：完整 RV64I + M 扩展 ✅ 完成

### RV64I 指令集（47 条）
全部实现，详见 `src/instruction.rs` 和 `src/cpu.rs`

### M 扩展（16 条）
| 指令 | 状态 |
|------|------|
| MUL, MULH, MULHSU, MULHU | ✅ |
| DIV, DIVU, REM, REMU | ✅ |
| MULW, DIVW, DIVUW, REMW, REMUW | ✅ |

---

## 阶段 3：ELF 加载器 ✅ 完成

### ELF 解析
- [x] 读取 ELF 头（e_ident, e_type, e_machine）
- [x] 验证：64位、小端、RISC-V、可执行文件
- [x] 读取程序头表（Program Header Table）
- [x] 获取入口点（e_entry）

### 内存加载
- [x] 遍历 PT_LOAD 段
- [x] 按 p_vaddr 加载到虚拟地址
- [x] 处理 p_filesz vs p_memsz（BSS 段）

### 运行环境初始化
- [x] 分配栈空间（8MB）
- [x] 设置 SP 寄存器
- [x] 设置 PC 为入口点
- [x] auxv 设置（AT_PAGESZ, AT_PHDR, AT_PHNUM, AT_PHENT）

### 性能优化
- [x] 指令缓存（256K 条目直接映射）
- [x] 基本块执行（连续执行缓存命中指令）

### 验收标准
- [x] 能加载简单的静态链接 RV64 ELF
- [x] 正确设置入口点和栈
- [x] 能运行矩阵乘法 benchmark

---

## 阶段 4：系统调用转发 ✅ 完成

### ECALL 实现
- [x] ECALL 指令解码和执行
- [x] 从 a7 读取系统调用号
- [x] 从 a0-a5 读取参数

### 系统调用
| 系统调用 | 号码 | 状态 |
|----------|------|------|
| exit     | 93   | ✅ |
| exit_group | 94 | ✅ |
| write    | 64   | ✅ |
| read     | 63   | ✅ |
| readv    | 65   | ✅ |
| writev   | 66   | ✅ |
| pselect6 | 72   | ✅ |
| lseek    | 62   | ✅ |
| ioctl    | 29   | ✅ |
| mkdirat  | 34   | ✅ |
| unlinkat | 35   | ✅ |
| fchownat | 54   | ✅ |
| faccessat | 48  | ✅ |
| openat   | 56   | ✅ |
| close    | 57   | ✅ |
| fstat    | 80   | ✅ |
| newfstatat | 79 | ✅ |
| readlinkat | 78 | ✅ |
| renameat2 | 276  | ✅ |
| getdents64 | 61 | ✅ |
| fcntl    | 25   | ✅ |
| pipe2    | 59   | ✅ |
| getcwd   | 17   | ✅ |
| brk      | 214  | ✅ |
| mmap     | 222  | ✅ |
| munmap   | 215  | ✅ |
| mprotect | 226  | ✅ (忽略) |
| madvise  | 233  | ✅ (忽略) |
| clock_gettime | 113 | ✅ |
| set_tid_address | 96 | ✅ |
| futex    | 98   | ✅ |
| set_robust_list | 99 | ✅ |
| rseq     | 293  | ✅ (ENOSYS) |
| getrandom | 278 | ✅ |
| prlimit64 | 261 | ✅ |
| riscv_hwprobe | 258 | ✅ |
| uname    | 160  | ✅ |
| prctl    | 167  | ✅ |
| getpid   | 172  | ✅ |
| getppid  | 173  | ✅ |
| gettid   | 178  | ✅ |
| getuid   | 174  | ✅ |
| geteuid  | 175  | ✅ |
| getgid   | 176  | ✅ |
| getegid  | 177  | ✅ |
| sysinfo  | 179  | ✅ |
| rt_sigaction | 134 | ✅ |
| rt_sigprocmask | 135 | ✅ |

### 内存管理
- [x] 分段内存模型（main + brk + mmap + stack）
- [x] brk 区域向上增长
- [x] mmap 区域独立管理
- [x] MAP_FIXED 支持

### CSR 指令
- [x] CSRRS, CSRRW, CSRRC
- [x] CSRRSI, CSRRWI, CSRRCI
- [x] 浮点 CSR（fflags, frm, fcsr）
- [x] 性能计数器（cycle, time, instret）

### 文件描述符表
- [x] 保护 stdin/stdout/stderr（映射到高位 fd）
- [x] dup/dup3 支持

### 验收标准
- [x] 能运行 "Hello, World!" 程序
- [x] 程序能正常退出
- [x] **CoreMark 跑通并输出结果** ✅

---

## 阶段 5：CPython 里程碑 ✅ 完成

### 命令行参数
- [x] argc/argv 传递
- [x] envp 环境变量

### 文件系统
- [x] openat (56)
- [x] close (57)
- [x] fstat (80)
- [x] newfstatat (79)
- [x] readlinkat (78)
- [x] lseek (62)
- [x] faccessat (48)
- [x] getcwd (17)
- [x] mkdirat (34)
- [x] unlinkat (35)
- [x] fchownat (54)
- [x] renameat2 (276)
- [x] getdents64 (61)
- [x] fcntl (25)
- [x] pipe2 (59)

### 更多程序
- [x] MicroPython 解释器
- [x] **CPython 3.15 解释器** ✅

---

## 阶段 6：后续功能（待完成）

### 网络支持
- [ ] socket (198)
- [ ] connect (203)
- [ ] accept (204)
- [ ] bind (200)
- [ ] listen (201)
- [ ] poll/select (73/62)

### 信号处理
- [ ] sigaction (134)
- [ ] sigprocmask (135)
- [ ] kill (129)

### 其他
- [ ] 更多文件系统调用

---

**最后更新**: 2026-02-14
