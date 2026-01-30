/// VM 模块
/// 组合 CPU 和 Memory

use crate::cpu::Cpu;
use crate::memory::Memory;

pub struct Vm {
    pub cpu: Cpu,
    pub mem: Memory,
}

impl Vm {
    pub fn new(mem_size: usize) -> Self {
        Self {
            cpu: Cpu::new(),
            mem: Memory::new(mem_size),
        }
    }

    /// 加载程序到内存
    pub fn load_program(&mut self, addr: usize, program: &[u8]) {
        self.mem.load(addr, program);
        self.cpu.set_pc(addr as u64);
    }

    #[allow(dead_code)]
    /// 运行 VM
    pub fn run(&mut self) {
        self.cpu.run(&mut self.mem);
    }

    /// 单步执行
    pub fn step(&mut self) -> bool {
        self.cpu.step(&mut self.mem)
    }
}
