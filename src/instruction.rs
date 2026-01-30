/// 指令模块
/// 定义指令枚举和解码逻辑
///
/// ============================================================================
/// RISC-V 指令格式速查
/// ============================================================================
///
/// R-type: 寄存器-寄存器运算
/// ┌─────────┬───────┬───────┬────────┬───────┬─────────┐
/// │ funct7  │  rs2  │  rs1  │ funct3 │   rd  │ opcode  │
/// │ [31:25] │[24:20]│[19:15]│ [14:12]│ [11:7]│  [6:0]  │
/// │  7 bits │ 5 bits│ 5 bits│ 3 bits │ 5 bits│  7 bits │
/// └─────────┴───────┴───────┴────────┴───────┴─────────┘
/// opcode = 0110011
///
/// I-type: 立即数运算 / Load / JALR
/// ┌──────────────┬───────┬────────┬───────┬─────────┐
/// │   imm[11:0]  │  rs1  │ funct3 │   rd  │ opcode  │
/// │   [31:20]    │[19:15]│ [14:12]│ [11:7]│  [6:0]  │
/// │   12 bits    │ 5 bits│ 3 bits │ 5 bits│  7 bits │
/// └──────────────┴───────┴────────┴───────┴─────────┘
/// opcode: 0010011 (算术), 0000011 (Load), 1100111 (JALR)
/// 注意: imm 是有符号数，需要符号扩展到 64 位
///
/// S-type: Store
/// ┌──────────┬───────┬───────┬────────┬──────────┬─────────┐
/// │imm[11:5] │  rs2  │  rs1  │ funct3 │ imm[4:0] │ opcode  │
/// │ [31:25]  │[24:20]│[19:15]│ [14:12]│  [11:7]  │  [6:0]  │
/// │  7 bits  │ 5 bits│ 5 bits│ 3 bits │  5 bits  │  7 bits │
/// └──────────┴───────┴───────┴────────┴──────────┴─────────┘
/// opcode = 0100011
/// 注意: imm 分成两段，需要拼接后符号扩展
///       imm = {imm[11:5], imm[4:0]}
///
/// B-type: 分支
/// ┌───────┬────────┬───────┬───────┬────────┬────────┬───────┬─────────┐
/// │imm[12]│imm[10:5]│  rs2  │  rs1  │ funct3 │imm[4:1]│imm[11]│ opcode  │
/// │ [31]  │ [30:25] │[24:20]│[19:15]│ [14:12]│ [11:8] │  [7]  │  [6:0]  │
/// │ 1 bit │ 6 bits  │ 5 bits│ 5 bits│ 3 bits │ 4 bits │ 1 bit │  7 bits │
/// └───────┴─────────┴───────┴───────┴────────┴────────┴───────┴─────────┘
/// opcode = 1100011
/// 注意: imm 散落在各处，需要拼接: imm = {imm[12], imm[11], imm[10:5], imm[4:1], 0}
///       最低位固定为 0（2 字节对齐），实际偏移范围 ±4KB
///
/// U-type: 高位立即数 (LUI, AUIPC)
/// ┌──────────────────────┬───────┬─────────┐
/// │     imm[31:12]       │   rd  │ opcode  │
/// │      [31:12]         │ [11:7]│  [6:0]  │
/// │      20 bits         │ 5 bits│  7 bits │
/// └──────────────────────┴───────┴─────────┘
/// opcode: 0110111 (LUI), 0010111 (AUIPC)
/// 注意: imm 放在高 20 位，低 12 位补 0
///       LUI:   rd = imm << 12
///       AUIPC: rd = PC + (imm << 12)
///
/// J-type: 跳转 (JAL)
/// ┌───────┬──────────┬────────┬───────────┬───────┬─────────┐
/// │imm[20]│imm[10:1] │imm[11] │ imm[19:12]│   rd  │ opcode  │
/// │ [31]  │ [30:21]  │  [20]  │  [19:12]  │ [11:7]│  [6:0]  │
/// │ 1 bit │ 10 bits  │ 1 bit  │  8 bits   │ 5 bits│  7 bits │
/// └───────┴──────────┴────────┴───────────┴───────┴─────────┘
/// opcode = 1101111
/// 注意: imm 散落各处，需要拼接: imm = {imm[20], imm[19:12], imm[11], imm[10:1], 0}
///       最低位固定为 0，实际偏移范围 ±1MB
///
/// ============================================================================

/// RISC-V 指令枚举
#[derive(Debug, Clone, Copy)]
pub enum Instruction {
    // ========== R-type (opcode=0110011) ==========
    /// ADD rd, rs1, rs2 : rd = rs1 + rs2
    /// funct7=0000000, funct3=000
    Add { rd: usize, rs1: usize, rs2: usize },
    /// SUB rd, rs1, rs2 : rd = rs1 - rs2
    /// funct7=0100000, funct3=000
    Sub { rd: usize, rs1: usize, rs2: usize },

    // --- R-type 位运算 ---
    /// AND rd, rs1, rs2 : rd = rs1 & rs2
    /// funct7=0000000, funct3=111
    And { rd: usize, rs1: usize, rs2: usize },
    /// OR rd, rs1, rs2 : rd = rs1 | rs2
    /// funct7=0000000, funct3=110
    Or { rd: usize, rs1: usize, rs2: usize },
    /// XOR rd, rs1, rs2 : rd = rs1 ^ rs2
    /// funct7=0000000, funct3=100
    Xor { rd: usize, rs1: usize, rs2: usize },

    // --- R-type 移位 ---
    /// SLL rd, rs1, rs2 : rd = rs1 << rs2[5:0]  (逻辑左移，RV64 取低 6 位)
    /// funct7=0000000, funct3=001
    Sll { rd: usize, rs1: usize, rs2: usize },
    /// SRL rd, rs1, rs2 : rd = rs1 >> rs2[5:0]  (逻辑右移)
    /// funct7=0000000, funct3=101
    Srl { rd: usize, rs1: usize, rs2: usize },
    /// SRA rd, rs1, rs2 : rd = rs1 >> rs2[5:0]  (算术右移，保留符号位)
    /// funct7=0100000, funct3=101
    Sra { rd: usize, rs1: usize, rs2: usize },

    // --- R-type 比较 ---
    /// SLT rd, rs1, rs2 : rd = (rs1 < rs2) ? 1 : 0  (有符号比较)
    /// funct7=0000000, funct3=010
    Slt { rd: usize, rs1: usize, rs2: usize },
    /// SLTU rd, rs1, rs2 : rd = (rs1 < rs2) ? 1 : 0  (无符号比较)
    /// funct7=0000000, funct3=011
    Sltu { rd: usize, rs1: usize, rs2: usize },

    // ========== RV64I R-type 32位运算 (opcode=0111011) ==========
    /// ADDW rd, rs1, rs2 : rd = sext((rs1 + rs2)[31:0])
    Addw { rd: usize, rs1: usize, rs2: usize },
    /// SUBW rd, rs1, rs2 : rd = sext((rs1 - rs2)[31:0])
    Subw { rd: usize, rs1: usize, rs2: usize },
    /// SLLW rd, rs1, rs2 : rd = sext((rs1 << rs2[4:0])[31:0])
    Sllw { rd: usize, rs1: usize, rs2: usize },
    /// SRLW rd, rs1, rs2 : rd = sext((rs1[31:0] >> rs2[4:0]))
    Srlw { rd: usize, rs1: usize, rs2: usize },
    /// SRAW rd, rs1, rs2 : rd = sext((rs1[31:0] >> rs2[4:0])) (算术)
    Sraw { rd: usize, rs1: usize, rs2: usize },

    // ========== I-type 立即数运算 (opcode=0010011) ==========
    /// ADDI rd, rs1, imm : rd = rs1 + sext(imm)
    /// funct3=000
    Addi { rd: usize, rs1: usize, imm: i64 },
    /// ANDI rd, rs1, imm : rd = rs1 & sext(imm)
    /// funct3=111
    Andi { rd: usize, rs1: usize, imm: i64 },
    /// ORI rd, rs1, imm : rd = rs1 | sext(imm)
    /// funct3=110
    Ori { rd: usize, rs1: usize, imm: i64 },
    /// XORI rd, rs1, imm : rd = rs1 ^ sext(imm)
    /// funct3=100
    Xori { rd: usize, rs1: usize, imm: i64 },
    /// SLTI rd, rs1, imm : rd = (rs1 < sext(imm)) ? 1 : 0 (有符号)
    /// funct3=010
    Slti { rd: usize, rs1: usize, imm: i64 },
    /// SLTIU rd, rs1, imm : rd = (rs1 < sext(imm)) ? 1 : 0 (无符号比较)
    /// funct3=011
    Sltiu { rd: usize, rs1: usize, imm: i64 },
    /// SLLI rd, rs1, shamt : rd = rs1 << shamt (RV64: shamt[5:0])
    /// funct3=001
    Slli { rd: usize, rs1: usize, shamt: u32 },
    /// SRLI rd, rs1, shamt : rd = rs1 >> shamt (逻辑右移)
    /// funct3=101, imm[11:6]=000000
    Srli { rd: usize, rs1: usize, shamt: u32 },
    /// SRAI rd, rs1, shamt : rd = rs1 >> shamt (算术右移)
    /// funct3=101, imm[11:6]=010000
    Srai { rd: usize, rs1: usize, shamt: u32 },

    // ========== RV64I I-type 32位立即数运算 (opcode=0011011) ==========
    /// ADDIW rd, rs1, imm : rd = sext((rs1 + sext(imm))[31:0])
    Addiw { rd: usize, rs1: usize, imm: i64 },
    /// SLLIW rd, rs1, shamt : rd = sext((rs1 << shamt)[31:0])
    Slliw { rd: usize, rs1: usize, shamt: u32 },
    /// SRLIW rd, rs1, shamt : rd = sext((rs1[31:0] >> shamt))
    Srliw { rd: usize, rs1: usize, shamt: u32 },
    /// SRAIW rd, rs1, shamt : rd = sext((rs1[31:0] >> shamt)) (算术)
    Sraiw { rd: usize, rs1: usize, shamt: u32 },

    // ========== I-type Load (opcode=0000011) ==========
    /// LB rd, offset(rs1) : rd = sext(mem[rs1 + sext(offset)][7:0])
    /// funct3=000
    Lb { rd: usize, rs1: usize, imm: i64 },
    /// LH rd, offset(rs1) : rd = sext(mem[rs1 + sext(offset)][15:0])
    /// funct3=001
    Lh { rd: usize, rs1: usize, imm: i64 },
    /// LW rd, offset(rs1) : rd = sext(mem[rs1 + sext(offset)][31:0])
    /// funct3=010
    Lw { rd: usize, rs1: usize, imm: i64 },
    /// LD rd, offset(rs1) : rd = mem[rs1 + sext(offset)][63:0] (RV64)
    /// funct3=011
    Ld { rd: usize, rs1: usize, imm: i64 },
    /// LBU rd, offset(rs1) : rd = zext(mem[rs1 + sext(offset)][7:0])
    /// funct3=100
    Lbu { rd: usize, rs1: usize, imm: i64 },
    /// LHU rd, offset(rs1) : rd = zext(mem[rs1 + sext(offset)][15:0])
    /// funct3=101
    Lhu { rd: usize, rs1: usize, imm: i64 },
    /// LWU rd, offset(rs1) : rd = zext(mem[rs1 + sext(offset)][31:0]) (RV64)
    /// funct3=110
    Lwu { rd: usize, rs1: usize, imm: i64 },

    // ========== S-type Store (opcode=0100011) ==========
    /// SB rs2, offset(rs1) : mem[rs1 + sext(offset)] = rs2[7:0]
    /// funct3=000
    Sb { rs1: usize, rs2: usize, imm: i64 },
    /// SH rs2, offset(rs1) : mem[rs1 + sext(offset)] = rs2[15:0]
    /// funct3=001
    Sh { rs1: usize, rs2: usize, imm: i64 },
    /// SW rs2, offset(rs1) : mem[rs1 + sext(offset)] = rs2[31:0]
    /// funct3=010
    Sw { rs1: usize, rs2: usize, imm: i64 },
    /// SD rs2, offset(rs1) : mem[rs1 + sext(offset)] = rs2[63:0] (RV64)
    /// funct3=011
    Sd { rs1: usize, rs2: usize, imm: i64 },

    // ========== B-type 分支 (opcode=1100011) ==========
    /// BEQ rs1, rs2, offset : if (rs1 == rs2) PC += sext(offset)
    /// funct3=000
    Beq { rs1: usize, rs2: usize, imm: i64 },
    /// BNE rs1, rs2, offset : if (rs1 != rs2) PC += sext(offset)
    /// funct3=001
    Bne { rs1: usize, rs2: usize, imm: i64 },
    /// BLT rs1, rs2, offset : if (rs1 < rs2) PC += sext(offset) (有符号)
    /// funct3=100
    Blt { rs1: usize, rs2: usize, imm: i64 },
    /// BGE rs1, rs2, offset : if (rs1 >= rs2) PC += sext(offset) (有符号)
    /// funct3=101
    Bge { rs1: usize, rs2: usize, imm: i64 },
    /// BLTU rs1, rs2, offset : if (rs1 < rs2) PC += sext(offset) (无符号)
    /// funct3=110
    Bltu { rs1: usize, rs2: usize, imm: i64 },
    /// BGEU rs1, rs2, offset : if (rs1 >= rs2) PC += sext(offset) (无符号)
    /// funct3=111
    Bgeu { rs1: usize, rs2: usize, imm: i64 },

    // ========== J-type 跳转 (opcode=1101111) ==========
    /// JAL rd, offset : rd = PC + 4; PC += sext(offset)
    Jal { rd: usize, imm: i64 },

    // ========== I-type JALR (opcode=1100111) ==========
    /// JALR rd, rs1, offset : rd = PC + 4; PC = (rs1 + sext(offset)) & ~1
    Jalr { rd: usize, rs1: usize, imm: i64 },

    // ========== U-type (高位立即数) ==========
    /// LUI rd, imm : rd = imm << 12
    /// opcode=0110111
    Lui { rd: usize, imm: i64 },
    /// AUIPC rd, imm : rd = PC + (imm << 12)
    /// opcode=0010111
    Auipc { rd: usize, imm: i64 },
}
#[derive(Debug, Clone, Copy)]
pub enum InstType {
    R,
    I,
    S,
    B,
    U,
    J,
}
/// 从 32 位指令字解码出指令
pub fn decode(inst: u32) -> Instruction {
    let opcode = inst & 0b111_1111;
    match inst_type(inst) {
        InstType::R => decode_r(inst, opcode),
        InstType::I => decode_i(inst, opcode),
        InstType::S => decode_s(inst),
        InstType::B => decode_b(inst),
        InstType::U => decode_u(inst, opcode),
        InstType::J => decode_j(inst),
    }
}
fn inst_type(inst: u32) -> InstType {
    let opcode = inst & 0b111_1111; // 低 7 位是 opcode
    match opcode {
        0b0110011 => InstType::R, // ADD, SUB, AND, OR, XOR, SLL, SRL, SRA, SLT, SLTU
        0b0111011 => InstType::R, // RV64I: ADDW, SUBW, SLLW, SRLW, SRAW
        0b0010011 => InstType::I, // ADDI, ANDI, ORI, XORI, SLTI, SLTIU, SLLI, SRLI, SRAI
        0b0011011 => InstType::I, // RV64I: ADDIW, SLLIW, SRLIW, SRAIW
        0b0000011 => InstType::I, // LB, LH, LW, LD, LBU, LHU, LWU (Load)
        0b0100011 => InstType::S, // SB, SH, SW, SD (Store)
        0b1100011 => InstType::B, // BEQ, BNE, BLT, BGE, BLTU, BGEU (Branch)
        0b1101111 => InstType::J, // JAL
        0b1100111 => InstType::I, // JALR
        0b0110111 => InstType::U, // LUI
        0b0010111 => InstType::U, // AUIPC
        _ => panic!("Unknown opcode: {:#09b}", opcode),
    }
}
fn decode_r(inst: u32, opcode: u32) -> Instruction {
    let funct7 = (inst >> 25) & 0b111_1111;
    let rs2 = ((inst >> 20) & 0b1_1111) as usize;
    let rs1 = ((inst >> 15) & 0b1_1111) as usize;
    let funct3 = (inst >> 12) & 0b111;
    let rd = ((inst >> 7) & 0b1_1111) as usize;

    match opcode {
        0b0110011 => {
            // RV64I 基本 R-type
            match (funct7, funct3) {
                (0b0000000, 0b000) => Instruction::Add { rd, rs1, rs2 },
                (0b0100000, 0b000) => Instruction::Sub { rd, rs1, rs2 },
                (0b0000000, 0b111) => Instruction::And { rd, rs1, rs2 },
                (0b0000000, 0b110) => Instruction::Or { rd, rs1, rs2 },
                (0b0000000, 0b100) => Instruction::Xor { rd, rs1, rs2 },
                (0b0000000, 0b001) => Instruction::Sll { rd, rs1, rs2 },
                (0b0000000, 0b101) => Instruction::Srl { rd, rs1, rs2 },
                (0b0100000, 0b101) => Instruction::Sra { rd, rs1, rs2 },
                (0b0000000, 0b010) => Instruction::Slt { rd, rs1, rs2 },
                (0b0000000, 0b011) => Instruction::Sltu { rd, rs1, rs2 },
                _ => panic!("Unknown R-type: funct7={:#09b}, funct3={:#05b}", funct7, funct3),
            }
        }
        0b0111011 => {
            // RV64I 32位运算 (结果符号扩展到64位)
            match (funct7, funct3) {
                (0b0000000, 0b000) => Instruction::Addw { rd, rs1, rs2 },
                (0b0100000, 0b000) => Instruction::Subw { rd, rs1, rs2 },
                (0b0000000, 0b001) => Instruction::Sllw { rd, rs1, rs2 },
                (0b0000000, 0b101) => Instruction::Srlw { rd, rs1, rs2 },
                (0b0100000, 0b101) => Instruction::Sraw { rd, rs1, rs2 },
                _ => panic!("Unknown R-type (W): funct7={:#09b}, funct3={:#05b}", funct7, funct3),
            }
        }
        _ => panic!("Unknown R-type opcode: {:#09b}", opcode),
    }
}

/// I-type 解码
fn decode_i(inst: u32, opcode: u32) -> Instruction {
    let rs1 = ((inst >> 15) & 0b1_1111) as usize;
    let funct3 = (inst >> 12) & 0b111;
    let rd = ((inst >> 7) & 0b1_1111) as usize;

    // 提取 imm[11:0] 并符号扩展到 i64
    let imm_raw = (inst >> 20) & 0xFFF;
    let imm = ((imm_raw as i32) << 20 >> 20) as i64;

    match opcode {
        0b0010011 => {
            // 立即数算术运算
            match funct3 {
                0b000 => Instruction::Addi { rd, rs1, imm },
                0b111 => Instruction::Andi { rd, rs1, imm },
                0b110 => Instruction::Ori { rd, rs1, imm },
                0b100 => Instruction::Xori { rd, rs1, imm },
                0b010 => Instruction::Slti { rd, rs1, imm },
                0b011 => Instruction::Sltiu { rd, rs1, imm },
                0b001 => {
                    // SLLI: shamt 在 imm[5:0] (RV64)
                    let shamt = (imm_raw & 0b11_1111) as u32;
                    Instruction::Slli { rd, rs1, shamt }
                }
                0b101 => {
                    // SRLI/SRAI: 由 imm[11:6] 区分
                    let shamt = (imm_raw & 0b11_1111) as u32;
                    let funct6 = (imm_raw >> 6) & 0b11_1111;
                    match funct6 {
                        0b000000 => Instruction::Srli { rd, rs1, shamt },
                        0b010000 => Instruction::Srai { rd, rs1, shamt },
                        _ => panic!("Unknown shift: funct6={:#08b}", funct6),
                    }
                }
                _ => panic!("Unknown I-type arithmetic: funct3={:#05b}", funct3),
            }
        }
        0b0011011 => {
            // RV64I 32位立即数运算
            match funct3 {
                0b000 => Instruction::Addiw { rd, rs1, imm },
                0b001 => {
                    let shamt = (imm_raw & 0b1_1111) as u32; // 只取低5位
                    Instruction::Slliw { rd, rs1, shamt }
                }
                0b101 => {
                    let shamt = (imm_raw & 0b1_1111) as u32;
                    let funct7 = (imm_raw >> 5) & 0b111_1111;
                    match funct7 {
                        0b0000000 => Instruction::Srliw { rd, rs1, shamt },
                        0b0100000 => Instruction::Sraiw { rd, rs1, shamt },
                        _ => panic!("Unknown shift (W): funct7={:#09b}", funct7),
                    }
                }
                _ => panic!("Unknown I-type (W): funct3={:#05b}", funct3),
            }
        }
        0b0000011 => {
            // Load 指令
            match funct3 {
                0b000 => Instruction::Lb { rd, rs1, imm },
                0b001 => Instruction::Lh { rd, rs1, imm },
                0b010 => Instruction::Lw { rd, rs1, imm },
                0b011 => Instruction::Ld { rd, rs1, imm },
                0b100 => Instruction::Lbu { rd, rs1, imm },
                0b101 => Instruction::Lhu { rd, rs1, imm },
                0b110 => Instruction::Lwu { rd, rs1, imm },
                _ => panic!("Unknown Load: funct3={:#05b}", funct3),
            }
        }
        0b1100111 => Instruction::Jalr { rd, rs1, imm },
        _ => panic!("Unknown I-type opcode: {:#09b}", opcode),
    }
}

/// S-type 解码
fn decode_s(inst: u32) -> Instruction {
    let rs2 = ((inst >> 20) & 0b1_1111) as usize;
    let rs1 = ((inst >> 15) & 0b1_1111) as usize;
    let funct3 = (inst >> 12) & 0b111;

    // 提取 imm[11:5] 和 imm[4:0]，拼接后符号扩展到 i64
    let imm: i64 = {
        let imm_11_5 = (inst >> 25) & 0b111_1111;
        let imm_4_0 = (inst >> 7) & 0b1_1111;
        let imm_raw = (imm_11_5 << 5) | imm_4_0;
        ((imm_raw as i32) << 20 >> 20) as i64 // 符号扩展
    };

    match funct3 {
        0b000 => Instruction::Sb { rs1, rs2, imm },
        0b001 => Instruction::Sh { rs1, rs2, imm },
        0b010 => Instruction::Sw { rs1, rs2, imm },
        0b011 => Instruction::Sd { rs1, rs2, imm },
        _ => panic!("Unknown S-type: funct3={:#05b}", funct3),
    }
}

/// B-type 解码
fn decode_b(inst: u32) -> Instruction {
    let rs2 = ((inst >> 20) & 0b1_1111) as usize;
    let rs1 = ((inst >> 15) & 0b1_1111) as usize;
    let funct3 = (inst >> 12) & 0b111;

    // 提取各个 imm 片段，拼接后符号扩展到 i64
    // imm[12] 在 inst[31]
    // imm[11] 在 inst[7]
    // imm[10:5] 在 inst[30:25]
    // imm[4:1] 在 inst[11:8]
    // imm[0] = 0 (固定)
    let imm: i64 = {
        let imm_12 = (inst >> 31) & 0b1;
        let imm_11 = (inst >> 7) & 0b1;
        let imm_10_5 = (inst >> 25) & 0b11_1111;
        let imm_4_1 = (inst >> 8) & 0b1111;
        let imm_raw = (imm_12 << 12) | (imm_11 << 11) | (imm_10_5 << 5) | (imm_4_1 << 1);
        ((imm_raw as i32) << 19 >> 19) as i64 // 13 位符号扩展
    };

    match funct3 {
        0b000 => Instruction::Beq { rs1, rs2, imm },
        0b001 => Instruction::Bne { rs1, rs2, imm },
        0b100 => Instruction::Blt { rs1, rs2, imm },
        0b101 => Instruction::Bge { rs1, rs2, imm },
        0b110 => Instruction::Bltu { rs1, rs2, imm },
        0b111 => Instruction::Bgeu { rs1, rs2, imm },
        _ => panic!("Unknown B-type: funct3={:#05b}", funct3),
    }
}

/// U-type 解码
fn decode_u(inst: u32, opcode: u32) -> Instruction {
    let rd = ((inst >> 7) & 0b1_1111) as usize;

    // 提取 imm[31:12]，符号扩展到 i64
    // 注意: inst[31:12] 这 20 位就是最终值的高 20 位
    let imm: i64 = (((inst >> 12) << 12) as i32) as i64;
    
    match opcode {
        0b0110111 => Instruction::Lui { rd, imm },
        0b0010111 => Instruction::Auipc { rd, imm },
        _ => panic!("Unknown U-type: opcode={:#09b}", opcode),
    }
}

/// J-type 解码
fn decode_j(inst: u32) -> Instruction {
    let rd: usize = ((inst >> 7) & 0b1_1111) as usize;

    // 提取各个 imm 片段，拼接后符号扩展到 i64
    let imm: i64 = {
        let imm_20 = (inst >> 31) & 1;
        let imm_19_12 = (inst >> 12) & 0xFF;
        let imm_11 = (inst >> 20) & 1;
        let imm_10_1 = (inst >> 21) & 0x3FF;
        let imm_raw = (imm_20 << 20) | (imm_19_12 << 12) | (imm_11 << 11) | (imm_10_1 << 1);
        ((imm_raw as i32) << 11 >> 11) as i64 // 21 位符号扩展
    };

    Instruction::Jal { rd, imm }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========== R-type 测试 ==========

    #[test]
    fn test_decode_add() {
        // ADD x3, x1, x2
        let inst: u32 = 0b0000000_00010_00001_000_00011_0110011;
        match decode(inst) {
            Instruction::Add { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (3, 1, 2));
            }
            _ => panic!("Expected Add"),
        }
    }

    #[test]
    fn test_decode_and() {
        // AND x7, x8, x9
        let inst: u32 = 0b0000000_01001_01000_111_00111_0110011;
        match decode(inst) {
            Instruction::And { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (7, 8, 9));
            }
            _ => panic!("Expected And"),
        }
    }

    #[test]
    fn test_decode_sll() {
        // SLL x4, x5, x6
        let inst: u32 = 0b0000000_00110_00101_001_00100_0110011;
        match decode(inst) {
            Instruction::Sll { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (4, 5, 6));
            }
            _ => panic!("Expected Sll"),
        }
    }

    #[test]
    fn test_decode_slt() {
        // SLT x1, x2, x3
        let inst: u32 = 0b0000000_00011_00010_010_00001_0110011;
        match decode(inst) {
            Instruction::Slt { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (1, 2, 3));
            }
            _ => panic!("Expected Slt"),
        }
    }

    // ========== I-type 测试 ==========

    #[test]
    fn test_decode_addi_positive() {
        // ADDI x1, x2, 100
        let inst: u32 = 0b000001100100_00010_000_00001_0010011;
        match decode(inst) {
            Instruction::Addi { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, 100));
            }
            _ => panic!("Expected Addi"),
        }
    }

    #[test]
    fn test_decode_addi_negative() {
        // ADDI x1, x2, -1
        let inst: u32 = 0b111111111111_00010_000_00001_0010011;
        match decode(inst) {
            Instruction::Addi { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, -1));
            }
            _ => panic!("Expected Addi"),
        }
    }

    #[test]
    fn test_decode_lb() {
        // LB x5, 8(x10)
        let inst: u32 = 0b000000001000_01010_000_00101_0000011;
        match decode(inst) {
            Instruction::Lb { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (5, 10, 8));
            }
            _ => panic!("Expected Lb"),
        }
    }

    // ========== S-type 测试 ==========

    #[test]
    fn test_decode_sh_positive() {
        // SH x2, 16(x1)
        let inst: u32 = 0b0000000_00010_00001_001_10000_0100011;
        match decode(inst) {
            Instruction::Sh { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (1, 2, 16));
            }
            _ => panic!("Expected Sh"),
        }
    }

    #[test]
    fn test_decode_sh_negative() {
        // SH x2, -4(x1)
        let inst: u32 = 0b1111111_00010_00001_001_11100_0100011;
        match decode(inst) {
            Instruction::Sh { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (1, 2, -4));
            }
            _ => panic!("Expected Sh"),
        }
    }

    // ========== B-type 测试 ==========

    #[test]
    fn test_decode_beq_positive() {
        // BEQ x1, x2, 8
        let inst: u32 = 0b0_000000_00010_00001_000_0100_0_1100011;
        match decode(inst) {
            Instruction::Beq { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (1, 2, 8));
            }
            _ => panic!("Expected Beq"),
        }
    }

    #[test]
    fn test_decode_beq_negative() {
        // BEQ x1, x2, -8
        let inst: u32 = 0b1_111111_00010_00001_000_1100_1_1100011;
        match decode(inst) {
            Instruction::Beq { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (1, 2, -8));
            }
            _ => panic!("Expected Beq"),
        }
    }

    // ========== U-type 测试 ==========

    #[test]
    fn test_decode_lui() {
        // LUI x1, 0x12345
        let inst: u32 = (0x12345 << 12) | (1 << 7) | 0b0110111;
        match decode(inst) {
            Instruction::Lui { rd, imm } => {
                assert_eq!(rd, 1);
                assert_eq!(imm, 0x12345000);
            }
            _ => panic!("Expected Lui"),
        }
    }

    #[test]
    fn test_decode_auipc() {
        // AUIPC x2, 0x1000
        let inst: u32 = (0x1000 << 12) | (2 << 7) | 0b0010111;
        match decode(inst) {
            Instruction::Auipc { rd, imm } => {
                assert_eq!(rd, 2);
                assert_eq!(imm, 0x1000000);
            }
            _ => panic!("Expected Auipc"),
        }
    }

    // ========== J-type 测试 ==========

    #[test]
    fn test_decode_jal_positive() {
        // JAL x1, 8
        // imm = 8 = 0...01000, imm[20]=0, imm[19:12]=0, imm[11]=0, imm[10:1]=0100
        let inst: u32 = 0b0_0000000100_0_00000000_00001_1101111;
        match decode(inst) {
            Instruction::Jal { rd, imm } => {
                assert_eq!(rd, 1);
                assert_eq!(imm, 8);
            }
            _ => panic!("Expected Jal"),
        }
    }

    #[test]
    fn test_decode_jal_negative() {
        // JAL x1, -4
        // -4 = 111...11100 (21 bits)
        // imm[20]=1, imm[19:12]=11111111, imm[11]=1, imm[10:1]=1111111110
        let inst: u32 = 0b1_1111111110_1_11111111_00001_1101111;
        match decode(inst) {
            Instruction::Jal { rd, imm } => {
                assert_eq!(rd, 1);
                assert_eq!(imm, -4);
            }
            _ => panic!("Expected Jal"),
        }
    }

    // ========== 新增 R-type 测试 ==========

    #[test]
    fn test_decode_or() {
        // OR x3, x4, x5
        let inst: u32 = 0b0000000_00101_00100_110_00011_0110011;
        match decode(inst) {
            Instruction::Or { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (3, 4, 5));
            }
            _ => panic!("Expected Or"),
        }
    }

    #[test]
    fn test_decode_xor() {
        // XOR x6, x7, x8
        let inst: u32 = 0b0000000_01000_00111_100_00110_0110011;
        match decode(inst) {
            Instruction::Xor { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (6, 7, 8));
            }
            _ => panic!("Expected Xor"),
        }
    }

    #[test]
    fn test_decode_srl() {
        // SRL x1, x2, x3
        let inst: u32 = 0b0000000_00011_00010_101_00001_0110011;
        match decode(inst) {
            Instruction::Srl { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (1, 2, 3));
            }
            _ => panic!("Expected Srl"),
        }
    }

    #[test]
    fn test_decode_sra() {
        // SRA x4, x5, x6
        let inst: u32 = 0b0100000_00110_00101_101_00100_0110011;
        match decode(inst) {
            Instruction::Sra { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (4, 5, 6));
            }
            _ => panic!("Expected Sra"),
        }
    }

    #[test]
    fn test_decode_sltu() {
        // SLTU x7, x8, x9
        let inst: u32 = 0b0000000_01001_01000_011_00111_0110011;
        match decode(inst) {
            Instruction::Sltu { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (7, 8, 9));
            }
            _ => panic!("Expected Sltu"),
        }
    }

    #[test]
    fn test_decode_sub() {
        // SUB x10, x11, x12
        let inst: u32 = 0b0100000_01100_01011_000_01010_0110011;
        match decode(inst) {
            Instruction::Sub { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (10, 11, 12));
            }
            _ => panic!("Expected Sub"),
        }
    }

    // ========== 新增 I-type 立即数运算测试 ==========

    #[test]
    fn test_decode_andi() {
        // ANDI x1, x2, 0x7FF
        let inst: u32 = 0b011111111111_00010_111_00001_0010011;
        match decode(inst) {
            Instruction::Andi { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, 0x7FF));
            }
            _ => panic!("Expected Andi"),
        }
    }

    #[test]
    fn test_decode_ori() {
        // ORI x3, x4, 0x123
        let inst: u32 = 0b000100100011_00100_110_00011_0010011;
        match decode(inst) {
            Instruction::Ori { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (3, 4, 0x123));
            }
            _ => panic!("Expected Ori"),
        }
    }

    #[test]
    fn test_decode_xori() {
        // XORI x5, x6, -1
        let inst: u32 = 0b111111111111_00110_100_00101_0010011;
        match decode(inst) {
            Instruction::Xori { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (5, 6, -1));
            }
            _ => panic!("Expected Xori"),
        }
    }

    #[test]
    fn test_decode_slti() {
        // SLTI x7, x8, 100
        let inst: u32 = 0b000001100100_01000_010_00111_0010011;
        match decode(inst) {
            Instruction::Slti { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (7, 8, 100));
            }
            _ => panic!("Expected Slti"),
        }
    }

    #[test]
    fn test_decode_sltiu() {
        // SLTIU x9, x10, 200
        let inst: u32 = 0b000011001000_01010_011_01001_0010011;
        match decode(inst) {
            Instruction::Sltiu { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (9, 10, 200));
            }
            _ => panic!("Expected Sltiu"),
        }
    }

    #[test]
    fn test_decode_slli() {
        // SLLI x1, x2, 5
        let inst: u32 = 0b000000_000101_00010_001_00001_0010011;
        match decode(inst) {
            Instruction::Slli { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (1, 2, 5));
            }
            _ => panic!("Expected Slli"),
        }
    }

    #[test]
    fn test_decode_srli() {
        // SRLI x3, x4, 10
        let inst: u32 = 0b000000_001010_00100_101_00011_0010011;
        match decode(inst) {
            Instruction::Srli { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (3, 4, 10));
            }
            _ => panic!("Expected Srli"),
        }
    }

    #[test]
    fn test_decode_srai() {
        // SRAI x5, x6, 20
        let inst: u32 = 0b010000_010100_00110_101_00101_0010011;
        match decode(inst) {
            Instruction::Srai { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (5, 6, 20));
            }
            _ => panic!("Expected Srai"),
        }
    }

    // ========== 新增 Load 测试 ==========

    #[test]
    fn test_decode_lh() {
        // LH x1, 4(x2)
        let inst: u32 = 0b000000000100_00010_001_00001_0000011;
        match decode(inst) {
            Instruction::Lh { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, 4));
            }
            _ => panic!("Expected Lh"),
        }
    }

    #[test]
    fn test_decode_lw() {
        // LW x3, 8(x4)
        let inst: u32 = 0b000000001000_00100_010_00011_0000011;
        match decode(inst) {
            Instruction::Lw { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (3, 4, 8));
            }
            _ => panic!("Expected Lw"),
        }
    }

    #[test]
    fn test_decode_ld() {
        // LD x5, 16(x6)
        let inst: u32 = 0b000000010000_00110_011_00101_0000011;
        match decode(inst) {
            Instruction::Ld { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (5, 6, 16));
            }
            _ => panic!("Expected Ld"),
        }
    }

    #[test]
    fn test_decode_lbu() {
        // LBU x7, 1(x8)
        let inst: u32 = 0b000000000001_01000_100_00111_0000011;
        match decode(inst) {
            Instruction::Lbu { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (7, 8, 1));
            }
            _ => panic!("Expected Lbu"),
        }
    }

    #[test]
    fn test_decode_lhu() {
        // LHU x9, 2(x10)
        let inst: u32 = 0b000000000010_01010_101_01001_0000011;
        match decode(inst) {
            Instruction::Lhu { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (9, 10, 2));
            }
            _ => panic!("Expected Lhu"),
        }
    }

    #[test]
    fn test_decode_lwu() {
        // LWU x11, 4(x12)
        let inst: u32 = 0b000000000100_01100_110_01011_0000011;
        match decode(inst) {
            Instruction::Lwu { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (11, 12, 4));
            }
            _ => panic!("Expected Lwu"),
        }
    }

    // ========== 新增 Store 测试 ==========

    #[test]
    fn test_decode_sb() {
        // SB x1, 5(x2)
        let inst: u32 = 0b0000000_00001_00010_000_00101_0100011;
        match decode(inst) {
            Instruction::Sb { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (2, 1, 5));
            }
            _ => panic!("Expected Sb"),
        }
    }

    #[test]
    fn test_decode_sw() {
        // SW x3, 8(x4)
        let inst: u32 = 0b0000000_00011_00100_010_01000_0100011;
        match decode(inst) {
            Instruction::Sw { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (4, 3, 8));
            }
            _ => panic!("Expected Sw"),
        }
    }

    #[test]
    fn test_decode_sd() {
        // SD x5, 16(x6)
        let inst: u32 = 0b0000000_00101_00110_011_10000_0100011;
        match decode(inst) {
            Instruction::Sd { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (6, 5, 16));
            }
            _ => panic!("Expected Sd"),
        }
    }

    // ========== 新增 Branch 测试 ==========

    #[test]
    fn test_decode_bne() {
        // BNE x1, x2, 12
        let inst: u32 = 0b0_000000_00010_00001_001_0110_0_1100011;
        match decode(inst) {
            Instruction::Bne { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (1, 2, 12));
            }
            _ => panic!("Expected Bne"),
        }
    }

    #[test]
    fn test_decode_blt() {
        // BLT x3, x4, 16
        let inst: u32 = 0b0_000000_00100_00011_100_1000_0_1100011;
        match decode(inst) {
            Instruction::Blt { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (3, 4, 16));
            }
            _ => panic!("Expected Blt"),
        }
    }

    #[test]
    fn test_decode_bge() {
        // BGE x5, x6, 20
        let inst: u32 = 0b0_000000_00110_00101_101_1010_0_1100011;
        match decode(inst) {
            Instruction::Bge { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (5, 6, 20));
            }
            _ => panic!("Expected Bge"),
        }
    }

    #[test]
    fn test_decode_bltu() {
        // BLTU x7, x8, 24
        let inst: u32 = 0b0_000000_01000_00111_110_1100_0_1100011;
        match decode(inst) {
            Instruction::Bltu { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (7, 8, 24));
            }
            _ => panic!("Expected Bltu"),
        }
    }

    #[test]
    fn test_decode_bgeu() {
        // BGEU x9, x10, 28
        let inst: u32 = 0b0_000000_01010_01001_111_1110_0_1100011;
        match decode(inst) {
            Instruction::Bgeu { rs1, rs2, imm } => {
                assert_eq!((rs1, rs2, imm), (9, 10, 28));
            }
            _ => panic!("Expected Bgeu"),
        }
    }

    // ========== 新增 JALR 测试 ==========

    #[test]
    fn test_decode_jalr() {
        // JALR x1, x2, 100
        let inst: u32 = 0b000001100100_00010_000_00001_1100111;
        match decode(inst) {
            Instruction::Jalr { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, 100));
            }
            _ => panic!("Expected Jalr"),
        }
    }

    // ========== RV64I 32位运算测试 ==========

    #[test]
    fn test_decode_addw() {
        // ADDW x1, x2, x3
        let inst: u32 = 0b0000000_00011_00010_000_00001_0111011;
        match decode(inst) {
            Instruction::Addw { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (1, 2, 3));
            }
            _ => panic!("Expected Addw"),
        }
    }

    #[test]
    fn test_decode_subw() {
        // SUBW x4, x5, x6
        let inst: u32 = 0b0100000_00110_00101_000_00100_0111011;
        match decode(inst) {
            Instruction::Subw { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (4, 5, 6));
            }
            _ => panic!("Expected Subw"),
        }
    }

    #[test]
    fn test_decode_sllw() {
        // SLLW x7, x8, x9
        let inst: u32 = 0b0000000_01001_01000_001_00111_0111011;
        match decode(inst) {
            Instruction::Sllw { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (7, 8, 9));
            }
            _ => panic!("Expected Sllw"),
        }
    }

    #[test]
    fn test_decode_srlw() {
        // SRLW x10, x11, x12
        let inst: u32 = 0b0000000_01100_01011_101_01010_0111011;
        match decode(inst) {
            Instruction::Srlw { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (10, 11, 12));
            }
            _ => panic!("Expected Srlw"),
        }
    }

    #[test]
    fn test_decode_sraw() {
        // SRAW x13, x14, x15
        let inst: u32 = 0b0100000_01111_01110_101_01101_0111011;
        match decode(inst) {
            Instruction::Sraw { rd, rs1, rs2 } => {
                assert_eq!((rd, rs1, rs2), (13, 14, 15));
            }
            _ => panic!("Expected Sraw"),
        }
    }

    #[test]
    fn test_decode_addiw() {
        // ADDIW x1, x2, 50
        let inst: u32 = 0b000000110010_00010_000_00001_0011011;
        match decode(inst) {
            Instruction::Addiw { rd, rs1, imm } => {
                assert_eq!((rd, rs1, imm), (1, 2, 50));
            }
            _ => panic!("Expected Addiw"),
        }
    }

    #[test]
    fn test_decode_slliw() {
        // SLLIW x3, x4, 5
        let inst: u32 = 0b0000000_00101_00100_001_00011_0011011;
        match decode(inst) {
            Instruction::Slliw { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (3, 4, 5));
            }
            _ => panic!("Expected Slliw"),
        }
    }

    #[test]
    fn test_decode_srliw() {
        // SRLIW x5, x6, 10
        let inst: u32 = 0b0000000_01010_00110_101_00101_0011011;
        match decode(inst) {
            Instruction::Srliw { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (5, 6, 10));
            }
            _ => panic!("Expected Srliw"),
        }
    }

    #[test]
    fn test_decode_sraiw() {
        // SRAIW x7, x8, 15
        let inst: u32 = 0b0100000_01111_01000_101_00111_0011011;
        match decode(inst) {
            Instruction::Sraiw { rd, rs1, shamt } => {
                assert_eq!((rd, rs1, shamt), (7, 8, 15));
            }
            _ => panic!("Expected Sraiw"),
        }
    }
}