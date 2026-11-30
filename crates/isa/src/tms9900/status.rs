//! TMS9900 status-register effects, resolved from a whole instruction word.
//!
//! Source: Texas Instruments, *TMS 9900 Microprocessor Data Manual* (May 1976),
//! the "Status Bits Affected" column of each instruction table in section 3.5,
//! and the jump conditions in section 3.5.7. Section 3.4 lists the same facts
//! by bit, and the tests check the two agree. Distilled in
//! `reference/by-topic/cpu-tms9900/`.
//!
//! Masks use the status register's hardware bit order. TI numbers bits from
//! the most significant end, so ST0 is `0x8000` and ST15 is `0x0001`. Bits 7–11
//! are unused and read as 0.

use super::{Class, decode};

/// ST0, logical greater than.
pub const LGT: u16 = 0x8000;
/// ST1, arithmetic greater than.
pub const AGT: u16 = 0x4000;
/// ST2, equal.
pub const EQ: u16 = 0x2000;
/// ST3, carry.
pub const C: u16 = 0x1000;
/// ST4, overflow.
pub const OV: u16 = 0x0800;
/// ST5, odd parity.
pub const OP: u16 = 0x0400;
/// ST6, set by `XOP`.
pub const X: u16 = 0x0200;
/// ST12–ST15, the interrupt mask.
pub const INTERRUPT_MASK: u16 = 0x000F;
/// Every implemented status bit.
pub const ALL: u16 = LGT | AGT | EQ | C | OV | OP | X | INTERRUPT_MASK;

/// What an instruction does to the status register. The output masks are
/// disjoint, and a bit in none of them keeps its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusEffects {
    /// Bits the instruction consumes: the bits a jump tests, or the whole
    /// register when an instruction stores or saves it.
    pub read: u16,
    /// Bits set from the operation's data or result, or loaded from memory or
    /// an immediate operand.
    pub calculated: u16,
    /// Bits always cleared to 0.
    pub cleared: u16,
    /// Bits always set to 1.
    pub set: u16,
}

impl StatusEffects {
    const NONE: Self = Self::new(0, 0, 0, 0);

    const fn new(read: u16, calculated: u16, cleared: u16, set: u16) -> Self {
        Self {
            read,
            calculated,
            cleared,
            set,
        }
    }

    const fn calculated(bits: u16) -> Self {
        Self::new(0, bits, 0, 0)
    }

    const fn read(bits: u16) -> Self {
        Self::new(bits, 0, 0, 0)
    }

    /// Every bit that may change.
    #[must_use]
    pub const fn written(self) -> u16 {
        self.calculated | self.cleared | self.set
    }

    /// Every implemented bit that keeps its incoming value.
    #[must_use]
    pub const fn preserved(self) -> u16 {
        ALL & !self.written()
    }
}

/// The status effects of an instruction word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// The effects are fixed by the word.
    Known(StatusEffects),
    /// `X`: the status bits change as the executed instruction changes them.
    OfExecutedInstruction,
}

const ST0_2: u16 = LGT | AGT | EQ;
const ST0_3: u16 = ST0_2 | C;
const ST0_4: u16 = ST0_3 | OV;
const ST0_5: u16 = ST0_4 | OP;

/// The documented status effects of `word`, or `None` for a word the spec
/// cannot decode.
///
/// `XOP` sets ST6 and saves the old status in the new workspace. The manual
/// does not say which happens first, so this records both without ordering
/// them. `LDCR` and `STCR` affect ST5 only for counts 1 to 8.
///
/// ```
/// use isa198x::tms9900::status::{self, Status, status_effects};
/// // A R1,R2 sets ST0 to ST4 from its result.
/// let Some(Status::Known(add)) = status_effects(0xA081) else { panic!() };
/// assert_eq!(add.calculated, status::LGT | status::AGT | status::EQ | status::C | status::OV);
/// // JGT tests ST1 and changes nothing.
/// let Some(Status::Known(jgt)) = status_effects(0x1500) else { panic!() };
/// assert_eq!((jgt.read, jgt.written()), (status::AGT, 0));
/// ```
#[must_use]
pub fn status_effects(word: u16) -> Option<Status> {
    let insn = decode(word)?;
    let calc = StatusEffects::calculated;
    let effects = match insn.mnemonic {
        "A" | "S" => calc(ST0_4),
        "AB" | "SB" => calc(ST0_5),
        "C" | "SOC" | "SZC" | "MOV" => calc(ST0_2),
        "CB" | "SOCB" | "SZCB" | "MOVB" => calc(ST0_2 | OP),
        "COC" | "CZC" | "TB" => calc(EQ),
        "XOR" | "INV" | "ANDI" | "CI" | "LI" | "ORI" => calc(ST0_2),
        "DIV" => calc(OV),
        "NEG" | "ABS" | "INC" | "INCT" | "DEC" | "DECT" | "AI" | "SLA" => calc(ST0_4),
        "SRA" | "SRC" | "SRL" => calc(ST0_3),
        "LDCR" | "STCR" => match (word >> 6) & 0xF {
            1..=8 => calc(ST0_2 | OP),
            _ => calc(ST0_2),
        },
        "XOP" => StatusEffects::new(ALL, 0, 0, X),
        "BLWP" | "STST" => StatusEffects::read(ALL),
        "RTWP" => calc(ALL),
        "LIMI" => calc(INTERRUPT_MASK),
        "RSET" => StatusEffects::new(0, 0, INTERRUPT_MASK, 0),
        "X" => return Some(Status::OfExecutedInstruction),
        "MPY" | "B" | "BL" | "CLR" | "SETO" | "SWPB" | "SBO" | "SBZ" | "LWPI" | "STWP" | "IDLE"
        | "CKOF" | "CKON" | "LREX" | "JMP" => StatusEffects::NONE,
        "JEQ" | "JNE" => StatusEffects::read(EQ),
        "JGT" => StatusEffects::read(AGT),
        "JLT" => StatusEffects::read(AGT | EQ),
        "JH" | "JHE" | "JL" | "JLE" => StatusEffects::read(LGT | EQ),
        "JOC" | "JNC" => StatusEffects::read(C),
        "JNO" => StatusEffects::read(OV),
        "JOP" => StatusEffects::read(OP),
        _ => return None,
    };
    debug_assert!(insn.class != Class::Jump || effects.written() == 0);
    Some(Status::Known(effects))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tms9900::{INSTRUCTIONS, lookup};

    fn known(word: u16) -> StatusEffects {
        match status_effects(word) {
            Some(Status::Known(e)) => e,
            other => panic!("{word:04X}: {other:?}"),
        }
    }

    /// The word with a mnemonic's base opcode and, for the CRU group, a count.
    fn word(mnemonic: &str, count: u16) -> u16 {
        lookup(mnemonic).expect(mnemonic).base | count << 6
    }

    #[test]
    fn every_instruction_has_status_effects() {
        for insn in INSTRUCTIONS {
            assert!(status_effects(insn.base).is_some(), "{}", insn.mnemonic);
        }
    }

    #[test]
    fn masks_are_disjoint_and_implemented() {
        for word in 0..=u16::MAX {
            let Some(Status::Known(e)) = status_effects(word) else {
                continue;
            };
            assert_eq!(e.calculated & e.cleared, 0, "{word:04X}");
            assert_eq!(e.calculated & e.set, 0, "{word:04X}");
            assert_eq!(e.cleared & e.set, 0, "{word:04X}");
            assert_eq!((e.read | e.written()) & !ALL, 0, "{word:04X}");
        }
    }

    /// Section 3.4 lists, for each of ST3 to ST6, the instructions that set
    /// it. Those lists must match the per-instruction tables. `RTWP` loads the
    /// whole register, which section 3.4 lists only under the interrupt mask, and
    /// `X` takes the effects of the instruction it executes.
    #[test]
    fn section_3_4_agrees_with_the_instruction_tables() {
        let by_bit: [(u16, &[&str]); 4] = [
            (
                C,
                &[
                    "A", "AB", "ABS", "AI", "DEC", "DECT", "INC", "INCT", "NEG", "S", "SB", "SLA",
                    "SRA", "SRC", "SRL",
                ],
            ),
            (
                OV,
                &[
                    "A", "AB", "AI", "S", "SB", "DEC", "DECT", "INC", "INCT", "SLA", "DIV", "ABS",
                    "NEG",
                ],
            ),
            (
                OP,
                &["CB", "MOVB", "LDCR", "STCR", "AB", "SB", "SOCB", "SZCB"],
            ),
            (X, &["XOP"]),
        ];
        for (bit, listed) in by_bit {
            let mut affected: Vec<&str> = INSTRUCTIONS
                .iter()
                .filter(|i| !matches!(i.mnemonic, "RTWP" | "X"))
                .filter(|i| {
                    // A CRU count of 1 exercises ST5; every other word is the base.
                    let count = u16::from(matches!(i.mnemonic, "LDCR" | "STCR"));
                    let e = known(word(i.mnemonic, count));
                    e.written() & bit != 0
                })
                .map(|i| i.mnemonic)
                .collect();
            let mut listed = listed.to_vec();
            affected.sort_unstable();
            listed.sort_unstable();
            assert_eq!(affected, listed, "bit {bit:04X}");
        }
        // The interrupt mask: LIMI and RTWP load it, and RSET clears it.
        let mask: Vec<&str> = INSTRUCTIONS
            .iter()
            .filter(|i| i.mnemonic != "X")
            .filter(|i| known(i.base).written() & INTERRUPT_MASK != 0)
            .map(|i| i.mnemonic)
            .collect();
        assert_eq!(mask, ["LIMI", "RSET", "RTWP"]);
    }

    #[test]
    fn cru_transfers_affect_parity_only_for_byte_counts() {
        for mnemonic in ["LDCR", "STCR"] {
            for count in 0..16 {
                let e = known(word(mnemonic, count));
                let parity = (1..=8).contains(&count);
                assert_eq!(e.calculated & OP != 0, parity, "{mnemonic} {count}");
                assert_eq!(e.calculated & ST0_2, ST0_2, "{mnemonic} {count}");
            }
        }
    }

    /// Section 3.5.7: each jump's condition, and no jump writes a bit.
    #[test]
    fn jumps_read_their_conditions() {
        for (mnemonic, bits) in [
            ("JEQ", EQ),
            ("JGT", AGT),
            ("JH", LGT | EQ),
            ("JHE", LGT | EQ),
            ("JL", LGT | EQ),
            ("JLE", LGT | EQ),
            ("JLT", AGT | EQ),
            ("JMP", 0),
            ("JNC", C),
            ("JNE", EQ),
            ("JNO", OV),
            ("JOC", C),
            ("JOP", OP),
        ] {
            let e = known(word(mnemonic, 0));
            assert_eq!((e.read, e.written()), (bits, 0), "{mnemonic}");
        }
    }

    #[test]
    fn context_switches_save_or_load_the_register() {
        let xop = known(word("XOP", 0));
        assert_eq!((xop.read, xop.set, xop.calculated), (ALL, X, 0));
        assert_eq!(known(word("BLWP", 0)).read, ALL);
        assert_eq!(known(word("RTWP", 0)).calculated, ALL);
        assert_eq!(known(word("RSET", 0)).cleared, INTERRUPT_MASK);
        assert_eq!(
            status_effects(word("X", 0)),
            Some(Status::OfExecutedInstruction)
        );
        assert_eq!(known(word("CLR", 0)).preserved(), ALL);
    }
}
