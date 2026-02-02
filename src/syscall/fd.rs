/// 文件描述符管理模块
/// 维护 guest_fd -> host_fd 的映射关系

use std::collections::{HashMap, BinaryHeap};
use std::cmp::Reverse;

/// 文件描述符表
pub struct FdTable {
    /// guest_fd -> host_fd 映射
    map: HashMap<u64, u64>,
    /// 空闲 fd 最小堆（用 Reverse 实现最小堆）
    free_fds: BinaryHeap<Reverse<u64>>,
}

// 保护标准 fd 的偏移量
const STDIO_FD_BASE: i32 = 0x1000;

impl FdTable {
    pub fn new() -> Self {
        // 把 host 的 0/1/2 复制到高位 fd，保护模拟器的 stdin/stdout/stderr
        unsafe {
            libc::dup2(0, STDIO_FD_BASE);
            libc::dup2(1, STDIO_FD_BASE + 1);
            libc::dup2(2, STDIO_FD_BASE + 2);
        }

        let mut map = HashMap::new();
        // guest 0/1/2 映射到 host 0x1000/0x1001/0x1002
        map.insert(0, STDIO_FD_BASE as u64);
        map.insert(1, (STDIO_FD_BASE + 1) as u64);
        map.insert(2, (STDIO_FD_BASE + 2) as u64);

        let free_fds = (3..1024).map(Reverse).collect();
        Self { map, free_fds }
    }      
    /// 获取 host_fd
    pub fn get(&self, guest_fd: u64) -> Option<u64> {
        match self.map.get(&guest_fd){
            Some(host_fd) => Some(*host_fd),
            None => None,
        }
    }

    /// 分配新的 guest_fd，映射到 host_fd
    pub fn insert(&mut self, host_fd: u64) -> u64 {
        match self.free_fds.pop() {
            Some(Reverse(free_fd)) => {
                self.map.insert(free_fd, host_fd);
                free_fd
            }
            None => {
                // 创建新的文件描述符
                let new_fd = self.map.len() as u64;
                self.map.insert(new_fd, host_fd);
                new_fd
            }
        }
    }

    /// 关闭 guest_fd
    /// 返回对应的 host_fd（如果存在且需要真正关闭）
    /// 注意：保护 stdin/stdout/stderr (0/1/2)
    pub fn close(&mut self, guest_fd: u64) -> Option<u64> {
        if let Some(host_fd) = self.map.remove(&guest_fd) {
            self.free_fds.push(Reverse(guest_fd));
            Some(host_fd)
        }
        else {
            None
        }

    }

    /// dup2(old_fd, new_fd) - 复制文件描述符到指定位置
    pub fn dup2(&mut self, old_guest_fd: u64, new_guest_fd: u64) -> Result<u64, ()> {
        // 特殊情况：old == new
        if old_guest_fd == new_guest_fd {
            if self.map.contains_key(&old_guest_fd) {
                return Ok(new_guest_fd);
            } else {
                return Err(());
            }
        }

        // 1. 获取 old_guest_fd 对应的 host_fd
        let old_host_fd = self.map.get(&old_guest_fd).copied().ok_or(())?;

        // 2. 在 host 层面 dup
        let new_host_fd = unsafe { libc::dup(old_host_fd as i32) };
        if new_host_fd < 0 {
            return Err(());
        }

        // 3. 如果 new_guest_fd 已存在，关闭它的 host_fd
        if let Some(existing_host_fd) = self.map.remove(&new_guest_fd) {
            unsafe { libc::close(existing_host_fd as i32) };
            // 不把 new_guest_fd 放回 free_fds，因为马上要用
        }

        // 4. 建立新映射
        self.map.insert(new_guest_fd, new_host_fd as u64);

        Ok(new_guest_fd)
    }

    /// dup(old_fd) - 复制文件描述符到最小可用位置
    pub fn dup(&mut self, old_guest_fd: u64) -> Result<u64, ()> {
        // 1. 获取 old_guest_fd 对应的 host_fd
        let old_host_fd = self.map.get(&old_guest_fd).copied().ok_or(())?;

        // 2. 在 host 层面 dup
        let new_host_fd = unsafe { libc::dup(old_host_fd as i32) };
        if new_host_fd < 0 {
            return Err(());
        }

        // 3. 分配新的 guest_fd
        let new_guest_fd = self.insert(new_host_fd as u64);

        Ok(new_guest_fd)
    }
}
