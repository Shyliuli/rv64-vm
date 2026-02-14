/// 内存模块
/// 分段内存模型：
/// - main: ELF 代码/数据（低地址）
/// - brk: 堆，向上增长（紧接 main）
/// - mmap: 独立区域，高地址
/// - stack: 栈（最高地址）

/// 栈的虚拟基地址（高地址区域）
pub const STACK_BASE: u64 = 0x7FFF_FFF0_0000;
/// 默认栈大小：8MB
pub const STACK_SIZE: usize = 0x80_0000;
/// 页大小：4KB
pub const PAGE_SIZE: usize = 0x1000;
/// mmap 区域基地址（高地址，栈下方）
pub const MMAP_BASE: u64 = 0x7FF0_0000_0000;

pub struct Memory {
    // ========== main 区域 ==========
    // ELF 加载的代码/数据，固定大小
    main_base: u64,
    main: Vec<u8>,

    // ========== brk 区域 ==========
    // 堆，从 brk_base 向上增长
    // brk_base = main_base + main.len()（页对齐）
    brk_base: u64,
    brk_data: Vec<u8>,
    brk_top: u64, // 当前 brk 指针

    // ========== mmap 区域 ==========
    // 独立的高地址区域，用于 mmap(NULL, ...) 分配
    // mmap_data[0] 对应 MMAP_BASE
    // mmap_pages[i] = true 表示第 i 页已被使用
    mmap_data: Vec<u8>,
    mmap_pages: Vec<bool>,

    // ========== stack 区域 ==========
    stack: Vec<u8>,
}

impl Memory {
    /// 创建内存
    /// main_base: ELF 加载的基地址
    /// main_size: ELF 需要的内存大小
    pub fn new(main_base: u64, main_size: usize) -> Self {
        // brk_base 是 main 结束后的页对齐地址
        let brk_base =
            ((main_base + main_size as u64) + PAGE_SIZE as u64 - 1) & !(PAGE_SIZE as u64 - 1);
        Self {
            main_base,
            main: vec![0; main_size],
            brk_base,
            brk_data: Vec::new(),
            brk_top: brk_base,
            mmap_data: Vec::new(),
            mmap_pages: Vec::new(),
            stack: vec![0; STACK_SIZE],
        }
    }

    /// 获取栈顶地址（SP 初始值）
    pub fn stack_top(&self) -> u64 {
        (STACK_BASE + STACK_SIZE as u64 - 16) & !0xF
    }

    /// 获取当前 brk
    pub fn get_brk(&self) -> u64 {
        self.brk_top
    }

    /// 获取 brk_base（用于调试）
    #[allow(dead_code)]
    pub fn get_heap_base(&self) -> u64 {
        self.brk_base
    }

    /// 判断地址属于哪个区域
    fn region(&self, addr: u64) -> Region {
        if addr >= STACK_BASE && addr < STACK_BASE + STACK_SIZE as u64 {
            Region::Stack
        } else if addr >= MMAP_BASE && addr < MMAP_BASE + self.mmap_data.len() as u64 {
            Region::Mmap
        } else if addr >= self.brk_base && addr < self.brk_top {
            Region::Brk
        } else if addr >= self.main_base && addr < self.main_base + self.main.len() as u64 {
            Region::Main
        } else {
            Region::Invalid
        }
    }

    /// 地址转换：返回 (切片引用, 偏移量)
    fn translate(&self, addr: u64) -> (&[u8], usize) {
        match self.region(addr) {
            Region::Stack => {
                let offset = (addr - STACK_BASE) as usize;
                (&self.stack, offset)
            }
            Region::Mmap => {
                let offset = (addr - MMAP_BASE) as usize;
                (&self.mmap_data, offset)
            }
            Region::Brk => {
                let offset = (addr - self.brk_base) as usize;
                (&self.brk_data, offset)
            }
            Region::Main => {
                let offset = (addr - self.main_base) as usize;
                (&self.main, offset)
            }
            Region::Invalid => {
                log::error!("无效内存访问: addr=0x{:x}, main=[{:#x}, {:#x}), brk=[{:#x}, {:#x}), stack=[{:#x}, {:#x})",
                    addr,
                    self.main_base, self.main_base + self.main.len() as u64,
                    self.brk_base, self.brk_top,
                    STACK_BASE, STACK_BASE + STACK_SIZE as u64);
                panic!("无效内存访问: addr=0x{:x}", addr);
            }
        }
    }

    /// 地址转换（可变版本）
    fn translate_mut(&mut self, addr: u64) -> (&mut [u8], usize) {
        match self.region(addr) {
            Region::Stack => {
                let offset = (addr - STACK_BASE) as usize;
                (&mut self.stack, offset)
            }
            Region::Mmap => {
                let offset = (addr - MMAP_BASE) as usize;
                (&mut self.mmap_data, offset)
            }
            Region::Brk => {
                let offset = (addr - self.brk_base) as usize;
                (&mut self.brk_data, offset)
            }
            Region::Main => {
                let offset = (addr - self.main_base) as usize;
                (&mut self.main, offset)
            }
            Region::Invalid => {
                panic!("无效内存访问: addr=0x{:x}", addr);
            }
        }
    }

    // ========== 读取操作 ==========

    pub fn read_8(&self, addr: u64) -> u8 {
        let (mem, offset) = self.translate(addr);
        mem[offset]
    }

    pub fn read_16(&self, addr: u64) -> u16 {
        let (mem, offset) = self.translate(addr);
        u16::from_le_bytes([mem[offset], mem[offset + 1]])
    }

    pub fn read_32(&self, addr: u64) -> u32 {
        let (mem, offset) = self.translate(addr);
        u32::from_le_bytes([
            mem[offset],
            mem[offset + 1],
            mem[offset + 2],
            mem[offset + 3],
        ])
    }

    pub fn read_64(&self, addr: u64) -> u64 {
        let (mem, offset) = self.translate(addr);
        u64::from_le_bytes([
            mem[offset],
            mem[offset + 1],
            mem[offset + 2],
            mem[offset + 3],
            mem[offset + 4],
            mem[offset + 5],
            mem[offset + 6],
            mem[offset + 7],
        ])
    }

    pub fn read_bytes(&self, addr: u64, len: usize) -> Vec<u8> {
        let (mem, offset) = self.translate(addr);
        mem[offset..offset + len].to_vec()
    }

    /// 读取以 null 结尾的 C 字符串
    pub fn read_cstring(&self, addr: u64) -> String {
        let ptr = self.ptr(addr) as *const i8;
        let cstr = unsafe { std::ffi::CStr::from_ptr(ptr) };
        cstr.to_string_lossy().into_owned()
    }

    /// 获取指向 guest 内存的只读指针
    pub fn ptr(&self, addr: u64) -> *const u8 {
        let (mem, offset) = self.translate(addr);
        mem[offset..].as_ptr()
    }

    /// 获取指向 guest 内存的可写指针
    pub fn ptr_mut(&mut self, addr: u64) -> *mut u8 {
        let (mem, offset) = self.translate_mut(addr);
        mem[offset..].as_mut_ptr()
    }

    // ========== 写入操作 ==========

    pub fn write_8(&mut self, addr: u64, value: u8) {
        let (mem, offset) = self.translate_mut(addr);
        mem[offset] = value;
    }

    pub fn write_16(&mut self, addr: u64, value: u16) {
        let (mem, offset) = self.translate_mut(addr);
        let bytes = value.to_le_bytes();
        mem[offset] = bytes[0];
        mem[offset + 1] = bytes[1];
    }

    pub fn write_32(&mut self, addr: u64, value: u32) {
        let (mem, offset) = self.translate_mut(addr);
        let bytes = value.to_le_bytes();
        mem[offset] = bytes[0];
        mem[offset + 1] = bytes[1];
        mem[offset + 2] = bytes[2];
        mem[offset + 3] = bytes[3];
    }

    pub fn write_64(&mut self, addr: u64, value: u64) {
        let (mem, offset) = self.translate_mut(addr);
        let bytes = value.to_le_bytes();
        mem[offset] = bytes[0];
        mem[offset + 1] = bytes[1];
        mem[offset + 2] = bytes[2];
        mem[offset + 3] = bytes[3];
        mem[offset + 4] = bytes[4];
        mem[offset + 5] = bytes[5];
        mem[offset + 6] = bytes[6];
        mem[offset + 7] = bytes[7];
    }

    pub fn write_bytes(&mut self, addr: u64, data: &[u8]) {
        let (mem, offset) = self.translate_mut(addr);
        mem[offset..offset + data.len()].copy_from_slice(data);
    }

    /// 加载二进制数据到指定地址（仅 main 区域）
    pub fn load(&mut self, addr: u64, data: &[u8]) {
        let offset = (addr - self.main_base) as usize;
        self.main[offset..offset + data.len()].copy_from_slice(data);
    }

    // ========== brk 操作 ==========

    /// 设置 brk（堆顶）
    /// addr=0 时返回当前 brk
    pub fn set_brk(&mut self, addr: u64) -> u64 {
        if addr == 0 {
            return self.brk_top;
        }
        if addr > self.brk_top && addr >= self.brk_base {
            // 扩展堆
            let new_size = (addr - self.brk_base) as usize;
            // 页对齐
            let aligned_size = (new_size + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            if aligned_size > self.brk_data.len() {
                self.brk_data.resize(aligned_size, 0);
            }
            self.brk_top = addr;
        }
        self.brk_top
    }

    // ========== mmap 操作 ==========

    /// 确保 mmap 区域有足够容量
    fn ensure_mmap_capacity(&mut self, pages_needed: usize) {
        if pages_needed > self.mmap_pages.len() {
            self.mmap_pages.resize(pages_needed, false);
            self.mmap_data.resize(pages_needed * PAGE_SIZE, 0);
        }
    }

    /// 从末尾向前查找连续的空闲页
    fn find_free_pages_from_end(&self, pages_needed: usize) -> Option<usize> {
        if self.mmap_pages.is_empty() || pages_needed == 0 {
            return None;
        }

        let mut consecutive = 0;
        // 从末尾向前找
        for i in (0..self.mmap_pages.len()).rev() {
            if !self.mmap_pages[i] {
                consecutive += 1;
                if consecutive >= pages_needed {
                    return Some(i);
                }
            } else {
                consecutive = 0;
            }
        }
        None
    }

    /// mmap: 分配内存
    /// addr: 建议地址（MAP_FIXED 时为强制地址）
    /// size: 分配大小
    /// fixed: 是否为 MAP_FIXED
    /// 返回分配的虚拟地址，失败返回 -1
    pub fn mmap(&mut self, addr: u64, size: u64, fixed: bool) -> u64 {
        if size == 0 {
            return (-1i64) as u64;
        }

        let pages_needed = (size as usize + PAGE_SIZE - 1) / PAGE_SIZE;

        if fixed {
            // MAP_FIXED: 必须在指定地址分配

            // 检查是否在 brk 区域内
            if addr >= self.brk_base && addr < self.brk_top {
                // 在 brk 区域内，内存已存在，直接返回成功
                return addr;
            }

            // 检查是否在 mmap 区域
            if addr >= MMAP_BASE {
                let start_page = ((addr - MMAP_BASE) as usize) / PAGE_SIZE;
                let end_page = start_page + pages_needed;
                self.ensure_mmap_capacity(end_page);

                // 标记页为已使用
                for i in start_page..end_page {
                    self.mmap_pages[i] = true;
                }
                return addr;
            }

            // 其他地址（如 main 区域），直接返回成功（忽略权限）
            return addr;
        }

        // 非 MAP_FIXED：从 mmap 区域分配

        // 先尝试从已有空间找空闲页（从末尾向前）
        if let Some(start) = self.find_free_pages_from_end(pages_needed) {
            for i in start..start + pages_needed {
                self.mmap_pages[i] = true;
            }
            return MMAP_BASE + (start * PAGE_SIZE) as u64;
        }

        // 没找到，在末尾扩展
        let start = self.mmap_pages.len();
        self.mmap_pages.resize(start + pages_needed, true);
        self.mmap_data.resize((start + pages_needed) * PAGE_SIZE, 0);

        MMAP_BASE + (start * PAGE_SIZE) as u64
    }

    /// munmap: 释放内存
    pub fn munmap(&mut self, addr: u64, size: u64) -> i64 {
        // 只处理 mmap 区域的释放
        if addr < MMAP_BASE {
            // brk 区域或其他区域，忽略
            return 0;
        }

        let start_page = ((addr - MMAP_BASE) as usize) / PAGE_SIZE;
        let pages = (size as usize + PAGE_SIZE - 1) / PAGE_SIZE;

        if start_page + pages > self.mmap_pages.len() {
            return -1;
        }

        for i in start_page..start_page + pages {
            self.mmap_pages[i] = false;
        }

        0
    }
}

/// 内存区域类型
#[derive(Debug, Clone, Copy, PartialEq)]
enum Region {
    Main,  // ELF 代码/数据
    Brk,   // 堆
    Mmap,  // mmap 区域
    Stack, // 栈
    Invalid,
}
