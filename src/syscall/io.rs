use std::io::Write;

use super::FdTable;
/// I/O 相关系统调用
/// read, readv, write, writev, lseek
use crate::memory::Memory;
use log::debug;

fn fdset_bit_is_set(mem: &Memory, fdset_addr: u64, fd: usize) -> bool {
    let word_idx = fd / 64;
    let bit_idx = fd % 64;
    let word = mem.read_64(fdset_addr + (word_idx as u64) * 8);
    ((word >> bit_idx) & 1) != 0
}

fn fdset_set_bit(mem: &mut Memory, fdset_addr: u64, fd: usize) {
    let word_idx = fd / 64;
    let bit_idx = fd % 64;
    let word_addr = fdset_addr + (word_idx as u64) * 8;
    let word = mem.read_64(word_addr);
    mem.write_64(word_addr, word | (1u64 << bit_idx));
}

fn fdset_clear_all(mem: &mut Memory, fdset_addr: u64, words: usize) {
    for i in 0..words {
        mem.write_64(fdset_addr + (i as u64) * 8, 0);
    }
}

fn timespec_to_poll_timeout_ms(timeout_addr: u64, mem: &Memory) -> Result<i32, i32> {
    if timeout_addr == 0 {
        return Ok(-1);
    }

    let tv_sec = mem.read_64(timeout_addr) as i64;
    let tv_nsec = mem.read_64(timeout_addr + 8) as i64;
    if tv_sec < 0 || !(0..1_000_000_000).contains(&tv_nsec) {
        return Err(libc::EINVAL);
    }

    let timeout_ms = (tv_sec as i128) * 1000 + ((tv_nsec as i128 + 999_999) / 1_000_000);
    Ok(timeout_ms.min(i32::MAX as i128) as i32)
}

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
    let ret = if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    };
    debug!(
        "write({}, {:#x}, {}) = {}",
        guest_fd, buf, count, ret as i64
    );
    std::io::stdout().flush().unwrap();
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
        libc::read(
            host_fd as i32,
            temp.as_mut_ptr() as *mut libc::c_void,
            temp.len(),
        )
    };
    let ret = if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        mem.write_bytes(buf, &temp[..ret as usize]);
        ret as u64
    };
    debug!("read({}, {:#x}, {}) = {}", guest_fd, buf, count, ret as i64);
    ret
}

/// readv(fd, iov, iovcnt) - 从多个缓冲区读取
pub fn sys_readv(
    guest_fd: u64,
    iov: u64,
    iovcnt: u64,
    mem: &mut Memory,
    fd_table: &FdTable,
) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd,
        None => return (-libc::EBADF as i64) as u64,
    };

    let mut vecs: Vec<libc::iovec> = Vec::with_capacity(iovcnt as usize);
    for i in 0..iovcnt {
        let iovec_addr = iov + i * 16;
        let iov_base = mem.read_64(iovec_addr);
        let iov_len = mem.read_64(iovec_addr + 8);
        log::debug!("readv: iov[{}] base={:#x} len={}", i, iov_base, iov_len);
        if iov_len == 0 {
            continue;
        }
        if iov_base == 0 {
            return (-libc::EFAULT as i64) as u64;
        }
        let ptr = mem.ptr_mut(iov_base) as *mut libc::c_void;
        vecs.push(libc::iovec {
            iov_base: ptr,
            iov_len: iov_len as usize,
        });
    }

    if vecs.is_empty() {
        return 0;
    }

    let ret = unsafe { libc::readv(host_fd as i32, vecs.as_ptr(), vecs.len() as i32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

/// ioctl(fd, request, arg) - 设备控制
/// 终端相关 ioctl 转发给宿主机，termios 布局在 RISC-V 和 x86_64 上一致
pub fn sys_ioctl(
    guest_fd: u64,
    request: u64,
    arg: u64,
    mem: &mut Memory,
    fd_table: &FdTable,
) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd as i32,
        None => return (-libc::EBADF as i64) as u64,
    };
    let ret = if arg == 0 {
        unsafe { libc::ioctl(host_fd, request as libc::c_ulong) }
    } else {
        let ptr = mem.ptr_mut(arg) as *mut libc::c_void;
        unsafe { libc::ioctl(host_fd, request as libc::c_ulong, ptr) }
    };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

/// lseek(fd, offset, whence) - 调整文件偏移
pub fn sys_lseek(guest_fd: u64, offset: u64, whence: u64, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd,
        None => return (-libc::EBADF as i64) as u64,
    };
    let ret = unsafe { libc::lseek(host_fd as i32, offset as i64, whence as i32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

pub fn sys_pselect6(
    nfds: u64,
    readfds: u64,
    writefds: u64,
    exceptfds: u64,
    timeout: u64,
    _sigmask: u64,
    mem: &mut Memory,
    fd_table: &FdTable,
) -> u64 {
    let nfds = match usize::try_from(nfds) {
        Ok(v) => v,
        Err(_) => return (-libc::EINVAL as i64) as u64,
    };

    let timeout_ms = match timespec_to_poll_timeout_ms(timeout, mem) {
        Ok(v) => v,
        Err(errno) => return (-(errno as i64)) as u64,
    };

    if nfds == 0 {
        let ret = unsafe { libc::poll(std::ptr::null_mut(), 0, timeout_ms) };
        if ret < 0 {
            let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
            return (-(errno as i64)) as u64;
        }
        return ret as u64;
    }

    let mut pollfds: Vec<libc::pollfd> = Vec::new();
    let mut guest_fds: Vec<usize> = Vec::new();

    for guest_fd in 0..nfds {
        let mut events: i16 = 0;
        if readfds != 0 && fdset_bit_is_set(mem, readfds, guest_fd) {
            events |= libc::POLLIN;
        }
        if writefds != 0 && fdset_bit_is_set(mem, writefds, guest_fd) {
            events |= libc::POLLOUT;
        }
        if exceptfds != 0 && fdset_bit_is_set(mem, exceptfds, guest_fd) {
            events |= libc::POLLPRI;
        }
        if events == 0 {
            continue;
        }

        let host_fd = match fd_table.get(guest_fd as u64) {
            Some(fd) => fd as i32,
            None => return (-libc::EBADF as i64) as u64,
        };

        pollfds.push(libc::pollfd {
            fd: host_fd,
            events,
            revents: 0,
        });
        guest_fds.push(guest_fd);
    }

    let poll_ret = unsafe {
        libc::poll(
            pollfds.as_mut_ptr(),
            pollfds.len() as libc::nfds_t,
            timeout_ms,
        )
    };
    if poll_ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        return (-(errno as i64)) as u64;
    }

    let words = nfds.div_ceil(64);
    if readfds != 0 {
        fdset_clear_all(mem, readfds, words);
    }
    if writefds != 0 {
        fdset_clear_all(mem, writefds, words);
    }
    if exceptfds != 0 {
        fdset_clear_all(mem, exceptfds, words);
    }

    let mut ready_count = 0u64;
    for (idx, pollfd) in pollfds.iter().enumerate() {
        let guest_fd = guest_fds[idx];
        let mut ready_for_this_fd = false;

        if readfds != 0
            && (pollfd.events & libc::POLLIN) != 0
            && (pollfd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0
        {
            fdset_set_bit(mem, readfds, guest_fd);
            ready_for_this_fd = true;
        }
        if writefds != 0
            && (pollfd.events & libc::POLLOUT) != 0
            && (pollfd.revents & (libc::POLLOUT | libc::POLLERR)) != 0
        {
            fdset_set_bit(mem, writefds, guest_fd);
            ready_for_this_fd = true;
        }
        if exceptfds != 0
            && (pollfd.events & libc::POLLPRI) != 0
            && (pollfd.revents & libc::POLLPRI) != 0
        {
            fdset_set_bit(mem, exceptfds, guest_fd);
            ready_for_this_fd = true;
        }

        if ready_for_this_fd {
            ready_count += 1;
        }
    }

    ready_count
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
