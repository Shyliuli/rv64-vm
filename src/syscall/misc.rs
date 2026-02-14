/// 杂项系统调用
/// clock_gettime, getrandom, prlimit64, riscv_hwprobe
use crate::memory::Memory;

/// clock_gettime(clk_id, tp) - 获取时钟时间
pub fn sys_clock_gettime(clk_id: u64, tp: u64, mem: &mut Memory) -> u64 {
    if tp == 0 {
        return (-1i64) as u64;
    }
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let ret = unsafe { libc::clock_gettime(clk_id as i32, &mut ts) };
    if ret == 0 {
        mem.write_64(tp, ts.tv_sec as u64);
        mem.write_64(tp + 8, ts.tv_nsec as u64);
    }
    ret as u64
}

/// getrandom - 获取随机数
pub fn sys_getrandom(buf: u64, buflen: u64, _flags: u64, mem: &mut Memory) -> u64 {
    let mut data = vec![0u8; buflen as usize];
    unsafe {
        libc::getrandom(data.as_mut_ptr() as *mut libc::c_void, data.len(), 0);
    }
    mem.write_bytes(buf, &data);
    buflen
}

/// prlimit64 - 获取/设置资源限制
pub fn sys_prlimit64(
    _pid: u64,
    resource: u64,
    _new_limit: u64,
    old_limit: u64,
    mem: &mut Memory,
) -> u64 {
    if old_limit != 0 {
        let (cur, max) = match resource {
            3 => (8 * 1024 * 1024, u64::MAX), // RLIMIT_STACK: 8MB
            _ => (u64::MAX, u64::MAX),
        };
        mem.write_64(old_limit, cur);
        mem.write_64(old_limit + 8, max);
    }
    0
}

/// riscv_hwprobe - RISC-V 硬件探测
pub fn sys_riscv_hwprobe(
    pairs: u64,
    pair_count: u64,
    _cpusetsize: u64,
    _cpus: u64,
    _flags: u64,
    mem: &mut Memory,
) -> u64 {
    const KEY_MVENDORID: i64 = 0;
    const KEY_MARCHID: i64 = 1;
    const KEY_MIMPID: i64 = 2;
    const KEY_BASE_BEHAVIOR: i64 = 3;
    const KEY_IMA_EXT_0: i64 = 4;

    const IMA_FD: u64 = 1 << 0;
    const IMA_C: u64 = 1 << 1;
    const BASE_BEHAVIOR_IMA: u64 = 1 << 0;

    for i in 0..pair_count {
        let addr = pairs + i * 16;
        let key = mem.read_64(addr) as i64;

        let value = match key {
            KEY_MVENDORID => 0,
            KEY_MARCHID => 0,
            KEY_MIMPID => 0,
            KEY_BASE_BEHAVIOR => BASE_BEHAVIOR_IMA,
            KEY_IMA_EXT_0 => IMA_FD | IMA_C,
            _ => {
                mem.write_64(addr, (-1i64) as u64);
                mem.write_64(addr + 8, 0);
                continue;
            }
        };

        mem.write_64(addr + 8, value);
    }

    0
}

pub fn sys_uname(buf: u64, mem: &mut Memory) -> u64 {
    let mut uts: libc::utsname = unsafe { std::mem::zeroed() };
    let ret = unsafe { libc::uname(&mut uts) };
    if ret < 0 {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(1);
        return (-(errno as i64)) as u64;
    }

    let raw = unsafe {
        std::slice::from_raw_parts(
            (&uts as *const libc::utsname).cast::<u8>(),
            std::mem::size_of::<libc::utsname>(),
        )
    };
    mem.write_bytes(buf, raw);
    0
}
