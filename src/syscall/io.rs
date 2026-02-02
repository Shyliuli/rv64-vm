use std::io::Write;

/// I/O 相关系统调用
/// read, write, writev, ioctl

use crate::memory::Memory;
use super::FdTable;
use log::debug;

/// write(fd, buf, count) - 写入文件描述符
pub fn sys_write(guest_fd: u64, buf: u64, count: u64, mem: &Memory, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd,
        None => return (-libc::EBADF as i64) as u64,
    };
    let bytes = mem.read_bytes(buf, count as usize);
    let ret = unsafe {
        libc::write(
            host_fd as i32,
            bytes.as_ptr() as *const libc::c_void,
            bytes.len(),
        )
    };
    let ret = if ret < 0 { (-1i64) as u64 } else { ret as u64 };
    debug!("write({}, {:#x}, {}) = {}", guest_fd, buf, count, ret as i64);
    std::io::stdout().flush().unwrap(); // 必须强制刷新！
    ret
}

/// read(fd, buf, count) - 从文件描述符读取
pub fn sys_read(guest_fd: u64, buf: u64, count: u64, mem: &mut Memory, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd,
        None => return (-libc::EBADF as i64) as u64,
    };
    let mut temp = vec![0u8; count as usize];
    let ret = unsafe {
        libc::read(host_fd as i32, temp.as_mut_ptr() as *mut libc::c_void, temp.len())
    };
    let ret = if ret < 0 {
        (-1i64) as u64
    } else {
        mem.write_bytes(buf, &temp[..ret as usize]);
        ret as u64
    };
    debug!("read({}, {:#x}, {}) = {}", guest_fd, buf, count, ret as i64);
    ret
}


/// writev(fd, iov, iovcnt) - 写入多个缓冲区
pub fn sys_writev(guest_fd: u64, iov: u64, iovcnt: u64, mem: &Memory, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd,
        None => return (-libc::EBADF as i64) as u64,
    };
    let mut total = Vec::new();
    for i in 0..iovcnt {
        let iovec_addr = iov + i * 16;
        let iov_base = mem.read_64(iovec_addr);
        let iov_len = mem.read_64(iovec_addr + 8);
        log::debug!("writev: iov[{}] base={:#x} len={}", i, iov_base, iov_len);
        if iov_len > 0 && iov_base != 0 {
            let data = mem.read_bytes(iov_base, iov_len as usize);
            total.extend(data);
        }
    }
    let ret = unsafe {
        libc::write(
            host_fd as i32,
            total.as_ptr() as *const libc::c_void,
            total.len(),
        )
    };
    debug!("writev({}, {:#x}, {}) = {}", guest_fd, iov, iovcnt, ret);
    std::io::stdout().flush().unwrap(); // 必须强制刷新！
    ret as u64
}
