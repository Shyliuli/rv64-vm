# 草台班子实现记录

本文档记录当前实现中的临时凑合方案，这些方案能让程序跑起来，但不是完整/正确的实现。

## 1. auxv（辅助向量）简化实现

**位置**: `src/main.rs`

**当前实现**:

```rust
// AT_PAGESZ (6) - 页大小
sp -= 16;
mem.write_64(sp, 6);
mem.write_64(sp + 8, 4096);

// AT_PHDR (3) - Program Header 地址
sp -= 16;
mem.write_64(sp, 3);
mem.write_64(sp + 8, elf.base_addr() + 64);  // 假设 ELF header 是 64 字节

// AT_PHNUM (5) - Program Header 数量
sp -= 16;
mem.write_64(sp, 5);
mem.write_64(sp + 8, elf.segments().len() as u64);

// AT_PHENT (4) - Program Header 条目大小
sp -= 16;
mem.write_64(sp, 4);
mem.write_64(sp + 8, 56);  // sizeof(Elf64_Phdr) = 56
```

**问题**:

1. `AT_PHDR` 地址假设 ELF header 是 64 字节，但实际应该从 ELF 文件中读取 `e_phoff`
2. 缺少很多 auxv 条目：
   - `AT_ENTRY` - 入口点地址
   - `AT_BASE` - 解释器基地址（静态链接时为 0）
   - `AT_UID`, `AT_GID`, `AT_EUID`, `AT_EGID` - 用户/组 ID
   - `AT_RANDOM` - 16 字节随机数地址（某些程序用于栈保护）
   - `AT_HWCAP` - 硬件能力标志
   - `AT_CLKTCK` - 时钟频率

**为什么能工作**:
musl libc 只强制需要 `AT_PAGESZ`，其他的是可选的。CoreMark 不依赖其他 auxv 条目。

**正确实现参考**:

- Linux 内核: `fs/binfmt_elf.c` 中的 `create_elf_tables()`
- QEMU user mode: `linux-user/elfload.c`

---

## 2. 浮点 CSR 简化实现

**位置**: `src/cpu.rs`

**当前实现**:

```rust
fn read_csr(&self, csr: u32) -> u64 {
    match csr {
        0x001 => 0,  // fflags - 浮点异常标志，永远返回 0
        0x002 => 0,  // frm - 浮点舍入模式，永远返回 0 (RNE)
        0x003 => 0,  // fcsr - fflags | (frm << 5)，永远返回 0
        // ...
    }
}
```

**问题**:

1. **fflags (0x001)** 应该记录浮点异常：

   - bit 0: NX (Inexact) - 不精确
   - bit 1: UF (Underflow) - 下溢
   - bit 2: OF (Overflow) - 上溢
   - bit 3: DZ (Divide by Zero) - 除零
   - bit 4: NV (Invalid) - 无效操作
2. **frm (0x002)** 应该控制舍入模式：

   - 0: RNE (Round to Nearest, ties to Even) - 最近偶数舍入
   - 1: RTZ (Round towards Zero) - 向零舍入
   - 2: RDN (Round Down) - 向下舍入
   - 3: RUP (Round Up) - 向上舍入
   - 4: RMM (Round to Nearest, ties to Max Magnitude) - 最近最大舍入
3. **写入被忽略**: 程序设置舍入模式不会生效

**为什么能工作**:

- CoreMark 不依赖浮点异常检测
- 大多数程序使用默认舍入模式 (RNE)
- Rust 的浮点运算使用宿主机的舍入模式（通常也是 RNE）

**正确实现需要**:

1. 在 CPU 结构体中添加 `fcsr` 字段
2. 每个浮点指令执行后更新 fflags
3. 浮点运算前根据 frm 设置舍入模式（需要使用 `fesetround`）
4. 处理动态舍入模式（指令中 rm=111 表示使用 frm）

---

## 3. writev 空指针处理

**位置**: `src/syscall.rs`

**当前实现**:

```rust
fn sys_writev(fd: u64, iov: u64, iovcnt: u64, mem: &Memory) -> u64 {
    for i in 0..iovcnt {
        let iov_base = mem.read_64(iovec_addr);
        let iov_len = mem.read_64(iovec_addr + 8);
        if iov_len > 0 && iov_base != 0 {  // 跳过空指针
            let data = mem.read_bytes(iov_base, iov_len as usize);
            total.extend(data);
        }
    }
}
```

**问题**:
Linux 内核的 `writev` 不会跳过 `iov_base = NULL` 的条目，而是返回错误 `EFAULT`。

**为什么能工作**:
musl 的 printf 实现有时会传入空的 iovec 条目，跳过它们不影响输出结果。

---

## 4. mmap 权限忽略

**位置**: `src/memory.rs`, `src/syscall.rs`

**当前实现**:

```rust
pub fn mmap(&mut self, addr: u64, size: u64, fixed: bool) -> u64 {
    // 完全忽略 prot 参数（PROT_READ, PROT_WRITE, PROT_EXEC, PROT_NONE）
}
```

**问题**:

1. `PROT_NONE` 页应该不可访问，访问时应该触发 SIGSEGV
2. `PROT_READ` 只读页写入应该触发 SIGSEGV
3. `PROT_EXEC` 应该控制代码执行权限

**为什么能工作**:

- musl 用 `PROT_NONE` 创建保护页来检测堆下溢，但正常程序不会访问保护页
- 我们的模拟器不区分读/写/执行权限

**正确实现需要**:

1. 维护每页的权限位图
2. 在 `read_*` / `write_*` 时检查权限
3. 权限违规时触发信号处理

---

## 5. CSR 写入忽略

**位置**: `src/cpu.rs`

**当前实现**:

```rust
Instruction::Csrrw { rd, rs1, csr } => {
    let val = self.read_csr(csr);
    self.write_reg(rd, val);
    // csr = rs1 被忽略
    let _ = rs1;
}
```

**问题**:
用户模式程序可以写入某些 CSR（如 fflags, frm, fcsr），但我们忽略了所有写入。

**为什么能工作**:
CoreMark 不依赖 CSR 写入功能。

---

## 6. set_tid_address 简化

**位置**: `src/syscall.rs`

**当前实现**:

```rust
SYS_SET_TID_ADDRESS => (1, false),  // 永远返回 1
```

**问题**:
`set_tid_address` 应该：

1. 设置 `clear_child_tid` 指针
2. 返回当前线程 ID

**为什么能工作**:
单线程程序不依赖线程 ID 的具体值，返回任何非零值都可以。

## 7.SYS_RT_SIGNACTION 信号机制未实现

直接返回0，没有实现信号机制

## ioctl 直接返回0

暂未实现，过于复杂。

---



**最后更新**: 2026-02-01
