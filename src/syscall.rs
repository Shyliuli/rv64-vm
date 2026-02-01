/// 系统调用处理模块
/// 将 RISC-V Linux 系统调用转发到宿主系统

use crate::memory::Memory;
use log::{debug, warn};
use std::io::{stdout, stderr, Write};

// ========== 系统调用号（RISC-V Linux ABI）==========
const SYS_IOCTL: u64 = 29;
const SYS_READ: u64 = 63;
const SYS_WRITE: u64 = 64;
const SYS_WRITEV: u64 = 66;
const SYS_EXIT: u64 = 93;
const SYS_EXIT_GROUP: u64 = 94;
const SYS_SET_TID_ADDRESS: u64 = 96;
const SYS_SET_ROBUST_LIST: u64 = 99;
const SYS_CLOCK_GETTIME: u64 = 113;
const SYS_BRK: u64 = 214;
const SYS_MUNMAP: u64 = 215;
const SYS_MMAP: u64 = 222;
const SYS_MPROTECT: u64 = 226;
const SYS_RISCV_HWPROBE: u64 = 258;
const SYS_PRLIMIT64: u64 = 261;
const SYS_GETRANDOM: u64 = 278;
const SYS_RSEQ: u64 = 293;

// 错误码
const ENOSYS: u64 = (-38i64) as u64;  // 功能未实现

/// 系统调用名称（用于日志）
fn syscall_name(num: u64) -> &'static str {
    match num {
        SYS_IOCTL => "ioctl",
        SYS_READ => "read",
        SYS_WRITE => "write",
        SYS_WRITEV => "writev",
        SYS_EXIT => "exit",
        SYS_EXIT_GROUP => "exit_group",
        SYS_SET_TID_ADDRESS => "set_tid_address",
        SYS_SET_ROBUST_LIST => "set_robust_list",
        SYS_CLOCK_GETTIME => "clock_gettime",
        SYS_BRK => "brk",
        SYS_MUNMAP => "munmap",
        SYS_MMAP => "mmap",
        SYS_MPROTECT => "mprotect",
        SYS_RISCV_HWPROBE => "riscv_hwprobe",
        SYS_GETRANDOM => "getrandom",
        SYS_PRLIMIT64 => "prlimit64",
        SYS_RSEQ => "rseq",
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
) -> (u64, bool) {
    let (ret, stop) = match syscall_num {
        SYS_EXIT | SYS_EXIT_GROUP => {
            debug!("{}({}) -> exit", syscall_name(syscall_num), a0);
            return (a0, true);
        }
        SYS_WRITE => (sys_write(a0, a1, a2, mem), false),
        SYS_READ => (sys_read(a0, a1, a2, mem), false),
        SYS_BRK => {
            let ret = sys_brk(a0, mem);
            debug!("brk({:#x}) = {:#x}", a0, ret);
            (ret, false)
        }
        SYS_SET_TID_ADDRESS => {
            debug!("set_tid_address({:#x}) = 1", a0);
            (1, false)
        }
        SYS_IOCTL => {
            let ret = sys_ioctl(a0, a1, a2);
            debug!("ioctl({}, {:#x}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }
        SYS_WRITEV => (sys_writev(a0, a1, a2, mem), false),
        SYS_CLOCK_GETTIME => {
            let ret = sys_clock_gettime(a0, a1, mem);
            debug!("clock_gettime({}, {:#x}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_MMAP => {
            let ret = sys_mmap(a0, a1, a2, a3, a4, a5, mem);
            debug!(
                "mmap({:#x}, {}, prot={:#x}, flags={:#x}, fd={}, off={}) = {:#x}",
                a0, a1, a2, a3, a4 as i64, a5, ret
            );
            (ret, false)
        }
        SYS_MUNMAP => {
            let ret = sys_munmap(a0, a1, mem);
            debug!("munmap({:#x}, {}) = {}", a0, a1, ret as i64);
            (ret, false)
        }
        SYS_MPROTECT => {
            // mprotect: 忽略权限修改，直接返回成功
            debug!("mprotect({:#x}, {}, {:#x}) = 0 (ignored)", a0, a1, a2);
            (0, false)
        }
        SYS_SET_ROBUST_LIST => {
            // set_robust_list: 不支持，返回 -ENOSYS
            debug!("set_robust_list({:#x}, {}) = -ENOSYS", a0, a1);
            (ENOSYS, false)
        }
        SYS_RISCV_HWPROBE => {
            let ret = sys_riscv_hwprobe(a0, a1, a2, a3, a4, mem);
            debug!("riscv_hwprobe(...) = {}", ret as i64);
            (ret, false)
        }
        SYS_GETRANDOM => {
            let ret = sys_getrandom(a0, a1, a2, mem);
            debug!("getrandom({:#x}, {}, {:#x}) = {}", a0, a1, a2, ret as i64);
            (ret, false)
        }
        SYS_PRLIMIT64 => {
            let ret = sys_prlimit64(a0, a1, a2, a3, mem);
            debug!("prlimit64({}, {}, {:#x}, {:#x}) = {}", a0, a1, a2, a3, ret as i64);
            (ret, false)
        }
        SYS_RSEQ => {
            // rseq: 不支持，返回 -ENOSYS
            debug!("rseq(...) = -ENOSYS (not supported)");
            (ENOSYS, false)
        }
        _ => {
            warn!("未实现的系统调用: {} ({})", syscall_num, syscall_name(syscall_num));
            ((-1i64) as u64, false)
        }
    };
    (ret, stop)
}

// ========== 系统调用实现 ==========

/// write(fd, buf, count) - 写入文件描述符
fn sys_write(fd: u64, buf: u64, count: u64, mem: &Memory) -> u64 {
    let bytes = mem.read_bytes(buf, count as usize);
    let ret = match fd {
        1 => {
            let _ = stdout().write_all(&bytes);
            count
        }
        2 => {
            let _ = stderr().write_all(&bytes);
            count
        }
        _ => {
            let ret = unsafe {
                libc::write(fd as i32, bytes.as_ptr() as *const libc::c_void, bytes.len())
            };
            ret as u64
        }
    };
    debug!("write({}, {:#x}, {}) = {}", fd, buf, count, ret);
    ret
}

/// read(fd, buf, count) - 从文件描述符读取
fn sys_read(fd: u64, buf: u64, count: u64, mem: &mut Memory) -> u64 {
    let mut temp = vec![0u8; count as usize];
    let ret = unsafe {
        libc::read(fd as i32, temp.as_mut_ptr() as *mut libc::c_void, temp.len())
    };
    let ret = if ret < 0 {
        (-1i64) as u64
    } else {
        mem.write_bytes(buf, &temp[..ret as usize]);
        ret as u64
    };
    debug!("read({}, {:#x}, {}) = {}", fd, buf, count, ret as i64);
    ret
}

/// brk(addr) - 设置程序断点（堆顶）
fn sys_brk(addr: u64, mem: &mut Memory) -> u64 {
    mem.set_brk(addr)
}

/// ioctl(fd, request, arg) - 设备控制
fn sys_ioctl(fd: u64, request: u64, arg: u64) -> u64 {
    let ret = unsafe {
        libc::ioctl(fd as i32, request as libc::c_ulong, arg)
    };
    ret as u64
}

/// writev(fd, iov, iovcnt) - 写入多个缓冲区
fn sys_writev(fd: u64, iov: u64, iovcnt: u64, mem: &Memory) -> u64 {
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
        libc::write(fd as i32, total.as_ptr() as *const libc::c_void, total.len())
    };
    debug!("writev({}, {:#x}, {}) = {}", fd, iov, iovcnt, ret);
    ret as u64
}

/// clock_gettime(clk_id, tp) - 获取时钟时间
fn sys_clock_gettime(clk_id: u64, tp: u64, mem: &mut Memory) -> u64 {
    if tp == 0 {
        return (-1i64) as u64;
    }
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let ret = unsafe { libc::clock_gettime(clk_id as i32, &mut ts) };
    if ret == 0 {
        mem.write_64(tp, ts.tv_sec as u64);
        mem.write_64(tp + 8, ts.tv_nsec as u64);
    }
    ret as u64
}

/// mmap(addr, length, prot, flags, fd, offset) - 内存映射
const MAP_FIXED: u64 = 0x10;

fn sys_mmap(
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
fn sys_munmap(addr: u64, length: u64, mem: &mut Memory) -> u64 {
    mem.munmap(addr, length) as u64
}

/// riscv_hwprobe - RISC-V 硬件探测
/// 我们模拟的是 RV64GC，返回相应的能力标志
fn sys_riscv_hwprobe(
    pairs: u64,      // struct riscv_hwprobe *pairs
    pair_count: u64, // size_t pair_count
    _cpusetsize: u64,
    _cpus: u64,
    _flags: u64,
    mem: &mut Memory,
) -> u64 {
    // riscv_hwprobe 结构体: { i64 key; u64 value; }
    // 每个条目 16 字节

    // 支持的 key:
    // RISCV_HWPROBE_KEY_MVENDORID (0) - 厂商 ID
    // RISCV_HWPROBE_KEY_MARCHID (1) - 架构 ID
    // RISCV_HWPROBE_KEY_MIMPID (2) - 实现 ID
    // RISCV_HWPROBE_KEY_BASE_BEHAVIOR (3) - 基础行为
    // RISCV_HWPROBE_KEY_IMA_EXT_0 (4) - IMA 扩展

    const KEY_MVENDORID: i64 = 0;
    const KEY_MARCHID: i64 = 1;
    const KEY_MIMPID: i64 = 2;
    const KEY_BASE_BEHAVIOR: i64 = 3;
    const KEY_IMA_EXT_0: i64 = 4;

    // IMA_EXT_0 标志位 (我们支持的扩展)
    const IMA_FD: u64 = 1 << 0;   // F + D 扩展
    const IMA_C: u64 = 1 << 1;    // C 扩展

    // BASE_BEHAVIOR 标志位
    const BASE_BEHAVIOR_IMA: u64 = 1 << 0;  // I + M + A

    for i in 0..pair_count {
        let addr = pairs + i * 16;
        let key = mem.read_64(addr) as i64;

        let value = match key {
            KEY_MVENDORID => 0,  // 未知厂商
            KEY_MARCHID => 0,   // 未知架构
            KEY_MIMPID => 0,    // 未知实现
            KEY_BASE_BEHAVIOR => BASE_BEHAVIOR_IMA,
            KEY_IMA_EXT_0 => IMA_FD | IMA_C,  // 支持 F, D, C 扩展
            _ => {
                // 未知 key，设置为 -1 表示不支持
                mem.write_64(addr, (-1i64) as u64);
                mem.write_64(addr + 8, 0);
                continue;
            }
        };

        mem.write_64(addr + 8, value);
    }

    0  // 成功
}

/// getrandom - 获取随机数
fn sys_getrandom(buf: u64, buflen: u64, _flags: u64, mem: &mut Memory) -> u64 {
    // 简单实现：用宿主机的随机数
    let mut data = vec![0u8; buflen as usize];
    unsafe {
        libc::getrandom(data.as_mut_ptr() as *mut libc::c_void, data.len(), 0);
    }
    mem.write_bytes(buf, &data);
    buflen
}

/// prlimit64 - 获取/设置资源限制
fn sys_prlimit64(
    _pid: u64,
    resource: u64,
    _new_limit: u64,
    old_limit: u64,
    mem: &mut Memory,
) -> u64 {
    // 只支持获取 RLIMIT_STACK (3)
    if old_limit != 0 {
        // struct rlimit { rlim_cur, rlim_max }
        let (cur, max) = match resource {
            3 => (8 * 1024 * 1024, u64::MAX),  // RLIMIT_STACK: 8MB
            _ => (u64::MAX, u64::MAX),          // 其他资源返回无限制
        };
        mem.write_64(old_limit, cur);
        mem.write_64(old_limit + 8, max);
    }
    0
}
