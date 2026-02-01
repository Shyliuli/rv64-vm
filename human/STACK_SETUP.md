# 栈初始化说明

## 当前状态

`src/main.rs` 中设置栈上的 argc/argv/envp/auxv。

**已实现**:
- [x] argc = 0
- [x] argv = NULL
- [x] envp = NULL
- [x] auxv 基本条目（AT_PAGESZ, AT_PHDR, AT_PHNUM, AT_PHENT）

**未实现**:
- [ ] 命令行参数传递
- [ ] 环境变量传递
- [ ] 完整的 auxv（见 `human/HACKS.md`）

```rust
let sp = {
    let mut sp = mem.stack_top();

    // auxv（辅助向量）
    sp -= 16;
    mem.write_64(sp, 0);      // AT_NULL
    mem.write_64(sp + 8, 0);

    sp -= 16;
    mem.write_64(sp, 6);      // AT_PAGESZ
    mem.write_64(sp + 8, 4096);

    sp -= 16;
    mem.write_64(sp, 3);      // AT_PHDR
    mem.write_64(sp + 8, elf.base_addr() + 64);

    sp -= 16;
    mem.write_64(sp, 5);      // AT_PHNUM
    mem.write_64(sp + 8, elf.segments().len() as u64);

    sp -= 16;
    mem.write_64(sp, 4);      // AT_PHENT
    mem.write_64(sp + 8, 56);

    // envp 结束
    sp -= 8;
    mem.write_64(sp, 0);
    // argv 结束
    sp -= 8;
    mem.write_64(sp, 0);
    // argc = 0
    sp -= 8;
    mem.write_64(sp, 0);
    sp
};
```

## 为什么需要这个

Linux 内核在 `execve` 系统调用时，会在新进程的栈上设置：

```
高地址
┌─────────────────┐
│   (随机填充)     │
├─────────────────┤
│   环境变量字符串  │
│   argv 字符串    │
├─────────────────┤
│   NULL (auxv结束)│
│   auxv entries  │  ← 辅助向量（AT_PAGESZ, AT_PHDR 等）
├─────────────────┤
│   NULL (envp结束)│
│   envp[n-1]     │
│   ...           │
│   envp[0]       │  ← 环境变量指针数组
├─────────────────┤
│   NULL (argv结束)│
│   argv[argc-1]  │
│   ...           │
│   argv[0]       │  ← 参数指针数组
├─────────────────┤
│   argc          │  ← SP 指向这里
└─────────────────┘
低地址
```

C 库的 `_start` 函数期望栈上已经有这些数据。

## 未来改进方向

### 1. 创建独立模块

```rust
// src/loader.rs
pub struct ProcessLoader {
    // ...
}

impl ProcessLoader {
    pub fn setup_stack(
        mem: &mut Memory,
        args: &[&str],
        env: &[&str],
        elf: &ElfFile,
    ) -> u64 {
        // 返回初始 SP
    }
}
```

### 2. 支持命令行参数

```bash
./rv64-vm program.rv64 arg1 arg2
```

需要：
- 解析命令行参数
- 将参数字符串写入栈
- 设置 argv 指针数组

### 3. 支持环境变量

可以选择：
- 传递宿主的环境变量
- 允许用户指定环境变量

### 4. 支持 auxv（辅助向量）

某些程序依赖 auxv 中的信息：
- `AT_PAGESZ` - 页大小
- `AT_PHDR` - 程序头地址
- `AT_PHNUM` - 程序头数量
- `AT_ENTRY` - 入口点
- `AT_RANDOM` - 随机数种子地址

### 5. 参考实现

- QEMU user mode: `linux-user/elfload.c`
- riscv-pk (proxy kernel): `pk/pk.c`

---
**最后更新**: 2026-02-01
