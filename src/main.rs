mod cpu;
mod elf;
mod host;
mod instruction;
mod memory;
mod syscall;
mod vm;

use std::fs;
use elf::ElfFile;
use memory::Memory;
use cpu::Cpu;
use syscall::FdTable;
use host::HostContext;

/// 设置程序栈，返回初始 SP
/// 栈布局（从高到低）：字符串数据 -> auxv -> envp(NULL) -> envp指针 -> argv(NULL) -> argv指针 -> argc
fn setup_stack(mem: &mut Memory, elf: &ElfFile, argv: &[&str], envp: &[String]) -> u64 {
    let mut sp = mem.stack_top();

    // 1. 写入 argv/envp 字符串，记录每个字符串的地址
    let mut argv_addrs: Vec<u64> = Vec::with_capacity(argv.len());
    for arg in argv.iter().rev() {
        let bytes = arg.as_bytes();
        sp -= (bytes.len() + 1) as u64; // +1 for null terminator
        sp &= !0xF; // 16 字节对齐
        for (i, &b) in bytes.iter().enumerate() {
            mem.write_8(sp + i as u64, b);
        }
        mem.write_8(sp + bytes.len() as u64, 0); // null terminator
        argv_addrs.push(sp);
    }
    argv_addrs.reverse(); // 恢复正序

    let mut env_addrs: Vec<u64> = Vec::with_capacity(envp.len());
    for env in envp.iter().rev() {
        let bytes = env.as_bytes();
        sp -= (bytes.len() + 1) as u64;
        sp &= !0xF;
        for (i, &b) in bytes.iter().enumerate() {
            mem.write_8(sp + i as u64, b);
        }
        mem.write_8(sp + bytes.len() as u64, 0);
        env_addrs.push(sp);
    }
    env_addrs.reverse();

    // 2. 写入 16 字节随机数（AT_RANDOM 指向这里）
    sp -= 16;
    let random_addr = sp;
    mem.write_64(sp, 0x1234567890abcdef);
    mem.write_64(sp + 8, 0xfedcba0987654321);

    // 3. auxv（辅助向量）
    let auxv: &[(u64, u64)] = &[
        (0, 0),                          // AT_NULL
        (25, random_addr),               // AT_RANDOM
        (16, 0),                         // AT_HWCAP
        (6, 4096),                       // AT_PAGESZ
        (9, elf.entry()),                // AT_ENTRY
        (3, elf.base_addr() + 64),       // AT_PHDR
        (5, elf.phnum() as u64),         // AT_PHNUM
        (4, 56),                         // AT_PHENT
    ];
    for &(key, val) in auxv.iter() {
        sp -= 16;
        mem.write_64(sp, key);
        mem.write_64(sp + 8, val);
    }

    // 4. envp 结束（NULL）+ envp 指针数组
    sp -= 8;
    mem.write_64(sp, 0);
    for &addr in env_addrs.iter().rev() {
        sp -= 8;
        mem.write_64(sp, addr);
    }

    // 5. argv 结束（NULL）+ argv 指针数组
    sp -= 8;
    mem.write_64(sp, 0);
    for &addr in argv_addrs.iter().rev() {
        sp -= 8;
        mem.write_64(sp, addr);
    }

    // 6. argc
    sp -= 8;
    mem.write_64(sp, argv.len() as u64);

    sp
}

struct HostOptions {
    sdl_fb: bool,
    sdl_scale: u32,
}

fn print_usage(program: &str) {
    eprintln!("用法: {} [--sdl-fb] [--sdl-scale N] <elf文件> [参数...]", program);
    eprintln!("提示: 在 <elf文件> 前使用 -- 可结束宿主参数解析");
}

fn main() {
    // 初始化日志（通过 RUST_LOG 环境变量控制）
    // RUST_LOG=debug ./rv64-vm program.elf
    env_logger::init();

    let quiet = std::env::var("RV64_VM_QUIET")
        .map(|v| v != "0")
        .unwrap_or(false);

    // 收集命令行参数
    // ./rv64-vm program.elf arg1 arg2 -> 被模拟程序看到 argv = ["program.elf", "arg1", "arg2"]
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    // 解析宿主参数（放在 elf 路径之前）
    let mut host_opts = HostOptions {
        sdl_fb: false,
        sdl_scale: 2,
    };
    let mut idx = 1;
    while idx < args.len() {
        match args[idx].as_str() {
            "--sdl-fb" => {
                host_opts.sdl_fb = true;
                idx += 1;
            }
            "--sdl-scale" => {
                if idx + 1 >= args.len() {
                    print_usage(&args[0]);
                    std::process::exit(1);
                }
                host_opts.sdl_scale = args[idx + 1].parse().unwrap_or(2);
                idx += 2;
            }
            "--" => {
                idx += 1;
                break;
            }
            flag if flag.starts_with('-') => {
                eprintln!("未知宿主参数: {}", flag);
                print_usage(&args[0]);
                std::process::exit(1);
            }
            _ => break,
        }
    }
    if idx >= args.len() {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    // 读取 ELF 文件
    let elf_arg = args[idx].clone();
    idx += 1;
    let guest_args: Vec<String> = args[idx..].to_vec();

    let elf_path = &elf_arg;
    // 转换为绝对路径（glibc 的 _dl_get_origin 要求 /proc/self/exe 返回绝对路径）
    let elf_path = fs::canonicalize(elf_path)
        .unwrap_or_else(|e| panic!("无法解析路径 {}: {}", elf_path, e))
        .to_string_lossy()
        .to_string();
    let elf_data = fs::read(&elf_path).unwrap_or_else(|e| panic!("无法读取 {}: {}", elf_path, e));

    // 解析 ELF
    let elf = ElfFile::new(elf_data).expect("ELF 解析失败");

    if !quiet {
        println!("=== ELF 信息 ===");
        println!("入口点: {:#x}", elf.entry());
        println!("基地址: {:#x}", elf.base_addr());
        println!("结束地址: {:#x}", elf.end_addr());
        println!("内存大小: {} 字节", elf.memory_size());
        println!("可加载段数: {}", elf.segments().len());
    }

    // 创建内存（ELF 需要的空间，栈独立管理）
    let mut mem = Memory::new(elf.base_addr(), elf.memory_size());

    // 加载 ELF 到内存
    elf.load_to_memory(&mut mem).expect("加载失败");

    // 创建 CPU 并设置入口点
    let mut cpu = Cpu::new();
    cpu.set_pc(elf.entry());

    // 模拟内核 execve 设置栈
    // 构建被模拟程序的 argv：elf_arg 是程序路径，guest_args 是参数
    let mut guest_argv: Vec<&str> = Vec::with_capacity(1 + guest_args.len());
    guest_argv.push(elf_arg.as_str());
    for arg in guest_args.iter() {
        guest_argv.push(arg.as_str());
    }
    let guest_envp: Vec<String> = std::env::vars()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();
    let sp = setup_stack(&mut mem, &elf, &guest_argv, &guest_envp);
    cpu.write_reg(2, sp);

    if !quiet {
        println!("\n=== 开始执行 ===");
        println!(
            "PC: {:#x}, SP: {:#x}, BRK: {:#x}",
            cpu.pc(),
            cpu.read_reg(2),
            mem.get_brk()
        );
    }

    // 创建文件描述符表
    let mut fd_table = FdTable::new();
    let mut host = HostContext::new(host_opts.sdl_fb, host_opts.sdl_scale);

    // 执行程序
    let total_steps = cpu.run(&mut mem, &mut fd_table, &elf_path, &mut host);
    if !quiet {
        println!("程序结束（共执行 {} 条指令）", total_steps);
    }

    // 输出寄存器状态
    if !quiet {
        println!("\n=== 寄存器状态 ===");
        for i in 0..32 {
            let val = cpu.read_reg(i);
            if val != 0 {
                println!("x{}: {:#x} ({})", i, val, val);
            }
        }
    }
}
