mod cpu;
mod elf;
mod instruction;
mod memory;
mod syscall;
mod vm;

use std::fs;
use elf::ElfFile;
use memory::Memory;
use cpu::Cpu;

fn main() {
    // 初始化日志（通过 RUST_LOG 环境变量控制）
    // RUST_LOG=debug ./rv64-vm program.elf
    env_logger::init();
    // 读取 ELF 文件
    let elf_path = std::env::args().nth(1).unwrap_or_else(|| "test.elf".to_string());
    let elf_data = fs::read(&elf_path).unwrap_or_else(|e| panic!("无法读取 {}: {}", elf_path, e));

    // 解析 ELF
    let elf = ElfFile::new(elf_data).expect("ELF 解析失败");

    println!("=== ELF 信息 ===");
    println!("入口点: {:#x}", elf.entry());
    println!("基地址: {:#x}", elf.base_addr());
    println!("结束地址: {:#x}", elf.end_addr());
    println!("内存大小: {} 字节", elf.memory_size());
    println!("可加载段数: {}", elf.segments().len());

    // 创建内存（ELF 需要的空间，栈独立管理）
    let mut mem = Memory::new(elf.base_addr(), elf.memory_size());

    // 加载 ELF 到内存
    elf.load_to_memory(&mut mem).expect("加载失败");

    // 创建 CPU 并设置入口点
    let mut cpu = Cpu::new();
    cpu.set_pc(elf.entry());

    // HACK: 模拟内核 execve 设置栈
    // 未来应该重构到独立模块，支持传递命令行参数
    // 详见 llm/STACK_SETUP.md
    let sp = {
        let mut sp = mem.stack_top();

        // 先写入 16 字节随机数（AT_RANDOM 指向这里）
        sp -= 16;
        let random_addr = sp;
        // 简单的伪随机数，实际应该用真随机
        mem.write_64(sp, 0x1234567890abcdef);
        mem.write_64(sp + 8, 0xfedcba0987654321);

        // auxv（辅助向量）- 从后往前写
        // AT_NULL (0) - 结束标记
        sp -= 16;
        mem.write_64(sp, 0);      // AT_NULL
        mem.write_64(sp + 8, 0);  // value

        // AT_RANDOM (25) - 16 字节随机数地址，glibc 栈保护需要
        sp -= 16;
        mem.write_64(sp, 25);     // AT_RANDOM
        mem.write_64(sp + 8, random_addr);

        // AT_HWCAP (16) - 硬件能力标志
        sp -= 16;
        mem.write_64(sp, 16);     // AT_HWCAP
        mem.write_64(sp + 8, 0);  // 无特殊硬件能力

        // AT_PAGESZ (6) - 页大小，musl malloc 需要
        sp -= 16;
        mem.write_64(sp, 6);      // AT_PAGESZ
        mem.write_64(sp + 8, 4096);

        // AT_ENTRY (9) - 程序入口点
        sp -= 16;
        mem.write_64(sp, 9);      // AT_ENTRY
        mem.write_64(sp + 8, elf.entry());

        // AT_PHDR (3) - Program Header 地址
        sp -= 16;
        mem.write_64(sp, 3);      // AT_PHDR
        mem.write_64(sp + 8, elf.base_addr() + 64);  // ELF header 后面

        // AT_PHNUM (5) - Program Header 数量
        sp -= 16;
        mem.write_64(sp, 5);      // AT_PHNUM
        mem.write_64(sp + 8, elf.phnum() as u64);

        // AT_PHENT (4) - Program Header 条目大小
        sp -= 16;
        mem.write_64(sp, 4);      // AT_PHENT
        mem.write_64(sp + 8, 56); // sizeof(Elf64_Phdr)

        // envp 结束
        sp -= 8;
        mem.write_64(sp, 0);
        // argv 结束
        sp -= 8;
        mem.write_64(sp, 0);
        // argc = 0
        sp -= 8;
        mem.write_64(sp, 0);
        sp
    };
    cpu.write_reg(2, sp);

    println!("\n=== 开始执行 ===");
    println!("PC: {:#x}, SP: {:#x}, BRK: {:#x}", cpu.pc(), cpu.read_reg(2), mem.get_brk());

    // 执行程序
    let total_steps = cpu.run(&mut mem);
    println!("程序结束（共执行 {} 条指令）", total_steps);

    // 输出寄存器状态
    println!("\n=== 寄存器状态 ===");
    for i in 0..32 {
        let val = cpu.read_reg(i);
        if val != 0 {
            println!("x{}: {:#x} ({})", i, val, val);
        }
    }
}
