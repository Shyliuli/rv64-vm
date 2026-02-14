use super::FdTable;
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
    fd: u64,
    offset: u64,
    mem: &mut Memory,
    fd_table: &FdTable,
) -> u64 {
    let fixed = (flags & MAP_FIXED) != 0;
    let result = mem.mmap(addr, length, fixed);

    // 如果是文件映射，读取文件内容到映射区域
    if fd as i64 != -1 {
        if let Some(host_fd) = fd_table.get(fd) {
            let buf_ptr = mem.ptr_mut(result) as *mut libc::c_void;
            let read_len = length as usize;
            unsafe {
                libc::pread(host_fd as i32, buf_ptr, read_len, offset as i64);
            }
        }
    }

    result
}

/// munmap(addr, length) - 取消内存映射
pub fn sys_munmap(addr: u64, length: u64, mem: &mut Memory) -> u64 {
    mem.munmap(addr, length) as u64
}
