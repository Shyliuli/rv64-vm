/// 内存模块
/// 支持 8/16/32/64 位读写，按访问宽度检查对齐

pub struct Memory {
    mem: Vec<u8>,
}

impl Memory {
    pub fn new(size: usize) -> Self {
        Self {
            mem: vec![0; size],
        }
    }

    pub fn size(&self) -> usize {
        self.mem.len()
    }

    /// 读取 8 位（1 字节），无对齐要求
    pub fn read_8(&self, addr: usize) -> u8 {
        if addr >= self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        self.mem[addr]
    }

    /// 写入 8 位（1 字节），无对齐要求
    pub fn write_8(&mut self, addr: usize, value: u8) {
        if addr >= self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        self.mem[addr] = value;
    }

    /// 读取 16 位（2 字节），要求 2 字节对齐
    pub fn read_16(&self, addr: usize) -> u16 {
        if addr + 2 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 2 != 0 {
            panic!("Unaligned address: {:#x} for 16-bit access", addr);
        }
        u16::from_le_bytes([self.mem[addr], self.mem[addr + 1]])
    }

    /// 写入 16 位（2 字节），要求 2 字节对齐
    pub fn write_16(&mut self, addr: usize, value: u16) {
        if addr + 2 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 2 != 0 {
            panic!("Unaligned address: {:#x} for 16-bit access", addr);
        }
        let bytes = value.to_le_bytes();
        self.mem[addr] = bytes[0];
        self.mem[addr + 1] = bytes[1];
    }

    /// 读取 32 位（4 字节），要求 4 字节对齐
    pub fn read_32(&self, addr: usize) -> u32 {
        if addr + 4 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 4 != 0 {
            panic!("Unaligned address: {:#x} for 32-bit access", addr);
        }
        u32::from_le_bytes([
            self.mem[addr],
            self.mem[addr + 1],
            self.mem[addr + 2],
            self.mem[addr + 3],
        ])
    }

    /// 写入 32 位（4 字节），要求 4 字节对齐
    pub fn write_32(&mut self, addr: usize, value: u32) {
        if addr + 4 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 4 != 0 {
            panic!("Unaligned address: {:#x} for 32-bit access", addr);
        }
        let bytes = value.to_le_bytes();
        for i in 0..4 {
            self.mem[addr + i] = bytes[i];
        }
    }

    /// 读取 64 位（8 字节），要求 8 字节对齐
    pub fn read_64(&self, addr: usize) -> u64 {
        if addr + 8 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 8 != 0 {
            panic!("Unaligned address: {:#x} for 64-bit access", addr);
        }
        u64::from_le_bytes([
            self.mem[addr],
            self.mem[addr + 1],
            self.mem[addr + 2],
            self.mem[addr + 3],
            self.mem[addr + 4],
            self.mem[addr + 5],
            self.mem[addr + 6],
            self.mem[addr + 7],
        ])
    }

    /// 写入 64 位（8 字节），要求 8 字节对齐
    pub fn write_64(&mut self, addr: usize, value: u64) {
        if addr + 8 > self.size() {
            panic!("Out of bound: addr={:#x}, size={:#x}", addr, self.size());
        }
        if addr % 8 != 0 {
            panic!("Unaligned address: {:#x} for 64-bit access", addr);
        }
        let bytes = value.to_le_bytes();
        for i in 0..8 {
            self.mem[addr + i] = bytes[i];
        }
    }

    /// 加载二进制数据到指定地址
    pub fn load(&mut self, addr: usize, data: &[u8]) {
        if addr + data.len() > self.size() {
            panic!("Out of bound when loading data");
        }
        self.mem[addr..addr + data.len()].copy_from_slice(data);
    }
}
