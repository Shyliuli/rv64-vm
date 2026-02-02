/// 内存管理相关系统调用
/// brk, mmap, munmap, mprotect

use crate::memory::Memory;

/// brk(addr) - 设置程序断点（堆顶）
pub fn sys_brk(addr: u64, mem: &mut Memory) -> u64 {
    mem.set_brk(addr)
}

/// mmaw(addr, length, prot, flags, fd, offset) - 内存映射
const MAP_FIXED: u64 = 0x10;

pub fn sys_mmap(
    addr: u64,
    length: u64,
    _prot: u64,
    flags: u64,
    _fd: u64,
    _offset: u64,
    mem: &mut Memory,
) -> u64 {
    let fixed = (flags & MAP_FIXED) != 0;
    mem.mmap(addr, length, fixed)
}

/// munmap(addr, length) - 取消内存映射
pub fn sys_munmap(addr: u64, length: u64, mem: &mut Memory) -> u64 {
    mem.munmap(addr, length) as u64
}
