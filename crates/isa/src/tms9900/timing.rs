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

/// How a memory operand is addressed: where its accesses land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mode {
    /// `*Rn`: the address held in a workspace register.
    Indirect,
    /// `@addr`: the address in the instruction's extension word.
    Symbolic,
    /// `@addr(Rn)`: the extension word plus a workspace register.
    Indexed,
    /// `*Rn+`: as [`Mode::Indirect`], then the register is incremented.
    Autoincrement,
}

/// Accesses to one memory operand's own location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct OperandAccesses {
    /// How many accesses land at the operand's address.
    pub count: u8,
    /// How that address is formed.
    pub mode: Mode,
}

/// Where an instruction's memory accesses land, adding up to [`Cost::accesses`].
///
/// TI's Table 3 gives only the total. This split is derived from the
/// operation each instruction performs (data manual section 3.5) and from
/// what each addressing mode adds (Address Modification Tables A and B).
/// Two tests hold it: its total must equal Table 3's for every opcode word,
/// and where each access lands must match the memory operations of MAME's
/// TMS9900 microprograms, instruction by instruction and mode by mode, which
/// catches an access filed under the wrong kind:
///
/// - each word of the instruction is fetched once from its own address;
/// - a write is preceded by a read of the same location, which is why `MOV`
///   makes four accesses and `C` three;
/// - an operand in a workspace register is accessed at WP + 2n, so its
///   accesses count as [`Accesses::workspace`];
/// - `*Rn` adds a read of Rn, `*Rn+` a read and a write of Rn, `@addr` the
///   fetch of its address word, and `@addr(Rn)` that fetch and a read of Rn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Accesses {
    /// Fetches of the instruction's own words, opcode and extension words, at
    /// consecutive addresses from the program counter.
    pub fetch: u8,
    /// Workspace-register accesses, at WP + 2n.
    pub workspace: u8,
    /// Accesses to the source operand's location, when it is in memory.
    pub source: Option<OperandAccesses>,
    /// Accesses to the destination operand's location, when it is in memory.
    pub destination: Option<OperandAccesses>,
    /// Accesses whose address is fixed only at run time and is none of the
    /// above: `BLWP`'s and `XOP`'s new workspace, and `XOP`'s vector.
    pub elsewhere: u8,
}

impl Accesses {
    /// Every access, which equals the matching [`Cost::accesses`].
    #[must_use]
    pub fn total(&self) -> u8 {
        self.fetch
            + self.workspace
            + self.source.map_or(0, |o| o.count)
            + self.destination.map_or(0, |o| o.count)
            + self.elsewhere
    }
}

/// One operand's accesses at its location, with its mode's own extra
/// accesses (Address Modification Tables A and B) added to `split`.
fn operand(split: &mut Accesses, t: u16, reg: u16, count: u8) -> Option<OperandAccesses> {
    let mode = match t {
        0b00 => {
            split.workspace += count;
            return None;
        }
        0b01 => {
            split.workspace += 1;
            Mode::Indirect
        }
        0b10 if reg == 0 => {
            split.fetch += 1;
            Mode::Symbolic
        }
        0b10 => {
            split.fetch += 1;
            split.workspace += 1;
            Mode::Indexed
        }
        _ => {
            split.workspace += 2;
            Mode::Autoincrement
        }
    };
    (count > 0).then_some(OperandAccesses { count, mode })
}

/// Where `word`'s memory accesses land, for the low and the high end of its
/// [`Timing::bounds`]; for [`Timing::Execute`], `X`'s own accesses twice.
/// `None` where [`timing`] has no timing, or for an undefined opcode.
///
/// ```
/// use isa198x::tms9900::timing::{Mode, access_split};
/// // MOV @>1234,R2: two fetches (opcode, address word), one read of the
/// // source at >1234, and R2 read then written.
/// let (low, high) = access_split(0xC0A0).expect("MOV");
/// assert_eq!(low, high);
/// assert_eq!((low.fetch, low.workspace), (2, 2));
/// assert_eq!(low.source.map(|o| (o.count, o.mode)), Some((1, Mode::Symbolic)));
/// assert_eq!(low.total(), 5);
/// ```
#[must_use]
pub fn access_split(word: u16) -> Option<(Accesses, Accesses)> {
    let insn = decode(word)?;
    let ts = (word >> 4) & 0x3;
    let s = word & 0xF;
    let td = (word >> 10) & 0x3;
    let d = (word >> 6) & 0xF;
    let base = |fetch, workspace, elsewhere| Accesses {
        fetch,
        workspace,
        source: None,
        destination: None,
        elsewhere,
    };
    // (fetch, workspace, elsewhere, source accesses, destination accesses),
    // for the low and the high case, with every operand in a register.
    let general = |src: u8, dst: Option<u8>, mut split: Accesses| {
        split.source = operand(&mut split, ts, s, src);
        if let Some(dst) = dst {
            split.destination = operand(&mut split, td, d, dst);
        }
        split
    };
    let same = |split: Accesses| Some((split, split));
    match insn.mnemonic {
        "A" | "S" | "SOC" | "SZC" | "MOV" | "AB" | "SB" | "SOCB" | "SZCB" | "MOVB" => {
            same(general(1, Some(2), base(1, 0, 0)))
        }
        "C" | "CB" => same(general(1, Some(1), base(1, 0, 0))),
        "ABS" => Some((
            general(1, None, base(1, 0, 0)),
            general(2, None, base(1, 0, 0)),
        )),
        "AI" | "ANDI" | "ORI" => same(base(2, 2, 0)),
        "CI" | "LI" => same(base(2, 1, 0)),
        "LIMI" | "LWPI" => same(base(2, 0, 0)),
        "B" | "X" => same(general(1, None, base(1, 0, 0))),
        "BL" => same(general(1, None, base(1, 1, 0))),
        "BLWP" => same(general(2, None, base(1, 0, 3))),
        "CLR" | "SETO" | "INV" | "NEG" | "INC" | "INCT" | "DEC" | "DECT" | "SWPB" => {
            same(general(2, None, base(1, 0, 0)))
        }
        "COC" | "CZC" => same(general(1, None, base(1, 1, 0))),
        "XOR" => same(general(1, None, base(1, 2, 0))),
        "MPY" => same(general(1, None, base(1, 3, 0))),
        "DIV" => Some((
            general(1, None, base(1, 1, 0)),
            general(1, None, base(1, 4, 0)),
        )),
        "XOP" => same(general(1, None, base(1, 0, 6))),
        "LDCR" => same(general(1, None, base(1, 1, 0))),
        "STCR" => same(general(2, None, base(1, 1, 0))),
        "CKOF" | "CKON" | "IDLE" | "RSET" | "LREX" => same(base(1, 0, 0)),
        "RTWP" => same(base(1, 3, 0)),
        "STST" | "STWP" | "SBO" | "SBZ" | "TB" => same(base(1, 1, 0)),
        _ if insn.class == Class::Jump => same(base(1, 0, 0)),
        _ if insn.class == Class::Shift => match (word >> 4) & 0xF {
            0 => same(base(1, 3, 0)),
            _ => same(base(1, 2, 0)),
        },
        _ => None,
    }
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
    /// The split is derived, so it must add up to TI's own Table 3 total at
    /// both ends of every opcode word's range.
    #[test]
    fn the_split_adds_up_to_table_3() {
        let mut checked = 0;
        for word in 0..=u16::MAX {
            let Some(t) = timing(word) else { continue };
            if decode(word).is_none() {
                assert!(access_split(word).is_none(), "{word:04X}");
                continue;
            }
            let (low, high) = access_split(word).unwrap_or_else(|| panic!("{word:04X}"));
            let (lo, hi) = match t {
                Timing::Execute(own) => (own, own),
                other => other.bounds().expect("bounded"),
            };
            assert_eq!(low.total(), lo.accesses, "{word:04X} low");
            assert_eq!(high.total(), hi.accesses, "{word:04X} high");
            checked += 1;
        }
        assert!(checked > 60_000, "{checked}");
    }

    #[test]
    fn operands_land_where_their_mode_says() {
        // MOV R1,R2: a fetch and three workspace accesses.
        let (mov, _) = access_split(0xC081).expect("MOV R1,R2");
        assert_eq!(
            (mov.fetch, mov.workspace, mov.source, mov.destination),
            (1, 3, None, None)
        );
        // MOV *R1+,@>1234: R1 read and written, the source read through it,
        // the address word fetched, the destination read then written.
        let (m, _) = access_split(0xC831).expect("MOV *R1+,@addr");
        assert_eq!((m.fetch, m.workspace), (2, 2));
        assert_eq!(
            m.source.map(|o| (o.count, o.mode)),
            Some((1, Mode::Autoincrement))
        );
        assert_eq!(
            m.destination.map(|o| (o.count, o.mode)),
            Some((2, Mode::Symbolic))
        );
        // BLWP @>1234: the two-word vector, then three stores to a workspace
        // only known at run time.
        let (b, _) = access_split(0x0420).expect("BLWP @addr");
        assert_eq!((b.fetch, b.workspace, b.elsewhere), (2, 0, 3));
        assert_eq!(b.source.map(|o| o.count), Some(2));
        // DIV's overflow exit skips the quotient and remainder stores.
        let (lo, hi) = access_split(0x3C81).expect("DIV R1,R2");
        assert_eq!((lo.workspace, hi.workspace), (2, 5));
    }

    /// An independent check of where each access lands, not just how many
    /// there are. MAME's TMS9900 core
    /// (`emulators/multi-system/mame/src/devices/cpu/tms9900/tms9900.cpp`)
    /// runs every instruction as a microprogram of explicit memory
    /// operations. These counts are transcribed from those microprograms,
    /// with general operands in symbolic mode (`@sym`) so an operand access
    /// cannot pass for a register one. MAME is implementation precedent, not
    /// a TI source; agreement with it is the check.
    ///
    /// Columns: fetch, workspace, source, destination, elsewhere, for the low
    /// and the high case.
    #[test]
    fn the_split_matches_mames_microprograms() {
        type Row = (u8, u8, u8, u8, u8);
        // (mnemonic, extra opcode bits, MAME microprogram, low, high).
        // @sym source is Ts = 10, S = 0 (0x0020); @sym destination is
        // Td = 10, D = 0 (0x0800). A @sym operand adds one fetch.
        let f1: Row = (3, 0, 1, 2, 0); // DATA_DERIVE x2, MEMORY_WRITE
        let comp: Row = (3, 0, 1, 1, 0); // DATA_DERIVE x2, no write
        let rows: &[(&str, u16, &str, Row, Row)] = &[
            ("A", 0x0820, "f1_mp", f1, f1),
            ("AB", 0x0820, "f1_mp", f1, f1),
            ("S", 0x0820, "f1_mp", f1, f1),
            ("SB", 0x0820, "f1_mp", f1, f1),
            ("SOC", 0x0820, "f1_mp", f1, f1),
            ("SOCB", 0x0820, "f1_mp", f1, f1),
            ("SZC", 0x0820, "f1_mp", f1, f1),
            ("SZCB", 0x0820, "f1_mp", f1, f1),
            ("MOV", 0x0820, "f1_mp", f1, f1),
            ("MOVB", 0x0820, "f1_mp", f1, f1),
            ("C", 0x0820, "comp_mp", comp, comp),
            ("CB", 0x0820, "comp_mp", comp, comp),
            // DATA_DERIVE, MEMORY_READ of Rd.
            ("COC", 0x0020, "f3_mp", (2, 1, 1, 0, 0), (2, 1, 1, 0, 0)),
            ("CZC", 0x0020, "f3_mp", (2, 1, 1, 0, 0), (2, 1, 1, 0, 0)),
            // ... and MEMORY_WRITE of Rd.
            ("XOR", 0x0020, "xor_mp", (2, 2, 1, 0, 0), (2, 2, 1, 0, 0)),
            // Read Rd, write Rd and Rd+1.
            ("MPY", 0x0020, "mult_mp", (2, 3, 1, 0, 0), (2, 3, 1, 0, 0)),
            // Read Rd, then ABORT on overflow; else read Rd+1, write both.
            ("DIV", 0x0020, "div_mp", (2, 1, 1, 0, 0), (2, 4, 1, 0, 0)),
            // Read the vector's WP, write four words of the new workspace,
            // read the vector's PC.
            ("XOP", 0x0020, "xop_mp", (2, 0, 1, 0, 6), (2, 0, 1, 0, 6)),
            // DATA_DERIVE then MEMORY_WRITE to the same operand.
            (
                "CLR",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "SETO",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "INV",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "NEG",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "INC",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "INCT",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "DEC",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "DECT",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            (
                "SWPB",
                0x0020,
                "clr_swpb_mp",
                (2, 0, 2, 0, 0),
                (2, 0, 2, 0, 0),
            ),
            // MEMORY_WRITE skipped when the operand is not negative.
            ("ABS", 0x0020, "abs_mp", (2, 0, 1, 0, 0), (2, 0, 2, 0, 0)),
            ("X", 0x0020, "x_mp", (2, 0, 1, 0, 0), (2, 0, 1, 0, 0)),
            ("B", 0x0020, "b_mp", (2, 0, 1, 0, 0), (2, 0, 1, 0, 0)),
            // ... and MEMORY_WRITE of R11.
            ("BL", 0x0020, "bl_mp", (2, 1, 1, 0, 0), (2, 1, 1, 0, 0)),
            // DATA_DERIVE reads the vector's WP; three writes to the new
            // workspace; MEMORY_READ of the vector's PC, the operand's
            // second word.
            ("BLWP", 0x0020, "blwp_mp", (2, 0, 2, 0, 3), (2, 0, 2, 0, 3)),
            // DATA_DERIVE, MEMORY_READ of R12.
            ("LDCR", 0x0020, "ldcr_mp", (2, 1, 1, 0, 0), (2, 1, 1, 0, 0)),
            // ... and MEMORY_WRITE of the operand.
            ("STCR", 0x0020, "stcr_mp", (2, 1, 2, 0, 0), (2, 1, 2, 0, 0)),
            ("SBO", 0, "sbz_sbo_mp", (1, 1, 0, 0, 0), (1, 1, 0, 0, 0)),
            ("SBZ", 0, "sbz_sbo_mp", (1, 1, 0, 0, 0), (1, 1, 0, 0, 0)),
            ("TB", 0, "tb_mp", (1, 1, 0, 0, 0), (1, 1, 0, 0, 0)),
            ("JMP", 0, "jmp_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            ("JEQ", 0, "jmp_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            // Count 3: read Rw, write Rw.
            ("SLA", 0x0030, "shift_mp", (1, 2, 0, 0, 0), (1, 2, 0, 0, 0)),
            ("SRA", 0x0030, "shift_mp", (1, 2, 0, 0, 0), (1, 2, 0, 0, 0)),
            ("SRC", 0x0030, "shift_mp", (1, 2, 0, 0, 0), (1, 2, 0, 0, 0)),
            ("SRL", 0x0030, "shift_mp", (1, 2, 0, 0, 0), (1, 2, 0, 0, 0)),
            // Count 0: R0 is read as well.
            ("SLA", 0, "shift_mp", (1, 3, 0, 0, 0), (1, 3, 0, 0, 0)),
            // Read the register, fetch the immediate, write the register.
            ("AI", 0, "ai_ori_mp", (2, 2, 0, 0, 0), (2, 2, 0, 0, 0)),
            ("ANDI", 0, "ai_ori_mp", (2, 2, 0, 0, 0), (2, 2, 0, 0, 0)),
            ("ORI", 0, "ai_ori_mp", (2, 2, 0, 0, 0), (2, 2, 0, 0, 0)),
            ("CI", 0, "ci_mp", (2, 1, 0, 0, 0), (2, 1, 0, 0, 0)),
            // Fetch the immediate, write the register: no read first.
            ("LI", 0, "li_mp", (2, 1, 0, 0, 0), (2, 1, 0, 0, 0)),
            ("LWPI", 0, "lwpi_mp", (2, 0, 0, 0, 0), (2, 0, 0, 0, 0)),
            ("LIMI", 0, "limi_mp", (2, 0, 0, 0, 0), (2, 0, 0, 0, 0)),
            ("STWP", 0, "stwp_stst_mp", (1, 1, 0, 0, 0), (1, 1, 0, 0, 0)),
            ("STST", 0, "stwp_stst_mp", (1, 1, 0, 0, 0), (1, 1, 0, 0, 0)),
            ("IDLE", 0, "external_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            ("RSET", 0, "external_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            ("CKON", 0, "external_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            ("CKOF", 0, "external_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            ("LREX", 0, "external_mp", (1, 0, 0, 0, 0), (1, 0, 0, 0, 0)),
            // Read R13, R14 and R15 of the current workspace.
            ("RTWP", 0, "rtwp_mp", (1, 3, 0, 0, 0), (1, 3, 0, 0, 0)),
        ];
        let row = |a: &Accesses| -> Row {
            (
                a.fetch,
                a.workspace,
                a.source.map_or(0, |o| o.count),
                a.destination.map_or(0, |o| o.count),
                a.elsewhere,
            )
        };
        let mut covered = std::collections::BTreeSet::new();
        for &(mnemonic, bits, mp, low, high) in rows {
            let word = crate::tms9900::lookup(mnemonic).expect(mnemonic).base | bits;
            let (l, h) = access_split(word).unwrap_or_else(|| panic!("{mnemonic}"));
            assert_eq!((row(&l), row(&h)), (low, high), "{mnemonic} ({mp})");
            covered.insert(mnemonic);
        }
        // Every instruction except the jumps beyond the two above is listed.
        for insn in INSTRUCTIONS {
            assert!(
                covered.contains(insn.mnemonic) || insn.class == Class::Jump,
                "{} has no MAME row",
                insn.mnemonic
            );
        }
    }

    /// MAME's `data_derivation` subprogram, one row per addressing mode:
    /// what each adds on top of the operand's own access.
    #[test]
    fn modes_match_mames_data_derivation() {
        // MOV <mode>,R2: Rx is a register read; *Rx adds a register read;
        // @sym a fetch; @sym(Rx) a register read and a fetch; *Rx+ a
        // register read and write.
        for (ts_s, fetch, workspace, source) in [
            (0x0001, 1, 3, None),
            (0x0011, 1, 3, Some((1, Mode::Indirect))),
            (0x0020, 2, 2, Some((1, Mode::Symbolic))),
            (0x0021, 2, 3, Some((1, Mode::Indexed))),
            (0x0031, 1, 4, Some((1, Mode::Autoincrement))),
        ] {
            let (a, _) = access_split(0xC080 | ts_s).expect("MOV");
            assert_eq!(
                (a.fetch, a.workspace, a.source.map(|o| (o.count, o.mode))),
                (fetch, workspace, source),
                "{ts_s:04X}"
            );
        }
    }
}
