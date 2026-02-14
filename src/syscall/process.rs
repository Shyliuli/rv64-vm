/// 进程相关系统调用
/// futex, set_tid_address, set_robust_list, rseq
use crate::memory::Memory;
// 错误码
const ENOSYS: u64 = -38i64 as u64;
const EAGAIN: u64 = -11i64 as u64;

/// futex(uaddr, futex_op, val, timeout, uaddr2, val3) - 线程同步
pub fn sys_futex(
    uaddr: u64,
    futex_op: u64,
    val: u64,
    _timeout: u64,
    _uaddr2: u64,
    _val3: u64,
    mem: &mut Memory,
) -> u64 {
    // 对于单线程模拟器，简化实现：
    // - FUTEX_WAIT: 检查 *uaddr == val，相等则返回 0op
    // - FUTEX_WAKE: 直接返回 0

    if futex_op == libc::FUTEX_WAIT as u64 {
        if mem.read_32(uaddr) as u64 == val {
            return 0;
        }
        return EAGAIN;
    }
    0
}

/// set_tid_address - 设置 TID 地址
pub fn sys_set_tid_address(_tidptr: u64) -> u64 {
    1 // 返回固定的 TID
}

/// set_robust_list - 设置 robust futex 列表
pub fn sys_set_robust_list() -> u64 {
    ENOSYS // 不支持
}

/// rseq - 可重启序列
pub fn sys_rseq() -> u64 {
    ENOSYS // 不支持
}

/// gettid - 获取线程 ID
pub fn sys_gettid() -> u64 {
    1 // 单线程模拟器，固定返回 1
}

/// prctl(option, arg2, arg3, arg4, arg5) - 进程控制
pub fn sys_prctl(option: u64, _arg2: u64, _arg3: u64, _arg4: u64, _arg5: u64) -> u64 {
    match option {
        15 => 0, // PR_SET_NAME - 设置线程名，忽略
        _ => 0,  // 其他操作也返回成功
    }
}

/// getpid - 获取进程 ID
pub fn sys_getpid() -> u64 {
    1
}

/// getppid - 获取父进程 ID
pub fn sys_getppid() -> u64 {
    1
}

/// getuid - 获取用户 ID
pub fn sys_getuid() -> u64 {
    unsafe { libc::getuid() as u64 }
}

/// getgid - 获取组 ID
pub fn sys_getgid() -> u64 {
    unsafe { libc::getgid() as u64 }
}

/// geteuid - 获取有效用户 ID
pub fn sys_geteuid() -> u64 {
    unsafe { libc::geteuid() as u64 }
}

/// getegid - 获取有效组 ID
pub fn sys_getegid() -> u64 {
    unsafe { libc::getegid() as u64 }
}
