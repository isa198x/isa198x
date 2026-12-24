//! CSG 65CE02 and CSG 4502 instruction-set extensions over the NMOS 6502.
//!
//! The 65CE02 descends from the Rockwell 65C02 but replaces the eight plain
//! `(zp)` accumulator forms with `(zp),z`. `SET` therefore contains the
//! compatible CMOS forms, Rockwell bit operations, and all CE additions, but
//! deliberately omits those displaced forms. `CSG4502_SET` replaces reserved
//! `AUG` with `MAP` and adds the `EOM` spelling of opcode `$EA`.
//!
//! Provenance: `CE_ADDITIONS` is written from Commodore's *IC, LSI,
//! Microprocessor, 4510* (drawing 390490, revision 1, 1991), section 2.4.4,
//! "65CE02 Core Instruction Set", sheets 19 to 33: opcodes, operand sizes,
//! cycle counts and flags. The specification has no `AUG`.

use crate::{Cycles, Endianness, Form, Instruction, InstructionSet, Operand, OperandKind};

const IMM8: Operand = Operand {
    kind: OperandKind::Immediate,
    bytes: 1,
};
const IMM16: Operand = Operand {
    kind: OperandKind::Immediate,
    bytes: 2,
};
const DP: Operand = Operand {
    kind: OperandKind::Address,
    bytes: 1,
};
const ABS: Operand = Operand {
    kind: OperandKind::Address,
    bytes: 2,
};
const REL8: Operand = Operand {
    kind: OperandKind::RelativePc,
    bytes: 1,
};
const REL16: Operand = Operand {
    kind: OperandKind::RelativePc,
    bytes: 2,
};
const NONE: &[Operand] = &[];
const ONE_IMM8: &[Operand] = &[IMM8];
const ONE_IMM16: &[Operand] = &[IMM16];
const ONE_DP: &[Operand] = &[DP];
const ONE_ABS: &[Operand] = &[ABS];
const ONE_REL8: &[Operand] = &[REL8];
const ONE_REL16: &[Operand] = &[REL16];

pub const SET: InstructionSet = InstructionSet {
    cpu: "CSG 65CE02 (extension)",
    endianness: Endianness::Little,
    instructions: &INSTRUCTIONS,
};

pub const CSG4502_SET: InstructionSet = InstructionSet {
    cpu: "CSG 4502/4510 (extension)",
    endianness: Endianness::Little,
    instructions: &CSG4502_INSTRUCTIONS,
};

const fn form(
    opcode: &'static [u8],
    mode: &'static str,
    operands: &'static [Operand],
    cycles: u8,
    flags: &'static str,
) -> Form {
    Form {
        opcode,
        mode,
        operands,
        suffix: &[],
        cycles: Cycles::fixed(cycles),
        flags,
        undocumented: false,
    }
}

macro_rules! inst {
    ($m:literal, $s:literal, [ $($f:expr),* $(,)? ]) => {
        Instruction { mnemonic: $m, summary: $s, forms: &[ $($f),* ] }
    };
}

// `AUG`, `MAP` and `EOM`. Their cycle count of 2 is a placeholder.
macro_rules! implied {
    ($m:literal, $op:literal) => {
        inst!(
            $m,
            "65CE02 operation",
            [form(&[$op], "implied", NONE, 2, "")]
        )
    };
}

const EMPTY: Instruction = Instruction {
    mnemonic: "",
    summary: "",
    forms: &[],
};

pub(crate) const fn join<const A: usize, const B: usize, const N: usize>(
    a: [Instruction; A],
    b: [Instruction; B],
) -> [Instruction; N] {
    assert!(N == A + B);
    let mut out = [EMPTY; N];
    let mut i = 0;
    while i < A {
        out[i] = a[i];
        i += 1;
    }
    let mut j = 0;
    while j < B {
        out[A + j] = b[j];
        j += 1;
    }
    out
}

// The first twelve plain-CMOS entries are compatible. The following eight
// `(indirect)` accumulator entries are intentionally displaced by `(zp),z`.
const CMOS_COMPATIBLE: [Instruction; 12] = [
    crate::mos65c02::CMOS_INSTRUCTIONS[0],
    crate::mos65c02::CMOS_INSTRUCTIONS[1],
    crate::mos65c02::CMOS_INSTRUCTIONS[2],
    crate::mos65c02::CMOS_INSTRUCTIONS[3],
    crate::mos65c02::CMOS_INSTRUCTIONS[4],
    crate::mos65c02::CMOS_INSTRUCTIONS[5],
    crate::mos65c02::CMOS_INSTRUCTIONS[6],
    crate::mos65c02::CMOS_INSTRUCTIONS[7],
    crate::mos65c02::CMOS_INSTRUCTIONS[8],
    crate::mos65c02::CMOS_INSTRUCTIONS[9],
    crate::mos65c02::CMOS_INSTRUCTIONS[10],
    crate::mos65c02::CMOS_INSTRUCTIONS[11],
];

// Every form the 65CE02 adds to the 65C02, in order of each entry's lowest
// opcode; the forms within an entry run in opcode order too.
//
// Cycle counts and flags are the specification's. It gives one count for each
// form and no extra cycle for a taken branch or a page crossing. `ROW`'s row
// is suspect: it calls the absolute form two bytes long and gives it 6 cycles,
// where the matching `ASW` has three bytes and 7.
//
// The specification gives a branch one mnemonic for both offset sizes. The
// crate writes the 16-bit ones with an `L`, as its tests look them up. `BRU`
// is the specification's name for the 65C02's `BRA`, so `$80` and `$83` each
// have both spellings.
#[rustfmt::skip]
const CE_ADDITIONS: [Instruction; 45] = [
    inst!("CLE", "Clear the stack-extend-disable flag", [form(&[0x02], "implied", NONE, 2, "E")]),
    inst!("SEE", "Set the stack-extend-disable flag", [form(&[0x03], "implied", NONE, 2, "E")]),
    inst!("TSY", "Copy the stack pointer's high byte to Y", [form(&[0x0B], "implied", NONE, 1, "NZ")]),
    inst!("ORA", "OR accumulator", [form(&[0x12], "(indirect),z", ONE_DP, 5, "NZ")]),
    inst!("LBPL", "Long branch if plus", [form(&[0x13], "relative16", ONE_REL16, 3, "")]),
    inst!("INZ", "Increment Z", [form(&[0x1B], "implied", NONE, 1, "NZ")]),
    inst!("JSR", "Jump to subroutine", [
        form(&[0x22], "indirect", ONE_ABS, 7, ""),
        form(&[0x23], "(absolute,x)", ONE_ABS, 7, ""),
    ]),
    inst!("TYS", "Copy Y to the stack pointer's high byte", [form(&[0x2B], "implied", NONE, 1, "")]),
    inst!("AND", "AND accumulator", [form(&[0x32], "(indirect),z", ONE_DP, 5, "NZ")]),
    inst!("LBMI", "Long branch if minus", [form(&[0x33], "relative16", ONE_REL16, 3, "")]),
    inst!("DEZ", "Decrement Z", [form(&[0x3B], "implied", NONE, 1, "NZ")]),
    inst!("NEG", "Negate accumulator", [form(&[0x42], "implied", NONE, 2, "NZ")]),
    inst!("ASR", "Arithmetic shift right", [
        form(&[0x43], "accumulator", NONE, 2, "NZC"),
        form(&[0x44], "zeropage", ONE_DP, 4, "NZC"),
        form(&[0x54], "zeropage,x", ONE_DP, 4, "NZC"),
    ]),
    inst!("TAZ", "Copy accumulator to Z", [form(&[0x4B], "implied", NONE, 1, "NZ")]),
    inst!("EOR", "Exclusive-OR accumulator", [form(&[0x52], "(indirect),z", ONE_DP, 5, "NZ")]),
    inst!("LBVC", "Long branch if overflow clear", [form(&[0x53], "relative16", ONE_REL16, 3, "")]),
    inst!("TAB", "Copy accumulator to the base-page register", [form(&[0x5B], "implied", NONE, 1, "")]),
    inst!("RTN", "Return from subroutine and drop stacked bytes", [form(&[0x62], "immediate", ONE_IMM8, 7, "")]),
    inst!("BSR", "Branch to subroutine", [form(&[0x63], "relative16", ONE_REL16, 5, "")]),
    inst!("TZA", "Copy Z to accumulator", [form(&[0x6B], "implied", NONE, 1, "NZ")]),
    inst!("ADC", "Add with carry", [form(&[0x72], "(indirect),z", ONE_DP, 5, "NZCV")]),
    inst!("LBVS", "Long branch if overflow set", [form(&[0x73], "relative16", ONE_REL16, 3, "")]),
    inst!("TBA", "Copy the base-page register to accumulator", [form(&[0x7B], "implied", NONE, 1, "NZ")]),
    inst!("BRU", "Branch always", [form(&[0x80], "relative", ONE_REL8, 2, "")]),
    inst!("STA", "Store accumulator", [
        form(&[0x82], "(stack-indirect),y", ONE_DP, 6, ""),
        form(&[0x92], "(indirect),z", ONE_DP, 5, ""),
    ]),
    inst!("LBRA", "Long branch always", [form(&[0x83], "relative16", ONE_REL16, 3, "")]),
    inst!("LBRU", "Long branch always", [form(&[0x83], "relative16", ONE_REL16, 3, "")]),
    inst!("STY", "Store Y", [form(&[0x8B], "absolute,x", ONE_ABS, 4, "")]),
    inst!("LBCC", "Long branch if carry clear", [form(&[0x93], "relative16", ONE_REL16, 3, "")]),
    inst!("STX", "Store X", [form(&[0x9B], "absolute,y", ONE_ABS, 4, "")]),
    inst!("LDZ", "Load Z", [
        form(&[0xA3], "immediate", ONE_IMM8, 2, "NZ"),
        form(&[0xAB], "absolute", ONE_ABS, 4, "NZ"),
        form(&[0xBB], "absolute,x", ONE_ABS, 4, "NZ"),
    ]),
    inst!("LDA", "Load accumulator", [
        form(&[0xB2], "(indirect),z", ONE_DP, 5, "NZ"),
        form(&[0xE2], "(stack-indirect),y", ONE_DP, 6, "NZ"),
    ]),
    inst!("LBCS", "Long branch if carry set", [form(&[0xB3], "relative16", ONE_REL16, 3, "")]),
    inst!("CPZ", "Compare Z", [
        form(&[0xC2], "immediate", ONE_IMM8, 2, "NZC"),
        form(&[0xD4], "zeropage", ONE_DP, 3, "NZC"),
        form(&[0xDC], "absolute", ONE_ABS, 4, "NZC"),
    ]),
    inst!("DEW", "Decrement a base-page word", [form(&[0xC3], "zeropage", ONE_DP, 6, "NZ")]),
    inst!("ASW", "Shift a word left", [form(&[0xCB], "absolute", ONE_ABS, 7, "NZC")]),
    inst!("CMP", "Compare accumulator", [form(&[0xD2], "(indirect),z", ONE_DP, 5, "NZC")]),
    inst!("LBNE", "Long branch if not equal", [form(&[0xD3], "relative16", ONE_REL16, 3, "")]),
    inst!("PHZ", "Push Z", [form(&[0xDB], "implied", NONE, 3, "")]),
    inst!("INW", "Increment a base-page word", [form(&[0xE3], "zeropage", ONE_DP, 6, "NZ")]),
    inst!("ROW", "Rotate a word left through carry", [form(&[0xEB], "absolute", ONE_ABS, 6, "NZC")]),
    inst!("SBC", "Subtract with carry", [form(&[0xF2], "(indirect),z", ONE_DP, 5, "NZCV")]),
    inst!("LBEQ", "Long branch if equal", [form(&[0xF3], "relative16", ONE_REL16, 3, "")]),
    inst!("PHW", "Push a word", [
        form(&[0xF4], "immediate16", ONE_IMM16, 5, ""),
        form(&[0xFC], "absolute", ONE_ABS, 7, ""),
    ]),
    inst!("PLZ", "Pull Z", [form(&[0xFB], "implied", NONE, 3, "NZ")]),
];

const COMMON_AND_BITS: [Instruction; 44] =
    join(CMOS_COMPATIBLE, crate::mos65c02::ROCKWELL_ADDITIONS);
const CE_CORE: [Instruction; 89] = join(COMMON_AND_BITS, CE_ADDITIONS);
const AUG: [Instruction; 1] = [implied!("AUG", 0x5C)];
const INSTRUCTIONS: [Instruction; 90] = join(CE_CORE, AUG);

const CSG4502_ADDITIONS: [Instruction; 2] = [implied!("MAP", 0x5C), implied!("EOM", 0xEA)];
pub(crate) const CSG4502_INSTRUCTIONS: [Instruction; 91] = join(CE_CORE, CSG4502_ADDITIONS);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_keep_the_65ce02_and_4502_boundary() {
        assert_eq!(
            SET.find_form("LDA", "(indirect),z")
                .expect("LDA (zp),z")
                .opcode,
            &[0xB2]
        );
        assert!(SET.find_form("LDA", "(indirect)").is_none());
        assert_eq!(
            SET.find_form("PHW", "immediate16")
                .expect("PHW immediate")
                .opcode,
            &[0xF4]
        );
        assert_eq!(
            SET.find_form("LBRA", "relative16").expect("LBRA").opcode,
            &[0x83]
        );
        assert!(SET.has_mnemonic("AUG"));
        assert!(!SET.has_mnemonic("MAP"));
        assert!(!CSG4502_SET.has_mnemonic("AUG"));
        assert_eq!(
            CSG4502_SET.find_form("MAP", "implied").expect("MAP").opcode,
            &[0x5C]
        );
        assert_eq!(
            CSG4502_SET.find_form("EOM", "implied").expect("EOM").opcode,
            &[0xEA]
        );
    }

    #[test]
    fn additions_run_in_order_of_lowest_opcode() {
        let lowest: Vec<u8> = CE_ADDITIONS
            .iter()
            .map(|insn| insn.forms[0].opcode[0])
            .collect();
        assert!(lowest.is_sorted());
        for insn in &CE_ADDITIONS {
            assert!(
                insn.forms.is_sorted_by_key(|form| form.opcode),
                "{}",
                insn.mnemonic
            );
        }
    }

    /// The 65CE02 leaves no opcode undefined, and only the unconditional
    /// branches have two names.
    #[test]
    fn every_opcode_has_one_instruction() {
        let mut names = vec![Vec::new(); 256];
        for insn in crate::mos6502::SET.instructions.iter().chain(&INSTRUCTIONS) {
            for form in insn.forms {
                names[usize::from(form.opcode[0])].push(insn.mnemonic);
            }
        }
        for (opcode, names) in names.iter().enumerate() {
            match opcode {
                0x80 => assert_eq!(names, &["BRA", "BRU"]),
                0x83 => assert_eq!(names, &["LBRA", "LBRU"]),
                _ => assert_eq!(names.len(), 1, "${opcode:02X}: {names:?}"),
            }
        }
    }
}
