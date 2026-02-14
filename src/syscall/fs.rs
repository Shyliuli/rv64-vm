use super::FdTable;
/// 文件系统相关系统调用
/// openat, close, fstat, readlinkat
use crate::memory::Memory;
use log::debug;

/// openat(dirfd, pathname, flags, mode) - 打开文件
pub fn sys_openat(
    dirfd: u64,
    pathname: u64,
    flags: u64,
    mode: u64,
    mem: &Memory,
    fd_table: &mut FdTable,
) -> u64 {
    let path = mem.read_cstring(pathname);
    debug!("openat: path = {:?}", path);
    let path_ptr = mem.ptr(pathname) as *const i8;
    let host_fd = unsafe { libc::openat(dirfd as i32, path_ptr, flags as i32, mode as u32) };
    if host_fd < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        debug!("openat failed: errno = {}", errno);
        (-(errno as i64)) as u64
    } else {
        fd_table.insert(host_fd as u64)
    }
}

/// mkdirat(dirfd, pathname, mode) - 创建目录
pub fn sys_mkdirat(dirfd: u64, pathname: u64, mode: u64, mem: &Memory) -> u64 {
    let path = mem.read_cstring(pathname);
    debug!("mkdirat: path = {:?}", path);
    let path_ptr = mem.ptr(pathname) as *const i8;
    let ret = unsafe { libc::mkdirat(dirfd as i32, path_ptr, mode as u32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        0
    }
}

/// unlinkat(dirfd, pathname, flags) - 删除文件或目录
pub fn sys_unlinkat(dirfd: u64, pathname: u64, flags: u64, mem: &Memory) -> u64 {
    let path = mem.read_cstring(pathname);
    debug!("unlinkat: path = {:?}", path);
    let path_ptr = mem.ptr(pathname) as *const i8;
    let ret = unsafe { libc::unlinkat(dirfd as i32, path_ptr, flags as i32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        0
    }
}

/// fcntl(fd, cmd, arg) - 文件控制
pub fn sys_fcntl(guest_fd: u64, cmd: u64, arg: u64, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd as i32,
        None => return (-9i64) as u64, // EBADF
    };
    let ret = unsafe { libc::fcntl(host_fd, cmd as i32, arg) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

/// close(fd) - 关闭文件描述符
pub fn sys_close(guest_fd: u64, fd_table: &mut FdTable) -> u64 {
    match fd_table.close(guest_fd) {
        Some(host_fd) => {
            let ret = unsafe { libc::close(host_fd as i32) };
            if ret < 0 {
                (-1i64) as u64
            } else {
                0
            }
        }
        None => 0, // fd 不存在或是保护的 fd，假装成功
    }
}

/// 将 x86_64 stat 转换为 RISC-V stat 布局写入 guest 内存
fn write_stat_to_guest(stat: &libc::stat, statbuf: u64, mem: &mut Memory) {
    // RISC-V stat 布局:
    //   0: st_dev (u64)
    //   8: st_ino (u64)
    //  16: st_mode (u32)
    //  20: st_nlink (u32)
    //  24: st_uid (u32)
    //  28: st_gid (u32)
    //  32: st_rdev (u64)
    //  40: __pad1 (u64)
    //  48: st_size (i64)
    //  56: st_blksize (i32)
    //  60: __pad2 (i32)
    //  64: st_blocks (i64)
    //  72: st_atime (i64)
    //  80: st_atime_nsec (u64)
    //  88: st_mtime (i64)
    //  96: st_mtime_nsec (u64)
    // 104: st_ctime (i64)
    // 112: st_ctime_nsec (u64)
    // 120: __unused4 (u32)
    // 124: __unused5 (u32)
    mem.write_64(statbuf + 0, stat.st_dev);
    mem.write_64(statbuf + 8, stat.st_ino);
    mem.write_32(statbuf + 16, stat.st_mode);
    mem.write_32(statbuf + 20, stat.st_nlink as u32);
    mem.write_32(statbuf + 24, stat.st_uid);
    mem.write_32(statbuf + 28, stat.st_gid);
    mem.write_64(statbuf + 32, stat.st_rdev);
    mem.write_64(statbuf + 40, 0); // __pad1
    mem.write_64(statbuf + 48, stat.st_size as u64);
    mem.write_32(statbuf + 56, stat.st_blksize as u32);
    mem.write_32(statbuf + 60, 0); // __pad2
    mem.write_64(statbuf + 64, stat.st_blocks as u64);
    mem.write_64(statbuf + 72, stat.st_atime as u64);
    mem.write_64(statbuf + 80, stat.st_atime_nsec as u64);
    mem.write_64(statbuf + 88, stat.st_mtime as u64);
    mem.write_64(statbuf + 96, stat.st_mtime_nsec as u64);
    mem.write_64(statbuf + 104, stat.st_ctime as u64);
    mem.write_64(statbuf + 112, stat.st_ctime_nsec as u64);
    mem.write_64(statbuf + 120, 0); // __unused4 + __unused5
}

/// fstat(fd, statbuf) - 获取文件状态
/// 将 x86_64 stat 转换为 RISC-V stat 布局写入 guest 内存
pub fn sys_fstat(guest_fd: u64, statbuf: u64, mem: &mut Memory, fd_table: &FdTable) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd as i32,
        None => return (-1i64) as u64,
    };

    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    let ret = unsafe { libc::fstat(host_fd, &mut stat) };
    if ret < 0 {
        return (-1i64) as u64;
    }

    write_stat_to_guest(&stat, statbuf, mem);
    0
}

/// readlinkat(dirfd, pathname, buf, bufsiz) - 读取符号链接
pub fn sys_readlinkat(
    dirfd: u64,
    pathname: u64,
    buf: u64,
    bufsiz: u64,
    mem: &mut Memory,
    exe_path: &str,
) -> u64 {
    let path = mem.read_cstring(pathname);

    // 特殊处理 /proc/self/exe
    if path == "/proc/self/exe" {
        let bytes = exe_path.as_bytes();
        let len = bytes.len().min(bufsiz as usize);
        mem.write_bytes(buf, &bytes[..len]);
        return len as u64;
    }

    // 其他符号链接：透传给宿主机
    let path_ptr = mem.ptr(pathname) as *const i8;
    let buf_ptr = mem.ptr(buf) as *mut i8;
    let ret = unsafe { libc::readlinkat(dirfd as i32, path_ptr, buf_ptr, bufsiz as usize) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

/// getdents64(fd, dirp, count) - 读取目录项
pub fn sys_getdents64(
    guest_fd: u64,
    dirp: u64,
    count: u64,
    mem: &mut Memory,
    fd_table: &FdTable,
) -> u64 {
    let host_fd = match fd_table.get(guest_fd) {
        Some(fd) => fd as i32,
        None => return (-libc::EBADF as i64) as u64,
    };
    let buf_ptr = mem.ptr_mut(dirp) as *mut libc::c_void;
    let ret = unsafe { libc::syscall(libc::SYS_getdents64, host_fd, buf_ptr, count as usize) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        ret as u64
    }
}

/// getcwd(buf, size) - 获取当前工作目录
pub fn sys_getcwd(buf: u64, size: u64, mem: &mut Memory) -> u64 {
    let buf_ptr = mem.ptr_mut(buf) as *mut i8;
    let ret = unsafe { libc::getcwd(buf_ptr, size as usize) };
    if ret.is_null() {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        buf // 成功返回 buf 地址
    }
}

/// faccessat(dirfd, pathname, mode, flags) - 检查文件访问权限
pub fn sys_faccessat(dirfd: u64, pathname: u64, mode: u64, flags: u64, mem: &Memory) -> u64 {
    let path = mem.read_cstring(pathname);
    debug!("faccessat: path = {:?}", path);
    let path_ptr = mem.ptr(pathname) as *const i8;
    let ret = unsafe { libc::faccessat(dirfd as i32, path_ptr, mode as i32, flags as i32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        0
    }
}

pub fn sys_fchownat(
    dirfd: u64,
    pathname: u64,
    owner: u64,
    group: u64,
    flags: u64,
    mem: &Memory,
) -> u64 {
    let path_ptr = mem.ptr(pathname) as *const i8;
    let ret = unsafe {
        libc::fchownat(
            dirfd as i32,
            path_ptr,
            owner as libc::uid_t,
            group as libc::gid_t,
            flags as i32,
        )
    };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        0
    }
}

pub fn sys_renameat2(
    olddirfd: u64,
    oldpath: u64,
    newdirfd: u64,
    newpath: u64,
    flags: u64,
    mem: &Memory,
) -> u64 {
    let oldpath_ptr = mem.ptr(oldpath) as *const i8;
    let newpath_ptr = mem.ptr(newpath) as *const i8;
    let ret = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            olddirfd as i32,
            oldpath_ptr,
            newdirfd as i32,
            newpath_ptr,
            flags,
        )
    };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        (-(errno as i64)) as u64
    } else {
        0
    }
}

/// newfstatat(dirfd, pathname, statbuf, flags) - 获取文件状态
/// 这是 stat/lstat 的底层实现
/// flags=0 时等价于 stat，flags=AT_SYMLINK_NOFOLLOW 时等价于 lstat
pub fn sys_newfstatat(
    dirfd: u64,
    pathname: u64,
    statbuf: u64,
    flags: u64,
    mem: &mut Memory,
) -> u64 {
    let path_ptr = mem.ptr(pathname) as *const i8;
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    let ret = unsafe { libc::fstatat(dirfd as i32, path_ptr, &mut stat, flags as i32) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        return (-(errno as i64)) as u64;
    }

    write_stat_to_guest(&stat, statbuf, mem);
    0
}
