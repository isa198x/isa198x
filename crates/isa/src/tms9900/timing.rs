//! TMS9900 instruction timing, resolved from a whole instruction word.
//!
//! Source: Texas Instruments, *TMS 9900 Microprocessor Data Manual* (May 1976),
//! section 3.6: Table 3 (instruction execution times) and Address Modification
//! Tables A and B. Distilled in `reference/by-topic/cpu-tms9900/`.
//!
//! The manual counts clock cycles `C` and memory accesses `M`. A system with `W`
//! wait states per memory access takes `C + W·M` clock cycles, which
//! [`Cost::clocks`] computes. Table 3 gives each instruction's cost with every
//! operand in workspace-register mode; the operand modes encoded in the word add
//! their Table A or Table B cost on top. Where the cost depends on data rather
//! than on the word, [`Timing`] lists each documented case instead of choosing
//! one.
//!
//! `W` belongs to the machine, not the CPU, and it depends on the address. On
//! the TI-99/4A, console ROM and scratchpad RAM take no wait states, and
//! everything else takes at least 4 through the console's 16-to-8-bit
//! interface, so `MOV R1,R2` costs 14 clock cycles from scratchpad and at
//! least 30 from expansion RAM. The `machine198x` crate records each machine's
//! regions. Table 3 gives only the total `M`, not which accesses are opcode
//! fetches, workspace accesses or operand accesses, so applying one `W` to a
//! whole instruction gives a bound, not an exact figure, when its accesses
//! land in different regions.

use super::{Class, decode};

/// Clock cycles and memory accesses, the manual's `C` and `M`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    /// Clock cycles, excluding wait states.
    pub cycles: u8,
    /// Memory accesses, each of which takes the system's wait states.
    pub accesses: u8,
}

impl Cost {
    const fn new(cycles: u8, accesses: u8) -> Self {
        Self { cycles, accesses }
    }

    const fn plus(self, other: Self) -> Self {
        Self::new(self.cycles + other.cycles, self.accesses + other.accesses)
    }

    /// Total clock cycles with `wait_states` per memory access: `C + W·M`.
    ///
    /// ```
    /// use isa198x::tms9900::timing::{Timing, timing};
    /// // The manual's example: MOVB R1,R2 with two wait states is 14 + 2·4.
    /// let Some(Timing::Fixed(cost)) = timing(0xD081) else { panic!() };
    /// assert_eq!(cost.clocks(2), 22);
    /// ```
    #[must_use]
    pub const fn clocks(self, wait_states: u8) -> u32 {
        self.cycles as u32 + wait_states as u32 * self.accesses as u32
    }
}

/// The cost of one instruction word, with each data-dependent case listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Timing {
    /// The same cost whatever the data.
    Fixed(Cost),
    /// A conditional jump. `JMP` is always [`Timing::Fixed`] at the taken cost,
    /// because it always loads the program counter.
    Jump { taken: Cost, not_taken: Cost },
    /// `ABS`, which costs more when the operand's most significant bit is set.
    Abs { non_negative: Cost, negative: Cost },
    /// `DIV`. When the divisor is not greater than the high dividend word, ST4
    /// (overflow) is set and the instruction stops early. Otherwise the cycle
    /// count depends on each partial quotient, between `min` and `max`, and
    /// the access count is the same for both.
    Divide {
        overflow: Cost,
        min: Cost,
        max: Cost,
    },
    /// A shift whose count field is 0, so the count comes from bits 12–15 of
    /// workspace register 0 at run time. [`shift_cost_from_r0`] gives the cost
    /// for a known R0, and `min` and `max` bound it.
    ShiftCountInR0 { min: Cost, max: Cost },
    /// `X`. This is `X`'s own cost; the whole instruction also takes the
    /// executed instruction's cost minus [`EXECUTE_OVERLAP`].
    Execute(Cost),
}

impl Timing {
    /// The least and greatest cost, or `None` for [`Timing::Execute`], whose
    /// total depends on the instruction it executes.
    #[must_use]
    pub const fn bounds(self) -> Option<(Cost, Cost)> {
        match self {
            Timing::Fixed(c) => Some((c, c)),
            Timing::Jump { taken, not_taken } => Some((not_taken, taken)),
            Timing::Abs {
                non_negative,
                negative,
            } => Some((non_negative, negative)),
            Timing::Divide { overflow, max, .. } => Some((overflow, max)),
            Timing::ShiftCountInR0 { min, max } => Some((min, max)),
            Timing::Execute(_) => None,
        }
    }

    const fn plus(self, extra: Cost) -> Self {
        match self {
            Timing::Fixed(c) => Timing::Fixed(c.plus(extra)),
            Timing::Jump { taken, not_taken } => Timing::Jump {
                taken: taken.plus(extra),
                not_taken: not_taken.plus(extra),
            },
            Timing::Abs {
                non_negative,
                negative,
            } => Timing::Abs {
                non_negative: non_negative.plus(extra),
                negative: negative.plus(extra),
            },
            Timing::Divide { overflow, min, max } => Timing::Divide {
                overflow: overflow.plus(extra),
                min: min.plus(extra),
                max: max.plus(extra),
            },
            Timing::ShiftCountInR0 { min, max } => Timing::ShiftCountInR0 {
                min: min.plus(extra),
                max: max.plus(extra),
            },
            Timing::Execute(c) => Timing::Execute(c.plus(extra)),
        }
    }
}

/// What `X` does not repeat of the instruction it executes: 4 clock cycles
/// and 1 memory access (Table 3, note \*\*).
pub const EXECUTE_OVERLAP: Cost = Cost::new(4, 1);

/// The `RESET` function (Table 3).
pub const RESET: Cost = Cost::new(26, 5);

/// The `LOAD` function (Table 3).
pub const LOAD: Cost = Cost::new(22, 5);

/// An interrupt context switch (Table 3).
pub const INTERRUPT: Cost = Cost::new(22, 5);

/// An undefined opcode: one of the four ranges Table 3 lists.
const UNDEFINED: Cost = Cost::new(6, 1);

const UNDEFINED_RANGES: [(u16, u16); 4] = [
    (0x0000, 0x01FF),
    (0x0320, 0x033F),
    (0x0C00, 0x0FFF),
    (0x0780, 0x07FF),
];

/// The cost of a shift whose count comes from R0, given R0's value. Bits
/// 12–15, the low four bits in TI's numbering, are the count, and 0 means 16.
#[must_use]
pub const fn shift_cost_from_r0(r0: u16) -> Cost {
    match r0 & 0xF {
        0 => Cost::new(52, 4),
        n => Cost::new(20 + 2 * n as u8, 4),
    }
}

/// Which Address Modification table an operand column uses.
#[derive(Clone, Copy)]
enum Table {
    A,
    B,
}

/// Table A or B: the extra cost of a general operand's `T` and register fields.
const fn modification(table: Table, t: u16, reg: u16) -> Cost {
    match (t, table) {
        (0b00, _) => Cost::new(0, 0),
        (0b01, _) => Cost::new(4, 1),
        (0b10, _) if reg == 0 => Cost::new(8, 1), // symbolic
        (0b10, _) => Cost::new(8, 2),             // indexed
        (_, Table::A) => Cost::new(8, 2),         // autoincrement, word
        (_, Table::B) => Cost::new(6, 2),         // autoincrement, byte
    }
}

/// The documented cost of `word`, or `None` for a word the manual gives no
/// timing for.
///
/// Undefined opcodes in the four ranges Table 3 lists cost 6 cycles and one
/// access. Any other word the spec cannot decode returns `None`.
///
/// ```
/// use isa198x::tms9900::timing::{Timing, timing};
/// // MOVB @>1234,R2: Table 3's 14 cycles and 4 accesses, plus Table B's
/// // symbolic 8 and 1, as in the manual's third worked example.
/// let Some(Timing::Fixed(cost)) = timing(0xD0A0) else { panic!() };
/// assert_eq!((cost.cycles, cost.accesses), (22, 5));
/// ```
#[must_use]
pub fn timing(word: u16) -> Option<Timing> {
    let Some(insn) = decode(word) else {
        return UNDEFINED_RANGES
            .iter()
            .any(|&(lo, hi)| (lo..=hi).contains(&word))
            .then_some(Timing::Fixed(UNDEFINED));
    };
    let ts = (word >> 4) & 0x3;
    let s = word & 0xF;
    let td = (word >> 10) & 0x3;
    let d = (word >> 6) & 0xF;
    let fixed = |c, m| Timing::Fixed(Cost::new(c, m));
    let source = |table| modification(table, ts, s);
    let both = |table| source(table).plus(modification(table, td, d));

    let timing = match insn.mnemonic {
        "A" | "S" | "SOC" | "SZC" | "MOV" => fixed(14, 4).plus(both(Table::A)),
        "AB" | "SB" | "SOCB" | "SZCB" | "MOVB" => fixed(14, 4).plus(both(Table::B)),
        "C" => fixed(14, 3).plus(both(Table::A)),
        "CB" => fixed(14, 3).plus(both(Table::B)),
        "ABS" => Timing::Abs {
            non_negative: Cost::new(12, 2),
            negative: Cost::new(14, 3),
        }
        .plus(source(Table::A)),
        "AI" | "ANDI" | "ORI" => fixed(14, 4),
        "CI" => fixed(14, 3),
        "LI" => fixed(12, 3),
        "LIMI" => fixed(16, 2),
        "LWPI" => fixed(10, 2),
        "B" => fixed(8, 2).plus(source(Table::A)),
        "BL" => fixed(12, 3).plus(source(Table::A)),
        "BLWP" => fixed(26, 6).plus(source(Table::A)),
        "CLR" | "DEC" | "DECT" | "INC" | "INCT" | "INV" | "SETO" | "SWPB" => {
            fixed(10, 3).plus(source(Table::A))
        }
        "COC" | "CZC" => fixed(14, 3).plus(source(Table::A)),
        "XOR" => fixed(14, 4).plus(source(Table::A)),
        "NEG" => fixed(12, 3).plus(source(Table::A)),
        "MPY" => fixed(52, 5).plus(source(Table::A)),
        "XOP" => fixed(36, 8).plus(source(Table::A)),
        "X" => Timing::Execute(Cost::new(8, 2)).plus(source(Table::A)),
        "DIV" => Timing::Divide {
            overflow: Cost::new(16, 3),
            min: Cost::new(92, 6),
            max: Cost::new(124, 6),
        }
        .plus(source(Table::A)),
        "CKOF" | "CKON" | "IDLE" | "RSET" | "LREX" => fixed(12, 1),
        "RTWP" => fixed(14, 4),
        "STST" | "STWP" => fixed(8, 2),
        "SBO" | "SBZ" | "TB" => fixed(12, 2),
        "JMP" => fixed(10, 1),
        _ if insn.class == Class::Jump => Timing::Jump {
            taken: Cost::new(10, 1),
            not_taken: Cost::new(8, 1),
        },
        "LDCR" => match d {
            0 => fixed(52, 3).plus(source(Table::A)),
            1..=8 => fixed(20 + 2 * d as u8, 3).plus(source(Table::B)),
            _ => fixed(20 + 2 * d as u8, 3).plus(source(Table::A)),
        },
        "STCR" => match d {
            0 => fixed(60, 4).plus(source(Table::A)),
            1..=7 => fixed(42, 4).plus(source(Table::B)),
            8 => fixed(44, 4).plus(source(Table::B)),
            _ => fixed(58, 4).plus(source(Table::A)),
        },
        _ if insn.class == Class::Shift => match (word >> 4) & 0xF {
            0 => Timing::ShiftCountInR0 {
                min: shift_cost_from_r0(1),
                max: shift_cost_from_r0(0),
            },
            c => fixed(12 + 2 * c as u8, 3),
        },
        _ => return None,
    };
    Some(timing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tms9900::INSTRUCTIONS;

    fn fixed(word: u16) -> (u8, u8) {
        match timing(word) {
            Some(Timing::Fixed(c)) => (c.cycles, c.accesses),
            other => panic!("{word:04X}: {other:?}"),
        }
    }

    /// Every mnemonic the spec declares has a Table 3 entry.
    #[test]
    fn every_instruction_has_timing() {
        for insn in INSTRUCTIONS {
            assert!(
                timing(insn.base).is_some(),
                "{} has no timing",
                insn.mnemonic
            );
        }
    }

    /// Section 3.6's three worked examples: MOVB with both operands in
    /// workspace registers, with no wait states and with two, and then with a
    /// symbolic source and two wait states.
    #[test]
    fn the_manuals_worked_examples() {
        let Some(Timing::Fixed(regs)) = timing(0xD081) else {
            panic!("MOVB R1,R2")
        };
        assert_eq!(regs.clocks(0), 14);
        assert_eq!(regs.clocks(2), 22);
        let Some(Timing::Fixed(symbolic)) = timing(0xD0A0) else {
            panic!("MOVB @addr,R2")
        };
        assert_eq!((symbolic.cycles, symbolic.accesses), (22, 5));
        assert_eq!(symbolic.clocks(2), 32);
    }

    /// Tables A and B differ only in autoincrement, and both columns of a
    /// two-operand instruction add their own operand's cost.
    #[test]
    fn operand_modes_add_their_table_cost() {
        // MOV *R1+,*R2+ (Table A twice) and MOVB *R1+,*R2+ (Table B twice).
        assert_eq!(fixed(0xCCB1), (14 + 8 + 8, 4 + 2 + 2));
        assert_eq!(fixed(0xDCB1), (14 + 6 + 6, 4 + 2 + 2));
        // MOV @>1234(R3),*R4: indexed source, indirect destination.
        assert_eq!(fixed(0xC523), (14 + 8 + 4, 4 + 2 + 1));
        // CLR *R5+ uses Table A; the CRU group switches table by count.
        assert_eq!(fixed(0x04F5), (10 + 8, 3 + 2));
        // LDCR *R1+,8 (Table B) and LDCR *R1+,9 (Table A).
        assert_eq!(fixed(0x3231), (20 + 16 + 6, 3 + 2));
        assert_eq!(fixed(0x3271), (20 + 18 + 8, 3 + 2));
        // LDCR R1,0 transfers 16 bits.
        assert_eq!(fixed(0x3001), (52, 3));
        // STCR's four documented ranges.
        assert_eq!(fixed(0x3401), (60, 4));
        assert_eq!(fixed(0x35C1), (42, 4));
        assert_eq!(fixed(0x3601), (44, 4));
        assert_eq!(fixed(0x3641), (58, 4));
    }

    #[test]
    fn data_dependent_costs_list_each_case() {
        // JEQ $: taken or not; JMP always loads the PC.
        assert_eq!(
            timing(0x1300),
            Some(Timing::Jump {
                taken: Cost::new(10, 1),
                not_taken: Cost::new(8, 1)
            })
        );
        assert_eq!(fixed(0x1000), (10, 1));
        // ABS R1.
        assert_eq!(
            timing(0x0741),
            Some(Timing::Abs {
                non_negative: Cost::new(12, 2),
                negative: Cost::new(14, 3)
            })
        );
        // DIV R1,R2 and DIV *R1,R2.
        let Some(Timing::Divide { overflow, min, max }) = timing(0x3C81) else {
            panic!("DIV")
        };
        assert_eq!(
            (overflow, min, max),
            (Cost::new(16, 3), Cost::new(92, 6), Cost::new(124, 6))
        );
        let Some(Timing::Divide { overflow, .. }) = timing(0x3C91) else {
            panic!("DIV *R1")
        };
        assert_eq!(overflow, Cost::new(20, 4));
        // SLA R1,3 and SLA R1,0 (count in R0).
        assert_eq!(fixed(0x0A31), (18, 3));
        assert_eq!(
            timing(0x0A01),
            Some(Timing::ShiftCountInR0 {
                min: Cost::new(22, 4),
                max: Cost::new(52, 4)
            })
        );
        assert_eq!(shift_cost_from_r0(0xFFF5), Cost::new(30, 4));
        // X *R1: its own cost, with the executed instruction's added later.
        assert_eq!(timing(0x0491), Some(Timing::Execute(Cost::new(12, 3))));
        assert!(Timing::Execute(Cost::new(8, 2)).bounds().is_none());
    }

    #[test]
    fn undefined_opcodes_cost_what_table_3_says() {
        for word in [
            0x0000, 0x01FF, 0x0320, 0x033F, 0x0780, 0x07FF, 0x0C00, 0x0FFF,
        ] {
            assert_eq!(decode(word).map(|i| i.mnemonic), None, "{word:04X}");
            assert_eq!(fixed(word), (6, 1), "{word:04X}");
        }
    }

    /// Bounds are ordered, so a consumer can report a range.
    #[test]
    fn bounds_are_ordered() {
        for word in 0..=u16::MAX {
            if let Some((lo, hi)) = timing(word).and_then(Timing::bounds) {
                assert!(
                    lo.cycles <= hi.cycles && lo.accesses <= hi.accesses,
                    "{word:04X}"
                );
            }
        }
    }
}
