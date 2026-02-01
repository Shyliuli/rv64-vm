/// VM 模块
/// 组合 CPU 和 Memory

use crate::cpu::Cpu;
use crate::memory::Memory;

pub struct Vm {
    pub cpu: Cpu,
    pub mem: Memory,
}

impl Vm {
    pub fn new(base_addr: u64, mem_size: usize) -> Self {
        Self {
            cpu: Cpu::new(),
            mem: Memory::new(base_addr, mem_size),
        }
    }

    /// 加载程序到内存
    pub fn load_program(&mut self, addr: u64, program: &[u8]) {
        self.mem.load(addr, program);
        self.cpu.set_pc(addr);
    }

    #[allow(dead_code)]
    /// 运行 VM
    pub fn run(&mut self) {
        self.cpu.run(&mut self.mem);
    }

    /// 单步执行，返回执行的指令数（0 表示停止）
    pub fn step(&mut self) -> u64 {
        self.cpu.step(&mut self.mem)
    }
}
