/// 系统调用处理模块
/// 将 RISC-V Linux 系统调用转发到宿主系统
mod fd;
mod fs;
mod io;
mod mem;
mod misc;
mod process;

pub use fd::FdTable;

use crate::memory::Memory;
use log::{debug, warn};

// ========== 系统调用号（RISC-V Linux ABI）==========
const SYS_GETCWD: u64 = 17;
const SYS_DUP: u64 = 23;
const SYS_DUP3: u64 = 24;
const SYS_FCNTL: u64 = 25;
const SYS_MKDIRAT: u64 = 34;
const SYS_UNLINKAT: u64 = 35;
const SYS_FCHOWNAT: u64 = 54;
const SYS_FACCESSAT: u64 = 48;
const SYS_IOCTL: u64 = 29;
const SYS_OPENAT: u64 = 56;
const SYS_CLOSE: u64 = 57;
const SYS_PIPE2: u64 = 59;
const SYS_GETDENTS64: u64 = 61;
const SYS_READ: u64 = 63;
const SYS_READV: u64 = 65;
const SYS_WRITE: u64 = 64;
const SYS_WRITEV: u64 = 66;
const SYS_PSELECT6: u64 = 72;
const SYS_LSEEK: u64 = 62;
const SYS_READLINKAT: u64 = 78;
const SYS_NEWFSTATAT: u64 = 79;
const SYS_FSTAT: u64 = 80;
const SYS_EXIT: u64 = 93;
const SYS_EXIT_GROUP: u64 = 94;
const SYS_SET_TID_ADDRESS: u64 = 96;
const SYS_FUTEX: u64 = 98;
const SYS_SET_ROBUST_LIST: u64 = 99;
const SYS_CLOCK_GETTIME: u64 = 113;
const SYS_BRK: u64 = 214;
const SYS_MUNMAP: u64 = 215;
const SYS_MMAP: u64 = 222;
const SYS_MPROTECT: u64 = 226;
const SYS_MADVISE: u64 = 233;
const SYS_RISCV_HWPROBE: u64 = 258;
const SYS_PRLIMIT64: u64 = 261;
const SYS_RENAMEAT2: u64 = 276;
const SYS_GETRANDOM: u64 = 278;
const SYS_RSEQ: u64 = 293;
const SYS_RT_SIGNACTION: u64 = 134;
const SYS_RT_SIGPROCMASK: u64 = 135;
const SYS_UNAME: u64 = 160;
const SYS_PRCTL: u64 = 167;
const SYS_GETPID: u64 = 172;
const SYS_GETPPID: u64 = 173;
const SYS_GETUID: u64 = 174;
const SYS_GETEUID: u64 = 175;
const SYS_GETGID: u64 = 176;
const SYS_GETEGID: u64 = 177;
const SYS_GETTID: u64 = 178;
const SYS_SYSINFO: u64 = 179;
/// 系统调用名称（用于日志）
fn syscall_name(num: u64) -> &'static str {
    match num {
        SYS_GETCWD => "getcwd",
        SYS_DUP => "dup",
        SYS_DUP3 => "dup3",
        SYS_FCNTL => "fcntl",
        SYS_MKDIRAT => "mkdirat",
        SYS_UNLINKAT => "unlinkat",
        SYS_FCHOWNAT => "fchownat",
        SYS_FACCESSAT => "faccessat",
        SYS_IOCTL => "ioctl",
        SYS_OPENAT => "openat",
        SYS_CLOSE => "close",
        SYS_PIPE2 => "pipe2",
        SYS_GETDENTS64 => "getdents64",
        SYS_READ => "read",
        SYS_READV => "readv",
        SYS_WRITE => "write",
        SYS_WRITEV => "writev",
        SYS_PSELECT6 => "pselect6",
        SYS_LSEEK => "lseek",
        SYS_READLINKAT => "readlinkat",
        SYS_NEWFSTATAT => "newfstatat",
        SYS_FSTAT => "fstat",
        SYS_EXIT => "exit",
        SYS_EXIT_GROUP => "exit_group",
        SYS_SET_TID_ADDRESS => "set_tid_address",
        SYS_FUTEX => "futex",
        SYS_SET_ROBUST_LIST => "set_robust_list",
        SYS_CLOCK_GETTIME => "clock_gettime",
        SYS_BRK => "brk",
        SYS_MUNMAP => "munmap",
        SYS_MMAP => "mmap",
        SYS_MPROTECT => "mprotect",
        SYS_MADVISE => "madvise",
        SYS_RISCV_HWPROBE => "riscv_hwprobe",
        SYS_RENAMEAT2 => "renameat2",
        SYS_GETRANDOM => "getrandom",
        SYS_PRLIMIT64 => "prlimit64",
        SYS_RSEQ => "rseq",
        SYS_RT_SIGNACTION => "rt_sigaction",
        SYS_RT_SIGPROCMASK => "rt_sigprocmask",
        SYS_UNAME => "uname",
        SYS_PRCTL => "prctl",
        SYS_GETPID => "getpid",
        SYS_GETPPID => "getppid",
        SYS_GETUID => "getuid",
        SYS_GETEUID => "geteuid",
        SYS_GETGID => "getgid",
        SYS_GETEGID => "getegid",
        SYS_GETTID => "gettid",
        SYS_SYSINFO => "sysinfo",
        _ => "unknown",
    }
}

/// 处理系统调用
/// 返回 (返回值, 是否停止)
pub fn handle_syscall(
    syscall_num: u64,
    a0: u64,
    a1: u64,
    a2: u64,
    a3: u64,
    a4: u64,
    a5: u64,
    mem: &mut Memory,
    fd_table: &mut FdTable,
    exe_path: &str,
) -> (u64, bool) {
    let (ret, stop) = match syscall_num {
        // 进程控制
        SYS_EXIT | SYS_EXIT_GROUP => {
            debug!("{}({}) -> exit", syscall_name(syscall_num), a0);
            return (a0, true);
        }

        // I/O
        SYS_READ => (io::sys_read(a0, a1, a2, mem, fd_table), false),
        SYS_READV => (io::sys_readv(a0, a1, a2, mem, fd_table), false),
        SYS_WRITE => (io::sys_write(a0, a1, a2, mem, fd_table), false),
        SYS_WRITEV => (io::sys_writev(a0, a1, a2, mem, fd_table), false),
        SYS_PSELECT6 => {
            let ret = io::sys_pselect6(a0, a1, a2, a3, a4, a5, mem, fd_table);
            debug!(
                "pselect6({}, {:#x}, {:#x}, {:#x}, {:#x}, {:#x}) = {}",
                a0, a1, a2, a3, a4, a5, ret as i64
            );
            (ret, false)
        }
        SYS_LSEEK => {
            let ret = io::sys_lseek(a0, a1, a2, fd_table);
            debug!("lseek({}, {}, {}) = {}", a0, a1 as i64, a2, ret as i64);
            (ret, false)
        }
        SYS_IOCTL => {
            let ret = io::sys_ioctl(a0, a1, a2, mem, fd_table);
            debug!("ioctl({}, {:#x}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }

        // 文件描述符操作
        SYS_DUP => {
            let ret = match fd_table.dup(a0) {
                Ok(new_fd) => new_fd,
                Err(_) => (-libc::EBADF as i64) as u64,
            };
            debug!("dup({}) = {}", a0, ret as i64);
            (ret, false)
        }
        SYS_DUP3 => {
            let ret = match fd_table.dup2(a0, a1) {
                Ok(new_fd) => new_fd,
                Err(_) => (-libc::EBADF as i64) as u64,
            };
            debug!("dup3({}, {}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }

        // 文件系统
        SYS_GETCWD => {
            let ret = fs::sys_getcwd(a0, a1, mem);
            debug!("getcwd({:#x}, {}) = {:#x}", a0, a1, ret);
            (ret, false)
        }
        SYS_MKDIRAT => {
            let ret = fs::sys_mkdirat(a0, a1, a2, mem);
            debug!(
                "mkdirat({}, {:#x}, {:#o}) = {}",
                a0 as i32, a1, a2, ret as i64
            );
            (ret, false)
        }
        SYS_UNLINKAT => {
            let ret = fs::sys_unlinkat(a0, a1, a2, mem);
            debug!(
                "unlinkat({}, {:#x}, {:#x}) = {}",
                a0 as i32, a1, a2, ret as i64
            );
            (ret, false)
        }
        SYS_FCHOWNAT => {
            let ret = fs::sys_fchownat(a0, a1, a2, a3, a4, mem);
            debug!(
                "fchownat({}, {:#x}, {}, {}, {:#x}) = {}",
                a0 as i32, a1, a2, a3, a4, ret as i64
            );
            (ret, false)
        }
        SYS_FACCESSAT => {
            let ret = fs::sys_faccessat(a0, a1, a2, a3, mem);
            debug!(
                "faccessat({}, {:#x}, {}, {:#x}) = {}",
                a0 as i32, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_RENAMEAT2 => {
            let ret = fs::sys_renameat2(a0, a1, a2, a3, a4, mem);
            debug!(
                "renameat2({}, {:#x}, {}, {:#x}, {:#x}) = {}",
                a0 as i32, a1, a2 as i32, a3, a4, ret as i64
            );
            (ret, false)
        }
        SYS_FCNTL => {
            let ret = fs::sys_fcntl(a0, a1, a2, fd_table);
            debug!("fcntl({}, {}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }
        SYS_OPENAT => {
            let ret = fs::sys_openat(a0, a1, a2, a3, mem, fd_table);
            debug!(
                "openat({}, {:#x}, {:#x}, {:#o}) = {}",
                a0 as i32, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_CLOSE => {
            let ret = fs::sys_close(a0, fd_table);
            debug!("close({}) = {}", a0, ret as i64);
            (ret, false)
        }
        SYS_PIPE2 => {
            let mut fds = [0i32; 2];
            let ret = unsafe { libc::pipe2(fds.as_mut_ptr(), a1 as i32) };
            if ret < 0 {
                let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
                ((-(errno as i64)) as u64, false)
            } else {
                let guest_read = fd_table.insert(fds[0] as u64);
                let guest_write = fd_table.insert(fds[1] as u64);
                mem.write_32(a0, guest_read as u32);
                mem.write_32(a0 + 4, guest_write as u32);
                debug!(
                    "pipe2({:#x}, {:#x}) = 0 [read={}, write={}]",
                    a0, a1, guest_read, guest_write
                );
                (0, false)
            }
        }
        SYS_FSTAT => {
            let ret = fs::sys_fstat(a0, a1, mem, fd_table);
            debug!("fstat({}, {:#x}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_NEWFSTATAT => {
            let ret = fs::sys_newfstatat(a0, a1, a2, a3, mem);
            debug!(
                "newfstatat({}, {:#x}, {:#x}, {:#x}) = {}",
                a0 as i32, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_READLINKAT => {
            let ret = fs::sys_readlinkat(a0, a1, a2, a3, mem, exe_path);
            debug!(
                "readlinkat({}, {:#x}, {:#x}, {}) = {}",
                a0 as i32, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_GETDENTS64 => {
            let ret = fs::sys_getdents64(a0, a1, a2, mem, fd_table);
            debug!("getdents64({}, {:#x}, {}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }

        // 内存管理
        SYS_BRK => {
            let ret = mem::sys_brk(a0, mem);
            debug!("brk({:#x}) = {:#x}", a0, ret);
            (ret, false)
        }
        SYS_MMAP => {
            let ret = mem::sys_mmap(a0, a1, a2, a3, a4, a5, mem, fd_table);
            debug!(
                "mmap({:#x}, {}, prot={:#x}, flags={:#x}, fd={}, off={}) = {:#x}",
                a0, a1, a2, a3, a4 as i64, a5, ret
            );
            (ret, false)
        }
        SYS_MUNMAP => {
            let ret = mem::sys_munmap(a0, a1, mem);
            debug!("munmap({:#x}, {}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_MPROTECT => {
            debug!("mprotect({:#x}, {}, {:#x}) = 0 (ignored)", a0, a1, a2);
            (0, false)
        }
        SYS_MADVISE => {
            debug!("madvise({:#x}, {}, {}) = 0 (ignored)", a0, a1, a2);
            (0, false)
        }

        // 进程/线程
        SYS_SET_TID_ADDRESS => {
            let ret = process::sys_set_tid_address(a0);
            debug!("set_tid_address({:#x}) = {}", a0, ret);
            (ret, false)
        }
        SYS_FUTEX => {
            let ret = process::sys_futex(a0, a1, a2, a3, a4, a5, mem);
            debug!("futex({:#x}, {}, {}, ...) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }
        SYS_SET_ROBUST_LIST => {
            let ret = process::sys_set_robust_list();
            debug!("set_robust_list({:#x}, {}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_RSEQ => {
            let ret = process::sys_rseq();
            debug!("rseq(...) = {} (not supported)", ret as i64);
            (ret, false)
        }
        SYS_GETTID => {
            let ret = process::sys_gettid();
            debug!("gettid() = {}", ret);
            (ret, false)
        }
        SYS_PRCTL => {
            let ret = process::sys_prctl(a0, a1, a2, a3, a4);
            debug!(
                "prctl({}, {:#x}, {:#x}, {:#x}, {:#x}) = {}",
                a0, a1, a2, a3, a4, ret as i64
            );
            (ret, false)
        }
        SYS_GETPID => {
            let ret = process::sys_getpid();
            debug!("getpid() = {}", ret);
            (ret, false)
        }
        SYS_GETPPID => {
            let ret = process::sys_getppid();
            debug!("getppid() = {}", ret);
            (ret, false)
        }
        SYS_GETUID => {
            let ret = process::sys_getuid();
            debug!("getuid() = {}", ret);
            (ret, false)
        }
        SYS_GETEUID => {
            let ret = process::sys_geteuid();
            debug!("geteuid() = {}", ret);
            (ret, false)
        }
        SYS_GETGID => {
            let ret = process::sys_getgid();
            debug!("getgid() = {}", ret);
            (ret, false)
        }
        SYS_GETEGID => {
            let ret = process::sys_getegid();
            debug!("getegid() = {}", ret);
            (ret, false)
        }
        SYS_RT_SIGPROCMASK => {
            debug!(
                "rt_sigprocmask({}, {:#x}, {:#x}, {}) = 0 (ignored)",
                a0, a1, a2, a3
            );
            (0, false)
        }
        SYS_UNAME => {
            let ret = misc::sys_uname(a0, mem);
            debug!("uname({:#x}) = {}", a0, ret as i64);
            (ret, false)
        }

        // 杂项
        SYS_CLOCK_GETTIME => {
            let ret = misc::sys_clock_gettime(a0, a1, mem);
            debug!("clock_gettime({}, {:#x}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_GETRANDOM => {
            let ret = misc::sys_getrandom(a0, a1, a2, mem);
            debug!("getrandom({:#x}, {}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }
        SYS_PRLIMIT64 => {
            let ret = misc::sys_prlimit64(a0, a1, a2, a3, mem);
            debug!(
                "prlimit64({}, {}, {:#x}, {:#x}) = {}",
                a0, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_RISCV_HWPROBE => {
            let ret = misc::sys_riscv_hwprobe(a0, a1, a2, a3, a4, mem);
            debug!("riscv_hwprobe(...) = {}", ret as i64);
            (ret, false)
        }
        SYS_RT_SIGNACTION => {
            let ret = 0;
            debug!(
                "HACK!! rt_sigaction({}, {:#x}, {:#x}, {}) = {}",
                a0, a1, a2, a3, ret as i64
            );
            (ret, false)
        }
        SYS_SYSINFO => {
            debug!("sysinfo({:#x}) = -ENOSYS (not implemented)", a0);
            ((-libc::ENOSYS as i64) as u64, false)
        }

        _ => {
            warn!(
                "未实现的系统调用: {} ({})",
                syscall_num,
                syscall_name(syscall_num)
            );
            ((-libc::ENOSYS as i64) as u64, false)
        }
    };
    (ret, stop)
}
