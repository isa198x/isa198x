//! 68000 condition-code effects, by mnemonic and operands.
//!
//! Source: Motorola, *M68000 Family Programmer's Reference Manual*, the
//! "Condition Codes" section of each instruction in sections 4 and 6, with
//! Table 3-18 (p. 3-18) and the conditional tests of Table 3-19 (p. 3-19).
//! Distilled in `reference/by-topic/cpu-68000/`. Each row cites its page.
//!
//! Masks use the condition code register's bits (p. 1-3): X, N, Z, V and C
//! in bits 4 to 0.
//!
//! The manual covers the whole family, so two of its words need reading for
//! the 68000:
//!
//! - `ASR` shares a page with `ASL`, whose V is "set if the most significant
//!   bit is changed at any time during the shift". A right shift keeps that
//!   bit, so V is always cleared, as Table 3-18 gives it.
//! - `MULS` and `MULU` set V on overflow. Only the 32-bit forms of later
//!   CPUs can overflow; a 16-by-16-bit product always fits, so on the 68000
//!   V is always cleared.

use super::timing::{Ea, Operand};

/// Carry.
pub const C: u8 = 0x01;
/// Overflow.
pub const V: u8 = 0x02;
/// Zero.
pub const Z: u8 = 0x04;
/// Negative.
pub const N: u8 = 0x08;
/// Extend.
pub const X: u8 = 0x10;
/// Every flag.
pub const ALL: u8 = X | N | Z | V | C;

/// The flags a condition's test reads (Table 3-19), from its 4-bit code: a
/// code and its negation read the same flags.
///
/// ```
/// use isa198x::m68k::status::{N, V, Z, condition_reads};
/// // GT, code 1110: N AND V AND NOT Z, or NOT N AND NOT V AND NOT Z.
/// assert_eq!(condition_reads(0b1110), N | V | Z);
/// ```
#[must_use]
pub const fn condition_reads(cc: u8) -> u8 {
    match (cc & 0xF) >> 1 {
        // HI, LS.
        1 => C | Z,
        // CC, CS.
        2 => C,
        // NE, EQ.
        3 => Z,
        // VC, VS.
        4 => V,
        // PL, MI.
        5 => N,
        // GE, LT.
        6 => N | V,
        // GT, LE.
        7 => N | V | Z,
        // T, F.
        _ => 0,
    }
}

/// The 4-bit code of a condition suffix, as `Bcc`, `DBcc` and `Scc` spell it.
fn condition_code(suffix: &str) -> Option<u8> {
    Some(match suffix {
        "T" => 0,
        "F" | "RA" => 1,
        "HI" => 2,
        "LS" => 3,
        "CC" => 4,
        "CS" => 5,
        "NE" => 6,
        "EQ" => 7,
        "VC" => 8,
        "VS" => 9,
        "PL" => 10,
        "MI" => 11,
        "GE" => 12,
        "LT" => 13,
        "GT" => 14,
        "LE" => 15,
        _ => return None,
    })
}

/// What an instruction does to the condition codes. The output masks are
/// disjoint, and a flag in none of them keeps its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusEffects {
    /// Flags the instruction uses: X as a carry or rotate input, Z where it
    /// is only ever cleared, a condition's flags, and flags it stores. A
    /// trap stores the status register on the stack, so a flag the
    /// instruction leaves alone before it traps is read: every flag for
    /// `TRAP`, `ILLEGAL` and `TRAPV`, and X for `CHK`, `DIVS` and `DIVU`.
    pub read: u8,
    /// Flags set from the result, or loaded from memory, the stack or an
    /// operand.
    pub calculated: u8,
    /// Flags always cleared.
    pub cleared: u8,
    /// Flags always set.
    pub set: u8,
    /// Flags the manual says are undefined afterwards.
    pub undefined: u8,
}

impl StatusEffects {
    const NONE: Self = Self::new(0, 0, 0, 0, 0);

    const fn new(read: u8, calculated: u8, cleared: u8, set: u8, undefined: u8) -> Self {
        Self {
            read,
            calculated,
            cleared,
            set,
            undefined,
        }
    }

    /// Every flag that may change.
    #[must_use]
    pub const fn written(self) -> u8 {
        self.calculated | self.cleared | self.set | self.undefined
    }

    /// Every flag that keeps its incoming value.
    #[must_use]
    pub const fn preserved(self) -> u8 {
        ALL & !self.written()
    }
}

/// One instruction's effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Row {
    /// The manual's name for the instruction, such as `"ADDQ"` or
    /// `"MOVE to CCR"`.
    pub name: &'static str,
    pub effects: StatusEffects,
    /// Whether it tests a condition, whose flags it also reads.
    pub condition: bool,
    /// The manual's page for its condition codes.
    pub page: &'static str,
}

const fn row(
    page: &'static str,
    name: &'static str,
    effects: StatusEffects,
    condition: bool,
) -> Row {
    Row {
        name,
        effects,
        condition,
        page,
    }
}

const fn fx(read: u8, calculated: u8, cleared: u8, set: u8, undefined: u8) -> StatusEffects {
    StatusEffects::new(read, calculated, cleared, set, undefined)
}

/// Arithmetic: every flag from the result.
const ARITH: StatusEffects = fx(0, ALL, 0, 0, 0);
/// Extended arithmetic: X in, Z only ever cleared.
const EXTENDED: StatusEffects = fx(X | Z, ALL, 0, 0, 0);
/// Decimal: as extended, with N and V undefined.
const DECIMAL: StatusEffects = fx(X | Z, X | Z | C, 0, 0, N | V);
/// Logical and moves: N and Z from the result, V and C cleared.
const LOGICAL: StatusEffects = fx(0, N | Z, V | C, 0, 0);
/// Comparisons: every flag but X.
const COMPARE: StatusEffects = fx(0, N | Z | V | C, 0, 0, 0);
/// Bit tests: Z from the bit.
const BIT: StatusEffects = fx(0, Z, 0, 0, 0);
/// Loaded whole, from the stack or an operand.
const LOADED: StatusEffects = fx(0, ALL, 0, 0, 0);
/// An immediate `AND`, `OR` or `EOR` into the flags, its value unknown.
const IMMEDIATE: StatusEffects = fx(ALL, ALL, 0, 0, 0);

/// Every 68000 instruction in sections 4 and 6.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    row("4-2", "ABCD", DECIMAL, false),
    row("4-4", "ADD", ARITH, false),
    row("4-7", "ADDA", StatusEffects::NONE, false),
    row("4-9", "ADDI", ARITH, false),
    row("4-11", "ADDQ", ARITH, false),
    row("4-13", "ADDX", EXTENDED, false),
    row("4-15", "AND", LOGICAL, false),
    row("4-18", "ANDI", LOGICAL, false),
    row("4-20", "ANDI to CCR", IMMEDIATE, false),
    row("4-22", "ASL", ARITH, false),
    row("4-22", "ASR", fx(0, X | N | Z | C, V, 0, 0), false),
    row("4-25", "Bcc", StatusEffects::NONE, true),
    row("4-27", "BCHG", BIT, false),
    row("4-30", "BCLR", BIT, false),
    row("4-55", "BRA", StatusEffects::NONE, false),
    row("4-56", "BSET", BIT, false),
    row("4-59", "BSR", StatusEffects::NONE, false),
    row("4-61", "BTST", BIT, false),
    row("4-69", "CHK", fx(X, N, 0, 0, Z | V | C), false),
    row("4-73", "CLR", fx(0, 0, N | V | C, Z, 0), false),
    row("4-75", "CMP", COMPARE, false),
    row("4-77", "CMPA", COMPARE, false),
    row("4-79", "CMPI", COMPARE, false),
    row("4-81", "CMPM", COMPARE, false),
    row("4-90", "DBcc", StatusEffects::NONE, true),
    row("4-92", "DIVS", fx(X, N | Z | V, C, 0, 0), false),
    row("4-96", "DIVU", fx(X, N | Z | V, C, 0, 0), false),
    row("4-100", "EOR", LOGICAL, false),
    row("4-102", "EORI", LOGICAL, false),
    row("4-104", "EORI to CCR", IMMEDIATE, false),
    row("4-105", "EXG", StatusEffects::NONE, false),
    row("4-106", "EXT", LOGICAL, false),
    row("4-107", "ILLEGAL", fx(ALL, 0, 0, 0, 0), false),
    row("4-108", "JMP", StatusEffects::NONE, false),
    row("4-109", "JSR", StatusEffects::NONE, false),
    row("4-110", "LEA", StatusEffects::NONE, false),
    row("4-111", "LINK", StatusEffects::NONE, false),
    row("4-114", "LSL", fx(0, X | N | Z | C, V, 0, 0), false),
    row("4-114", "LSR", fx(0, X | N | Z | C, V, 0, 0), false),
    row("4-116", "MOVE", LOGICAL, false),
    row("4-119", "MOVEA", StatusEffects::NONE, false),
    row("4-123", "MOVE to CCR", LOADED, false),
    row("4-125", "MOVE from SR", fx(ALL, 0, 0, 0, 0), false),
    row("4-129", "MOVEM", StatusEffects::NONE, false),
    row("4-133", "MOVEP", StatusEffects::NONE, false),
    row("4-134", "MOVEQ", LOGICAL, false),
    row("4-135", "MULS", LOGICAL, false),
    row("4-138", "MULU", LOGICAL, false),
    row("4-141", "NBCD", DECIMAL, false),
    row("4-143", "NEG", ARITH, false),
    row("4-145", "NEGX", EXTENDED, false),
    row("4-147", "NOP", StatusEffects::NONE, false),
    row("4-148", "NOT", LOGICAL, false),
    row("4-150", "OR", LOGICAL, false),
    row("4-153", "ORI", LOGICAL, false),
    row("4-155", "ORI to CCR", IMMEDIATE, false),
    row("4-159", "PEA", StatusEffects::NONE, false),
    row("4-161", "ROL", fx(0, N | Z | C, V, 0, 0), false),
    row("4-161", "ROR", fx(0, N | Z | C, V, 0, 0), false),
    row("4-164", "ROXL", fx(X, X | N | Z | C, V, 0, 0), false),
    row("4-164", "ROXR", fx(X, X | N | Z | C, V, 0, 0), false),
    row("4-168", "RTR", LOADED, false),
    row("4-169", "RTS", StatusEffects::NONE, false),
    row("4-170", "SBCD", DECIMAL, false),
    row("4-172", "Scc", StatusEffects::NONE, true),
    row("4-174", "SUB", ARITH, false),
    row("4-177", "SUBA", StatusEffects::NONE, false),
    row("4-179", "SUBI", ARITH, false),
    row("4-181", "SUBQ", ARITH, false),
    row("4-183", "SUBX", EXTENDED, false),
    row("4-185", "SWAP", LOGICAL, false),
    row("4-186", "TAS", LOGICAL, false),
    row("4-188", "TRAP", fx(ALL, 0, 0, 0, 0), false),
    row("4-191", "TRAPV", fx(ALL, 0, 0, 0, 0), false),
    row("4-192", "TST", LOGICAL, false),
    row("4-194", "UNLK", StatusEffects::NONE, false),
    row("6-2", "ANDI to SR", IMMEDIATE, false),
    row("6-10", "EORI to SR", IMMEDIATE, false),
    row("6-19", "MOVE to SR", LOADED, false),
    row("6-21", "MOVE USP", StatusEffects::NONE, false),
    row("6-27", "ORI to SR", IMMEDIATE, false),
    row("6-83", "RESET", StatusEffects::NONE, false),
    row("6-84", "RTE", LOADED, false),
    row("6-85", "STOP", LOADED, false),
];

/// The row a mnemonic (upper case, as in [`super::SET`]) and its operands
/// select, with the condition's code when it tests one.
fn select<'a>(mnemonic: &'a str, operands: &[Operand]) -> Option<(&'a str, Option<u8>)> {
    use Operand as O;
    let to_an = matches!(operands.last(), Some(O::Ea(Ea::AddressRegister)));
    let name = match (mnemonic, operands) {
        ("ADD" | "ADDQ", _) if to_an => "ADDA",
        ("SUB" | "SUBQ", _) if to_an => "SUBA",
        ("CMP", _) if to_an => "CMPA",
        ("MOVE", [_, O::Ccr]) => "MOVE to CCR",
        ("MOVE", [_, O::Sr]) => "MOVE to SR",
        ("MOVE", [O::Sr, _]) => "MOVE from SR",
        ("MOVE", [O::Usp, _] | [_, O::Usp]) => "MOVE USP",
        ("MOVE", [_, O::Ea(Ea::AddressRegister)]) => "MOVEA",
        ("ANDI", [_, O::Ccr]) => "ANDI to CCR",
        ("ANDI", [_, O::Sr]) => "ANDI to SR",
        ("EORI", [_, O::Ccr]) => "EORI to CCR",
        ("EORI", [_, O::Sr]) => "EORI to SR",
        ("ORI", [_, O::Ccr]) => "ORI to CCR",
        ("ORI", [_, O::Sr]) => "ORI to SR",
        ("BRA" | "BSR", _) => mnemonic,
        (m, _) => {
            for (prefix, name) in [("DB", "DBcc"), ("B", "Bcc"), ("S", "Scc")] {
                if let Some(cc) = m.strip_prefix(prefix).and_then(condition_code) {
                    return Some((name, Some(cc)));
                }
            }
            m
        }
    };
    Some((name, None))
}

/// The condition-code effects of `mnemonic` (upper case, as in
/// [`super::SET`]) with its operands in source order, shaped as for
/// [`super::timing::timing`]. A conditional instruction also reads its
/// condition's flags.
///
/// `ANDI`, `ORI` and `EORI` into `CCR` or `SR` depend on their immediate:
/// without it, every flag may be read and changed. [`immediate_effects`]
/// gives the exact effect of a known value.
///
/// ```
/// use isa198x::m68k::status::{self, status_effects};
/// use isa198x::m68k::timing::{Ea, Operand};
/// let dn = Operand::Ea(Ea::DataRegister);
/// let an = Operand::Ea(Ea::AddressRegister);
/// // ADDX reads X and keeps Z only if the result is zero.
/// let addx = status_effects("ADDX", &[dn, dn]).expect("documented");
/// assert_eq!(addx.read, status::X | status::Z);
/// // ADDQ into an address register leaves the flags alone.
/// let addq = status_effects("ADDQ", &[Operand::Quick(1), an]).expect("documented");
/// assert_eq!(addq.written(), 0);
/// // BHI reads C and Z.
/// let bhi = status_effects("BHI", &[Operand::Branch { word: false }]).expect("documented");
/// assert_eq!(bhi.read, status::C | status::Z);
/// ```
#[must_use]
pub fn status_effects(mnemonic: &str, operands: &[Operand]) -> Option<StatusEffects> {
    let (name, cc) = select(mnemonic, operands)?;
    let row = ROWS.iter().find(|r| r.name == name)?;
    let mut effects = row.effects;
    if let Some(cc) = cc {
        effects.read |= condition_reads(cc);
    }
    Some(effects)
}

/// `ANDI`, `ORI` or `EORI` into `CCR` or `SR` (pp. 4-20, 4-155, 4-104, 6-2,
/// 6-27, 6-10) with immediate `data`, whose low five bits line up with the
/// flags: `ANDI` clears each flag whose bit is zero, `ORI` sets each flag
/// whose bit is one, and `EORI` inverts each flag whose bit is one.
///
/// ```
/// use isa198x::m68k::status::{self, immediate_effects};
/// // ANDI #$FE,CCR clears C.
/// assert_eq!(immediate_effects("ANDI", 0xFE).expect("documented").cleared, status::C);
/// ```
#[must_use]
pub fn immediate_effects(mnemonic: &str, data: u16) -> Option<StatusEffects> {
    let bits = (data & 0x1F) as u8;
    Some(match mnemonic {
        "ANDI" => fx(0, 0, ALL & !bits, 0, 0),
        "ORI" => fx(0, 0, 0, bits, 0),
        "EORI" => fx(bits, bits, 0, 0, 0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_are_disjoint_and_within_the_ccr() {
        for row in ROWS {
            let e = row.effects;
            let outputs = [e.calculated, e.cleared, e.set, e.undefined];
            for (i, a) in outputs.iter().enumerate() {
                for b in &outputs[i + 1..] {
                    assert_eq!(a & b, 0, "{}", row.name);
                }
            }
            assert_eq!((e.read | e.written()) & !ALL, 0, "{}", row.name);
        }
    }

    #[test]
    fn every_name_is_listed_once() {
        for (i, row) in ROWS.iter().enumerate() {
            assert!(
                ROWS[i + 1..].iter().all(|r| r.name != row.name),
                "{}",
                row.name
            );
        }
    }

    /// Table 3-19: each condition and its negation read the same flags.
    #[test]
    fn conditions_read_table_3_19() {
        let expected = [
            0,
            0,
            C | Z,
            C | Z,
            C,
            C,
            Z,
            Z,
            V,
            V,
            N,
            N,
            N | V,
            N | V,
            N | V | Z,
            N | V | Z,
        ];
        for (cc, flags) in expected.iter().enumerate() {
            assert_eq!(condition_reads(cc as u8), *flags, "{cc:04b}");
        }
    }

    #[test]
    fn operands_select_the_row() {
        use Operand as O;
        let dn = O::Ea(Ea::DataRegister);
        let an = O::Ea(Ea::AddressRegister);
        let imm = O::Ea(Ea::Immediate);
        let of = |m: &str, ops: &[Operand]| status_effects(m, ops).expect(m);
        assert_eq!(of("ADD", &[dn, an]), StatusEffects::NONE);
        assert_eq!(of("SUBQ", &[O::Quick(2), an]), StatusEffects::NONE);
        assert_eq!(of("CMP", &[dn, an]), COMPARE);
        assert_eq!(of("ADD", &[dn, dn]), ARITH);
        assert_eq!(of("MOVE", &[dn, O::Ccr]), LOADED);
        assert_eq!(of("MOVE", &[O::Sr, dn]).read, ALL);
        assert_eq!(of("MOVE", &[an, O::Usp]), StatusEffects::NONE);
        assert_eq!(of("ANDI", &[imm, O::Sr]), IMMEDIATE);
        assert_eq!(of("ANDI", &[imm, dn]), LOGICAL);
        assert_eq!(of("DBRA", &[dn, O::Displacement]).read, 0);
        assert_eq!(of("DBGE", &[dn, O::Displacement]).read, N | V);
        assert_eq!(of("SCS", &[dn]).read, C);
        assert_eq!(of("BSR", &[O::Branch { word: true }]), StatusEffects::NONE);
        assert_eq!(status_effects("NOPE", &[]), None);
    }

    #[test]
    fn immediates_into_the_flags() {
        assert_eq!(
            immediate_effects("ORI", 0x0711),
            Some(fx(0, 0, 0, X | C, 0))
        );
        assert_eq!(immediate_effects("EORI", 0x0004), Some(fx(Z, Z, 0, 0, 0)));
        assert_eq!(immediate_effects("ANDI", 0xFFFF), Some(StatusEffects::NONE));
        assert_eq!(immediate_effects("ADDI", 0), None);
    }
}
