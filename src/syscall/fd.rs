use std::cmp::Reverse;
/// 文件描述符管理模块
/// 维护 guest_fd -> host_fd 的映射关系
use std::collections::{BinaryHeap, HashMap};

/// 文件描述符表
pub struct FdTable {
    /// guest_fd -> host_fd 映射
    map: HashMap<u64, u64>,
    /// 空闲 fd 最小堆（用 Reverse 实现最小堆）
    free_fds: BinaryHeap<Reverse<u64>>,
}

// 保护标准 fd 的偏移量（避免超出进程 fd 限制）
const STDIO_FD_BASE: i32 = 100;

impl FdTable {
    pub fn new() -> Self {
        // 把 host 的 0/1/2 复制到高位 fd，保护模拟器的 stdin/stdout/stderr
        unsafe {
            let r0 = libc::dup2(0, STDIO_FD_BASE);
            let r1 = libc::dup2(1, STDIO_FD_BASE + 1);
            let r2 = libc::dup2(2, STDIO_FD_BASE + 2);
            if r0 < 0 || r1 < 0 || r2 < 0 {
                panic!(
                    "dup2 stdio failed: r0={} r1={} r2={}, STDIO_FD_BASE={}",
                    r0, r1, r2, STDIO_FD_BASE
                );
            }
        }

        let mut map = HashMap::new();
        map.insert(0, STDIO_FD_BASE as u64);
        map.insert(1, (STDIO_FD_BASE + 1) as u64);
        map.insert(2, (STDIO_FD_BASE + 2) as u64);

        let free_fds = (3..100).map(Reverse).collect();
        Self { map, free_fds }
    }

    /// 获取 host_fd
    pub fn get(&self, guest_fd: u64) -> Option<u64> {
        self.map.get(&guest_fd).copied()
    }

    /// 分配新的 guest_fd，映射到 host_fd
    pub fn insert(&mut self, host_fd: u64) -> u64 {
        match self.free_fds.pop() {
            Some(Reverse(free_fd)) => {
                self.map.insert(free_fd, host_fd);
                free_fd
            }
            None => {
                let new_fd = self.map.len() as u64;
                self.map.insert(new_fd, host_fd);
                new_fd
            }
        }
    }

    /// 关闭 guest_fd
    pub fn close(&mut self, guest_fd: u64) -> Option<u64> {
        if let Some(host_fd) = self.map.remove(&guest_fd) {
            self.free_fds.push(Reverse(guest_fd));
            Some(host_fd)
        } else {
            None
        }
    }

    /// dup2(old_fd, new_fd) - 复制文件描述符到指定位置
    pub fn dup2(&mut self, old_guest_fd: u64, new_guest_fd: u64) -> Result<u64, ()> {
        if old_guest_fd == new_guest_fd {
            if self.map.contains_key(&old_guest_fd) {
                return Ok(new_guest_fd);
            } else {
                return Err(());
            }
        }

        let old_host_fd = self.map.get(&old_guest_fd).copied().ok_or(())?;
        let new_host_fd = unsafe { libc::dup(old_host_fd as i32) };
        if new_host_fd < 0 {
            return Err(());
        }

        if let Some(existing_host_fd) = self.map.remove(&new_guest_fd) {
            unsafe { libc::close(existing_host_fd as i32) };
        }

        self.map.insert(new_guest_fd, new_host_fd as u64);
        Ok(new_guest_fd)
    }

    /// dup(old_fd) - 复制文件描述符到最小可用位置
    pub fn dup(&mut self, old_guest_fd: u64) -> Result<u64, ()> {
        let old_host_fd = self.map.get(&old_guest_fd).copied().ok_or(())?;
        let new_host_fd = unsafe { libc::dup(old_host_fd as i32) };
        if new_host_fd < 0 {
            return Err(());
        }
        let new_guest_fd = self.insert(new_host_fd as u64);
        Ok(new_guest_fd)
    }
}
