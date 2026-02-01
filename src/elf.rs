/// ELF 加载器模块
/// 解析和加载 RV64 ELF 可执行文件

use crate::memory::Memory;

// ==================== 常量定义 ====================

const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
const ELFCLASS64: u8 = 2;      // 64 位
const ELFDATA2LSB: u8 = 1;     // 小端
const ET_EXEC: u16 = 2;        // 可执行文件
const EM_RISCV: u16 = 0xF3;    // RISC-V 架构
const PT_LOAD: u32 = 1;        // 可加载段

// ==================== 数据结构 ====================

/// Program Header - 描述一个段如何加载到内存
#[derive(Debug, Clone)]
pub struct ProgramHeader {
    pub segment_type: u32,
    pub file_offset: u64,
    pub virtual_addr: u64,
    pub file_size: u64,
    pub memory_size: u64,
}

/// ELF 文件解析器
/// 在构造时完成所有解析工作，之后通过 getter 获取信息
#[derive(Debug)]
pub struct ElfFile {
    data: Vec<u8>,                    // 原始文件数据
    entry: u64,                       // 入口点地址
    base_addr: u64,                   // 最低加载地址
    end_addr: u64,                    // 最高加载地址
    loadable_segments: Vec<ProgramHeader>,  // 所有 PT_LOAD 段
    phnum: u16,                       // Program Header 总数
}

impl ElfFile {
    /// 解析 ELF 文件
    /// 在构造时完成所有解析，包括验证、提取 header、扫描所有段
    pub fn new(data: Vec<u8>) -> Result<Self, &'static str> {
        // 1. 验证 ELF 头
        if data.len() < 64 {
            return Err("文件太小，不是有效的 ELF");
        }
        if data[0..4] != ELF_MAGIC {
            return Err("不是 ELF 文件");
        }
        if data[4] != ELFCLASS64 {
            return Err("不是 64 位 ELF");
        }
        if data[5] != ELFDATA2LSB {
            return Err("不是小端 ELF");
        }

        let file_type = u16::from_le_bytes(data[16..18].try_into().unwrap());
        if file_type != ET_EXEC {
            return Err("不是可执行文件");
        }

        let machine = u16::from_le_bytes(data[18..20].try_into().unwrap());
        if machine != EM_RISCV {
            return Err("不是 RISC-V 架构");
        }

        // 2. 提取关键字段
        let entry = u64::from_le_bytes(data[24..32].try_into().unwrap());
        let program_header_offset = u64::from_le_bytes(data[32..40].try_into().unwrap()) as usize;
        let program_header_count = u16::from_le_bytes(data[56..58].try_into().unwrap()) as usize;

        // 3. 解析所有 Program Header，筛选出 PT_LOAD 段
        let mut loadable_segments = Vec::new();
        let mut lowest_addr = u64::MAX;
        let mut highest_addr = 0u64;

        for i in 0..program_header_count {
            let offset = program_header_offset + i * 56;
            if data.len() < offset + 56 {
                return Err("Program Header 超出文件范围");
            }

            let segment_type = u32::from_le_bytes(data[offset..offset+4].try_into().unwrap());
            if segment_type != PT_LOAD {
                continue;
            }

            let segment = ProgramHeader {
                segment_type,
                file_offset: u64::from_le_bytes(data[offset+8..offset+16].try_into().unwrap()),
                virtual_addr: u64::from_le_bytes(data[offset+16..offset+24].try_into().unwrap()),
                file_size: u64::from_le_bytes(data[offset+32..offset+40].try_into().unwrap()),
                memory_size: u64::from_le_bytes(data[offset+40..offset+48].try_into().unwrap()),
            };

            // 更新地址范围
            lowest_addr = lowest_addr.min(segment.virtual_addr);
            highest_addr = highest_addr.max(segment.virtual_addr + segment.memory_size);

            loadable_segments.push(segment);
        }

        if loadable_segments.is_empty() {
            return Err("没有找到可加载的段");
        }

        Ok(Self {
            data,
            entry,
            base_addr: lowest_addr,
            end_addr: highest_addr,
            loadable_segments,
            phnum: program_header_count as u16,
        })
    }

    // ==================== Getters ====================

    /// 获取入口点地址
    pub fn entry(&self) -> u64 {
        self.entry
    }

    /// 获取最低加载地址
    pub fn base_addr(&self) -> u64 {
        self.base_addr
    }

    /// 获取最高加载地址
    pub fn end_addr(&self) -> u64 {
        self.end_addr
    }

    /// 获取需要的内存大小
    pub fn memory_size(&self) -> usize {
        (self.end_addr - self.base_addr) as usize
    }

    /// 获取所有可加载段
    pub fn segments(&self) -> &[ProgramHeader] {
        &self.loadable_segments
    }

    /// 获取 Program Header 总数（用于 auxv）
    pub fn phnum(&self) -> u16 {
        self.phnum
    }

    // ==================== 加载操作 ====================

    /// 将所有 PT_LOAD 段加载到内存
    pub fn load_to_memory(&self, mem: &mut Memory) -> Result<(), &'static str> {
        for segment in &self.loadable_segments {
            let file_start = segment.file_offset as usize;
            let file_end = file_start + segment.file_size as usize;

            if file_end > self.data.len() {
                return Err("段数据超出文件范围");
            }

            mem.load(segment.virtual_addr, &self.data[file_start..file_end]);
            // memory_size > file_size 的部分是 BSS，Memory 初始化时已经是 0
        }
        Ok(())
    }
}
