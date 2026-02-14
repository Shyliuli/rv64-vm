/// VM 模块
/// 组合 CPU 和 Memory
use crate::cpu::Cpu;
use crate::host::HostContext;
use crate::memory::Memory;
use crate::syscall::FdTable;

pub struct Vm {
    pub cpu: Cpu,
    pub mem: Memory,
    pub fd_table: FdTable,
}

impl Vm {
    #[allow(dead_code)]
    pub fn new(base_addr: u64, mem_size: usize) -> Self {
        Self {
            cpu: Cpu::new(),
            mem: Memory::new(base_addr, mem_size),
            fd_table: FdTable::new(),
        }
    }

    /// 加载程序到内存
    #[allow(dead_code)]
    pub fn load_program(&mut self, addr: u64, program: &[u8]) {
        self.mem.load(addr, program);
        self.cpu.set_pc(addr);
    }

    #[allow(dead_code)]
    /// 运行 VM
    pub fn run(&mut self, exe_path: &str, host: &mut HostContext) {
        self.cpu
            .run(&mut self.mem, &mut self.fd_table, exe_path, host);
    }

    /// 单步执行，返回执行的指令数（0 表示停止）
    #[allow(dead_code)]
    pub fn step(&mut self) -> u64 {
        self.cpu.step(&mut self.mem)
    }
}
