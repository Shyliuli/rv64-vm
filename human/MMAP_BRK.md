# mmap 和 brk 内存管理

## 当前实现

### 内存布局

```
高地址
┌─────────────────┐ STACK_BASE + STACK_SIZE
│      栈         │ stack: Vec<u8>
├─────────────────┤ STACK_BASE (0x7FFF_FFF0_0000)
│     (空隙)      │
├─────────────────┤ MMAP_BASE + mmap_data.len()
│     mmap        │ mmap_data: Vec<u8> + mmap_pages: Vec<bool>
├─────────────────┤ MMAP_BASE (0x7FF0_0000_0000)
│     (空隙)      │
├─────────────────┤ brk_top
│      brk        │ brk_data: Vec<u8>（向上增长）
├─────────────────┤ brk_base
│     main        │ main: Vec<u8>（ELF 代码/数据）
└─────────────────┘ main_base
低地址
```

### brk 区域

- 从 ELF 结束后的页对齐地址开始
- 向上连续增长
- 不需要页位图（因为是连续的）

### mmap 区域

- 独立的高地址区域（MMAP_BASE = 0x7FF0_0000_0000）
- 使用页位图 `mmap_pages: Vec<bool>` 跟踪每页是否使用
- 分配时从末尾向前找空闲页

## mmap 行为

### 普通分配 `mmap(NULL, size, ...)`

从 mmap 区域分配，返回高地址。

### MAP_FIXED `mmap(addr, size, MAP_FIXED, ...)`

**在 mmap 区域**：正确处理，在 mmap_pages 中标记为已使用。

**在 brk 区域**：直接返回成功，不做任何事情。
- 原因：brk 区域是连续的，内存已经存在
- musl 用这个在堆底部创建保护页（PROT_NONE）

**在 main 区域**：直接返回成功（忽略）。

## 限制

1. **权限忽略**：PROT_NONE/PROT_READ/PROT_WRITE/PROT_EXEC 都被忽略
2. **文件映射不支持**：只支持匿名映射（MAP_ANONYMOUS）
3. **munmap 简化**：只处理 mmap 区域的释放，brk 区域的 munmap 被忽略

## 参考

详见 `human/HACKS.md` 中的 "mmap 权限忽略" 部分。

---
**最后更新**: 2026-02-01
