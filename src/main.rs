mod cpu;
mod instruction;
mod memory;
mod vm;

use std::fs;
use vm::Vm;

fn main() {
    let mut vm = Vm::new(1024 * 1024);

    // 初始化数据区：数组 [1, 4, 37, 5, 0, 9, 8] 存放在地址 0x1000
    let data_addr: usize = 0x1000;
    let arr = [1u64, 4, 37, 5, 0, 9, 8];
    for (i, &val) in arr.iter().enumerate() {
        vm.mem.write_64(data_addr + i * 8, val);
    }

    // 从 bin 文件加载程序
    let bin_path = "test.bin";
    let program = fs::read(bin_path).expect(&format!("无法读取 {}", bin_path));
    vm.load_program(0, &program);
    
    println!("=== 运行 {} ===", bin_path);

    // 执行程序（最多 10000 步）
    for _ in 0..10000 {
        let pc_before = vm.cpu.pc();
        vm.step();
        if vm.cpu.pc() == pc_before {
            break;
        }
    }

    // 输出 0x1000 后的 30 个 u64
    println!("\n=== 内存 0x1000 起的 30 个 u64 ===");
    for i in 0..30 {
        let val = vm.mem.read_64(data_addr + i * 8);
        println!("[{}] 0x{:04x}: {}", i, data_addr + i * 8, val);
    }
}
