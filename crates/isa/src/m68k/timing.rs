//! 68000 instruction timing, by mnemonic, size and operand modes.
//!
//! Source: Motorola, *M68000 8-/16-/32-Bit Microprocessors User's Manual*,
//! ninth edition, section 8, "16-Bit Instruction Execution Times". It covers
//! the MC68000, MC68HC000, MC68HC001 and the MC68EC000 in 16-bit mode.
//! Distilled in `reference/by-topic/cpu-68000/`.
//!
//! Each figure is the manual's `n(r/w)`: clock periods, and the read and
//! write bus cycles among them. The manual assumes four-clock bus cycles. A
//! slower memory adds wait states to each bus cycle, so [`Cost::clocks`]
//! takes `W` per access, as the TMS9900's does. Where a table cell carries
//! "+", the effective address's own time ([`ea_time`], Table 8-1) is added.
//!
//! Data-dependent costs keep each documented case in [`Timing`]. The manual
//! gives only a maximum for the divides and for the bit instructions on a
//! data register. Their minimum here is a safe floor: the instruction's bus
//! cycles at four clocks each, which no execution can undercut. The range is
//! wide, but never wrong.
//!
//! Exception processing that an instruction does not cause itself (interrupts,
//! bus and address errors, trace, and privilege violations) is not part of
//! an instruction's cost. The [`exception`] constants give Table 8-14's
//! figures for those.
//!
//! Ten figures differ from what the tables print or imply. Seven misprints
//! are settled by MAME's 68000 core, which is generated from the chip's
//! microcode, together with the manual's own arithmetic or neighbouring
//! rows. Two `MOVEM` read counts are settled by the arithmetic alone, since
//! MAME's handler loops. The last, `BTST Dn,#<data>`, has no cell of its own:
//! adding Table 8-1 gives 8(2/0), and MAME takes 10(2/0). Musashi copies the
//! printed figures, so it settles none of them.
//!
//! | Form | Printed | Used | Settled by |
//! |---|---|---|---|
//! | `MOVE.L (d16,PC),(xxx).L` | 32(5/2) | 32(6/2) | MAME; every other cell is the `Dn` row plus Table 8-1 |
//! | `MOVEM.W (d16,PC),<list>` | 16+4n(4n/0) | 16+4n(4+n/0) | 4n reads cannot fit in 16+4n clocks; every other word cell |
//! | `MOVEM.L (An)+,<list>` | 12+8n(3+n/0) | 12+8n(3+2n/0) | a long takes two reads; the `(An)` cell |
//! | `ADDQ.W #,An` | 4(1/0) | 8(1/0) | MAME; it works on all 32 bits, as `ADDQ.L #,An` (8) and `SUBQ.W #,An` (8) do |
//! | `RTR` | 20(2/0) | 20(5/0) | MAME; it pops three words and refills the prefetch, as `RTE` (20(5/0)) does |
//! | `MOVE <ea>,CCR` | 12(1/0) | 12(2/0) | MAME; `MOVE <ea>,SR` |
//! | `TAS <ea>`, memory | 14(2/1)+ | 10(1/1)+ | MAME; a one-word `TAS (An)` makes two reads, not three |
//! | `ANDI.L #,Dn` | 14(3/0) | 16(3/0) | MAME; `ORI.L`, `EORI.L`, `ADDI.L` and `SUBI.L #,Dn` are 16 |
//! | `JMP (d8,An,Xn)` and `(d8,PC,Xn)` | 14(3/0) | 14(2/0) | MAME; `JSR`, `LEA` and `PEA` read twice in those modes |
//! | `BTST Dn,#<data>` | unlisted: 8(2/0) by Table 8-1 | 10(2/0) | MAME |

use super::Size;

/// Clock periods and bus cycles: the manual's `n(r/w)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    /// Clock periods, with four-clock bus cycles and no wait states.
    pub cycles: u16,
    /// Read bus cycles among them, including instruction fetches.
    pub reads: u8,
    /// Write bus cycles among them.
    pub writes: u8,
}

impl Cost {
    const fn plus(self, other: Self) -> Self {
        c(
            self.cycles + other.cycles,
            self.reads + other.reads,
            self.writes + other.writes,
        )
    }

    const fn times(self, n: u8) -> Self {
        c(self.cycles * n as u16, self.reads * n, self.writes * n)
    }

    /// Bus cycles, each of which takes the system's wait states.
    #[must_use]
    pub const fn accesses(self) -> u32 {
        self.reads as u32 + self.writes as u32
    }

    /// Total clock periods with `wait_states` added to each bus cycle.
    ///
    /// ```
    /// use isa198x::m68k::Size;
    /// use isa198x::m68k::timing::{Ea, Operand, Timing, timing};
    /// // MOVE.W (A0),D1 is 8(2/0): two bus cycles, so 12 with two waits each.
    /// let ops = [Operand::Ea(Ea::Indirect), Operand::Ea(Ea::DataRegister)];
    /// let Some(Timing::Fixed(cost)) = timing("MOVE", Size::W, &ops) else { panic!() };
    /// assert_eq!(cost.clocks(2), 12);
    /// ```
    #[must_use]
    pub const fn clocks(self, wait_states: u8) -> u32 {
        self.cycles as u32 + wait_states as u32 * self.accesses()
    }
}

const fn c(cycles: u16, reads: u8, writes: u8) -> Cost {
    Cost {
        cycles,
        reads,
        writes,
    }
}

/// An effective-address mode, in Table 8-1's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ea {
    /// `Dn`
    DataRegister,
    /// `An`
    AddressRegister,
    /// `(An)`
    Indirect,
    /// `(An)+`
    PostIncrement,
    /// `-(An)`
    PreDecrement,
    /// `(d16,An)`
    Displacement,
    /// `(d8,An,Xn)`
    Indexed,
    /// `(xxx).W`
    AbsoluteShort,
    /// `(xxx).L`
    AbsoluteLong,
    /// `(d16,PC)`
    PcDisplacement,
    /// `(d8,PC,Xn)`
    PcIndexed,
    /// `#<data>`
    Immediate,
}

impl Ea {
    /// Every mode, in Table 8-1's order.
    pub const ALL: [Ea; 12] = [
        Ea::DataRegister,
        Ea::AddressRegister,
        Ea::Indirect,
        Ea::PostIncrement,
        Ea::PreDecrement,
        Ea::Displacement,
        Ea::Indexed,
        Ea::AbsoluteShort,
        Ea::AbsoluteLong,
        Ea::PcDisplacement,
        Ea::PcIndexed,
        Ea::Immediate,
    ];

    /// Whether the operand is in memory: neither a register nor immediate.
    #[must_use]
    pub const fn is_memory(self) -> bool {
        !matches!(self, Ea::DataRegister | Ea::AddressRegister | Ea::Immediate)
    }
}

/// Table 8-1: the time to fetch an effective address's extension words,
/// compute it, and read the operand. A long operand takes a second read. The
/// size of an index register does not affect the time.
#[must_use]
pub const fn ea_time(ea: Ea, size: Size) -> Cost {
    let long = matches!(size, Size::L);
    match (ea, long) {
        (Ea::DataRegister | Ea::AddressRegister, _) => c(0, 0, 0),
        (Ea::Indirect | Ea::PostIncrement | Ea::Immediate, false) => c(4, 1, 0),
        (Ea::Indirect | Ea::PostIncrement | Ea::Immediate, true) => c(8, 2, 0),
        (Ea::PreDecrement, false) => c(6, 1, 0),
        (Ea::PreDecrement, true) => c(10, 2, 0),
        (Ea::Displacement | Ea::AbsoluteShort | Ea::PcDisplacement, false) => c(8, 2, 0),
        (Ea::Displacement | Ea::AbsoluteShort | Ea::PcDisplacement, true) => c(12, 3, 0),
        (Ea::Indexed | Ea::PcIndexed, false) => c(10, 2, 0),
        (Ea::Indexed | Ea::PcIndexed, true) => c(14, 3, 0),
        (Ea::AbsoluteLong, false) => c(12, 3, 0),
        (Ea::AbsoluteLong, true) => c(16, 4, 0),
    }
}

/// One operand of an instruction, as far as its timing depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Operand {
    /// An effective address. Register operands are `Dn` and `An`, an
    /// immediate extension word is `#<data>`, `ADDX`'s and `ABCD`'s `-(An)`
    /// are [`Ea::PreDecrement`], `CMPM`'s `(An)+` is [`Ea::PostIncrement`],
    /// and `MOVEP`'s `d16(An)` is [`Ea::Displacement`].
    Ea(Ea),
    /// A count in the instruction word: `ADDQ`'s and `SUBQ`'s data and a
    /// shift's count, 1 to 8, or `MOVEQ`'s value.
    Quick(u8),
    /// A `Bcc`, `BRA` or `BSR` displacement: in the instruction's low byte,
    /// or a word that follows it.
    Branch { word: bool },
    /// `DBcc`'s word displacement.
    Displacement,
    /// `MOVEM`'s register list: how many registers it names.
    Registers(u8),
    /// `TRAP`'s vector number.
    Vector,
    /// `CCR`.
    Ccr,
    /// `SR`.
    Sr,
    /// `USP`.
    Usp,
}

/// An instruction's cost, with each documented data-dependent case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Timing {
    /// The same whatever the data.
    Fixed(Cost),
    /// `Bcc`: the branch taken or not.
    Branch { taken: Cost, not_taken: Cost },
    /// `DBcc`: the condition true, so no loop; the counter not yet expired,
    /// so the branch is taken; or the counter expired. `condition_true` is
    /// `None` for `DBF`, whose condition never holds.
    DecrementBranch {
        condition_true: Option<Cost>,
        loops: Cost,
        expires: Cost,
    },
    /// `Scc` on a data register: the condition true or false.
    Set { holds: Cost, fails: Cost },
    /// `CHK` and `TRAPV`: no trap, or the trap's whole exception processing
    /// through to the handler's first instruction (Table 8-14).
    Trap { no_trap: Cost, trap: Cost },
    /// A shift or rotate whose count is in a data register: `base` plus 2
    /// clock periods per bit shifted. The count is the register modulo 64.
    ShiftByRegister { base: Cost },
    /// `MULU` and `MULS`: `base` plus 2 clock periods for each `n`, from 0
    /// to 16. For `MULU`, `n` is the number of ones in the source. For
    /// `MULS`, it is the number of `01` or `10` pairs in the source with a
    /// zero appended below it.
    Multiply { base: Cost },
    /// `DIVU` and `DIVS`. The manual gives `max` and says the best case is
    /// within 10% of it, but an overflow ends the instruction early, so the
    /// minimum is the safe `floor`. A zero divisor traps (Table 8-14).
    Divide {
        floor: Cost,
        max: Cost,
        by_zero: Cost,
    },
    /// A bit instruction on a data register, for which the manual gives only
    /// a maximum. The minimum is the safe `floor`.
    AtMost { floor: Cost, max: Cost },
}

impl Timing {
    /// The fewest and most clock periods with `wait_states` per bus cycle.
    #[must_use]
    pub fn bounds(self, wait_states: u8) -> (u32, u32) {
        let at = |cost: Cost| cost.clocks(wait_states);
        let range = |a: Cost, b: Cost| (at(a).min(at(b)), at(a).max(at(b)));
        match self {
            Timing::Fixed(cost) => (at(cost), at(cost)),
            Timing::Branch { taken, not_taken } => range(taken, not_taken),
            Timing::DecrementBranch {
                condition_true,
                loops,
                expires,
            } => {
                let (lo, hi) = range(loops, expires);
                match condition_true {
                    Some(t) => (lo.min(at(t)), hi.max(at(t))),
                    None => (lo, hi),
                }
            }
            Timing::Set { holds, fails } => range(holds, fails),
            Timing::Trap { no_trap, trap } => range(no_trap, trap),
            Timing::ShiftByRegister { base } => (at(base), at(base) + 2 * 63),
            Timing::Multiply { base } => (at(base), at(base) + 2 * 16),
            Timing::Divide {
                floor,
                max,
                by_zero,
            } => (at(floor), at(max).max(at(by_zero))),
            Timing::AtMost { floor, max } => (at(floor), at(max)),
        }
    }
}

/// Exception processing that no instruction causes itself (Table 8-14).
pub mod exception {
    use super::{Cost, c};

    /// A bus error.
    pub const BUS_ERROR: Cost = c(50, 4, 7);
    /// An address error.
    pub const ADDRESS_ERROR: Cost = c(50, 4, 7);
    /// An illegal instruction, including the `ILLEGAL` instruction.
    pub const ILLEGAL_INSTRUCTION: Cost = c(34, 4, 3);
    /// An interrupt, assuming a four-clock interrupt acknowledge cycle.
    pub const INTERRUPT: Cost = c(44, 5, 3);
    /// A privileged instruction in user mode.
    pub const PRIVILEGE_VIOLATION: Cost = c(34, 4, 3);
    /// From `RESET` and `HALT` being sampled negated to the first
    /// instruction.
    pub const RESET: Cost = c(40, 6, 0);
    /// Trace.
    pub const TRACE: Cost = c(34, 4, 3);
}

/// Table 8-2 (byte and word) and Table 8-3 (long): `MOVE` by source row and
/// destination column, both in Table 8-1's order. Destinations stop at
/// `(xxx).L`.
#[rustfmt::skip]
const MOVE_BW: [[Cost; 9]; 12] = [
    [c(4,1,0),  c(4,1,0),  c(8,1,1),  c(8,1,1),  c(8,1,1),  c(12,2,1), c(14,2,1), c(12,2,1), c(16,3,1)],
    [c(4,1,0),  c(4,1,0),  c(8,1,1),  c(8,1,1),  c(8,1,1),  c(12,2,1), c(14,2,1), c(12,2,1), c(16,3,1)],
    [c(8,2,0),  c(8,2,0),  c(12,2,1), c(12,2,1), c(12,2,1), c(16,3,1), c(18,3,1), c(16,3,1), c(20,4,1)],
    [c(8,2,0),  c(8,2,0),  c(12,2,1), c(12,2,1), c(12,2,1), c(16,3,1), c(18,3,1), c(16,3,1), c(20,4,1)],
    [c(10,2,0), c(10,2,0), c(14,2,1), c(14,2,1), c(14,2,1), c(18,3,1), c(20,3,1), c(18,3,1), c(22,4,1)],
    [c(12,3,0), c(12,3,0), c(16,3,1), c(16,3,1), c(16,3,1), c(20,4,1), c(22,4,1), c(20,4,1), c(24,5,1)],
    [c(14,3,0), c(14,3,0), c(18,3,1), c(18,3,1), c(18,3,1), c(22,4,1), c(24,4,1), c(22,4,1), c(26,5,1)],
    [c(12,3,0), c(12,3,0), c(16,3,1), c(16,3,1), c(16,3,1), c(20,4,1), c(22,4,1), c(20,4,1), c(24,5,1)],
    [c(16,4,0), c(16,4,0), c(20,4,1), c(20,4,1), c(20,4,1), c(24,5,1), c(26,5,1), c(24,5,1), c(28,6,1)],
    [c(12,3,0), c(12,3,0), c(16,3,1), c(16,3,1), c(16,3,1), c(20,4,1), c(22,4,1), c(20,4,1), c(24,5,1)],
    [c(14,3,0), c(14,3,0), c(18,3,1), c(18,3,1), c(18,3,1), c(22,4,1), c(24,4,1), c(22,4,1), c(26,5,1)],
    [c(8,2,0),  c(8,2,0),  c(12,2,1), c(12,2,1), c(12,2,1), c(16,3,1), c(18,3,1), c(16,3,1), c(20,4,1)],
];

#[rustfmt::skip]
const MOVE_L: [[Cost; 9]; 12] = [
    [c(4,1,0),  c(4,1,0),  c(12,1,2), c(12,1,2), c(12,1,2), c(16,2,2), c(18,2,2), c(16,2,2), c(20,3,2)],
    [c(4,1,0),  c(4,1,0),  c(12,1,2), c(12,1,2), c(12,1,2), c(16,2,2), c(18,2,2), c(16,2,2), c(20,3,2)],
    [c(12,3,0), c(12,3,0), c(20,3,2), c(20,3,2), c(20,3,2), c(24,4,2), c(26,4,2), c(24,4,2), c(28,5,2)],
    [c(12,3,0), c(12,3,0), c(20,3,2), c(20,3,2), c(20,3,2), c(24,4,2), c(26,4,2), c(24,4,2), c(28,5,2)],
    [c(14,3,0), c(14,3,0), c(22,3,2), c(22,3,2), c(22,3,2), c(26,4,2), c(28,4,2), c(26,4,2), c(30,5,2)],
    [c(16,4,0), c(16,4,0), c(24,4,2), c(24,4,2), c(24,4,2), c(28,5,2), c(30,5,2), c(28,5,2), c(32,6,2)],
    [c(18,4,0), c(18,4,0), c(26,4,2), c(26,4,2), c(26,4,2), c(30,5,2), c(32,5,2), c(30,5,2), c(34,6,2)],
    [c(16,4,0), c(16,4,0), c(24,4,2), c(24,4,2), c(24,4,2), c(28,5,2), c(30,5,2), c(28,5,2), c(32,6,2)],
    [c(20,5,0), c(20,5,0), c(28,5,2), c(28,5,2), c(28,5,2), c(32,6,2), c(34,6,2), c(32,6,2), c(36,7,2)],
    // The last cell prints 32(5/2); see the module documentation.
    [c(16,4,0), c(16,4,0), c(24,4,2), c(24,4,2), c(24,4,2), c(28,5,2), c(30,5,2), c(28,5,2), c(32,6,2)],
    [c(18,4,0), c(18,4,0), c(26,4,2), c(26,4,2), c(26,4,2), c(30,5,2), c(32,5,2), c(30,5,2), c(34,6,2)],
    [c(12,3,0), c(12,3,0), c(20,3,2), c(20,3,2), c(20,3,2), c(24,4,2), c(26,4,2), c(24,4,2), c(28,5,2)],
];

/// `MOVE` and `MOVEA` from Tables 8-2 and 8-3, or `None` for a destination
/// `MOVE` cannot write (PC-relative or immediate).
#[must_use]
pub fn move_cost(size: Size, source: Ea, destination: Ea) -> Option<Cost> {
    let table = if size == Size::L { &MOVE_L } else { &MOVE_BW };
    table[source as usize].get(destination as usize).copied()
}

/// Table 8-10's control-addressing columns: `(An)`, `(d16,An)`,
/// `(d8,An,Xn)`, `(xxx).W`, `(xxx).L`, `(d16,PC)` and `(d8,PC,Xn)`.
const fn control_column(ea: Ea) -> Option<usize> {
    Some(match ea {
        Ea::Indirect => 0,
        Ea::Displacement => 1,
        Ea::Indexed => 2,
        Ea::AbsoluteShort => 3,
        Ea::AbsoluteLong => 4,
        Ea::PcDisplacement => 5,
        Ea::PcIndexed => 6,
        _ => return None,
    })
}

#[rustfmt::skip]
const JMP: [Cost; 7] = [c(8,2,0),  c(10,2,0), c(14,2,0), c(10,2,0), c(12,3,0), c(10,2,0), c(14,2,0)];
#[rustfmt::skip]
const JSR: [Cost; 7] = [c(16,2,2), c(18,2,2), c(22,2,2), c(18,2,2), c(20,3,2), c(18,2,2), c(22,2,2)];
#[rustfmt::skip]
const LEA: [Cost; 7] = [c(4,1,0),  c(8,2,0),  c(12,2,0), c(8,2,0),  c(12,3,0), c(8,2,0),  c(12,2,0)];
#[rustfmt::skip]
const PEA: [Cost; 7] = [c(12,1,2), c(16,2,2), c(20,2,2), c(16,2,2), c(20,3,2), c(16,2,2), c(20,2,2)];

/// `MOVEM`'s fixed part (Table 8-10) by mode, before `n` registers at
/// [`movem_each`]. Memory to registers reads one more word than it moves.
const fn movem_base(to_registers: bool, ea: Ea) -> Option<Cost> {
    Some(match (to_registers, ea) {
        (true, Ea::Indirect | Ea::PostIncrement) => c(12, 3, 0),
        (true, Ea::Displacement | Ea::AbsoluteShort | Ea::PcDisplacement) => c(16, 4, 0),
        (true, Ea::Indexed | Ea::PcIndexed) => c(18, 4, 0),
        (true, Ea::AbsoluteLong) => c(20, 5, 0),
        (false, Ea::Indirect | Ea::PreDecrement) => c(8, 2, 0),
        (false, Ea::Displacement | Ea::AbsoluteShort) => c(12, 3, 0),
        (false, Ea::Indexed) => c(14, 3, 0),
        (false, Ea::AbsoluteLong) => c(16, 4, 0),
        _ => return None,
    })
}

/// What each register adds to a `MOVEM`: one bus cycle per word moved.
const fn movem_each(to_registers: bool, size: Size) -> Cost {
    match (to_registers, size) {
        (true, Size::L) => c(8, 2, 0),
        (true, _) => c(4, 1, 0),
        (false, Size::L) => c(8, 0, 2),
        (false, _) => c(4, 0, 1),
    }
}

/// The condition suffixes of `Bcc`, `DBcc` and `Scc`, besides `T` and `F`.
const CONDITIONS: [&str; 14] = [
    "HI", "LS", "CC", "CS", "NE", "EQ", "VC", "VS", "PL", "MI", "GE", "LT", "GT", "LE",
];

fn conditional<'a>(mnemonic: &'a str, prefix: &str) -> Option<&'a str> {
    mnemonic
        .strip_prefix(prefix)
        .filter(|cc| CONDITIONS.contains(cc) || *cc == "T" || *cc == "F")
}

fn is_shift(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "ASL" | "ASR" | "LSL" | "LSR" | "ROL" | "ROR" | "ROXL" | "ROXR"
    )
}

/// The cost of one instruction, from its upper-case mnemonic (as in
/// [`super::SET`]), size and operands in source order. Returns `None` for a
/// combination the 68000 cannot encode or section 8 does not price.
///
/// Privileged instructions are priced as executed in supervisor mode.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn timing(mnemonic: &str, size: Size, operands: &[Operand]) -> Option<Timing> {
    use Ea::{AddressRegister as An, DataRegister as Dn, Immediate as Imm};
    use Operand as O;

    let long = size == Size::L;
    let pick = |bw: Cost, l: Cost| if long { l } else { bw };
    let fixed = |cost: Cost| Some(Timing::Fixed(cost));
    // `**` in Table 8-4: a long operation into a register costs 8, not 6,
    // when its source is a register or immediate.
    let six_or_eight = |source: Ea| {
        if matches!(source, Dn | An | Imm) {
            c(8, 1, 0)
        } else {
            c(6, 1, 0)
        }
    };

    if let Some(cc) = conditional(mnemonic, "B") {
        let [O::Branch { word }] = operands else {
            return None;
        };
        // `BT` and `BF` are not instructions: those encodings are BRA and BSR.
        if cc == "T" || cc == "F" {
            return None;
        }
        let not_taken = if *word { c(12, 2, 0) } else { c(8, 1, 0) };
        return Some(Timing::Branch {
            taken: c(10, 2, 0),
            not_taken,
        });
    }
    if let Some(cc) = conditional(mnemonic, "DB").or(match mnemonic {
        "DBRA" => Some("F"),
        _ => None,
    }) {
        let [O::Ea(Dn), O::Displacement] = operands else {
            return None;
        };
        return Some(match cc {
            "T" => Timing::Fixed(c(12, 2, 0)),
            cc => Timing::DecrementBranch {
                condition_true: (cc != "F").then_some(c(12, 2, 0)),
                loops: c(10, 2, 0),
                expires: c(14, 3, 0),
            },
        });
    }
    if let Some(cc) = conditional(mnemonic, "S") {
        let [O::Ea(ea)] = operands else {
            return None;
        };
        return match (cc, ea) {
            ("T", Dn) => fixed(c(6, 1, 0)),
            ("F", Dn) => fixed(c(4, 1, 0)),
            (_, Dn) => Some(Timing::Set {
                holds: c(6, 1, 0),
                fails: c(4, 1, 0),
            }),
            (_, ea) if ea.is_memory() => fixed(c(8, 1, 1).plus(ea_time(*ea, Size::B))),
            _ => None,
        };
    }
    if is_shift(mnemonic) {
        let base = pick(c(6, 1, 0), c(8, 1, 0));
        return match operands {
            [O::Quick(n), O::Ea(Dn)] if (1..=8).contains(n) => {
                fixed(base.plus(c(2 * u16::from(*n), 0, 0)))
            }
            [O::Ea(Dn), O::Ea(Dn)] => Some(Timing::ShiftByRegister { base }),
            [O::Ea(ea)] if ea.is_memory() && size == Size::W => {
                fixed(c(8, 1, 1).plus(ea_time(*ea, Size::W)))
            }
            _ => None,
        };
    }

    match (mnemonic, operands) {
        // Tables 8-2 and 8-3.
        ("MOVE", [O::Ea(s), O::Ea(d)]) => move_cost(size, *s, *d).map(Timing::Fixed),
        ("MOVEA", [O::Ea(s), O::Ea(An)]) if size != Size::B => {
            move_cost(size, *s, An).map(Timing::Fixed)
        }

        // Table 8-4.
        ("ADD" | "ADDA" | "SUB" | "SUBA", [O::Ea(s), O::Ea(An)]) if size != Size::B => {
            fixed(pick(c(8, 1, 0), six_or_eight(*s)).plus(ea_time(*s, size)))
        }
        ("CMP" | "CMPA", [O::Ea(s), O::Ea(An)]) if size != Size::B => {
            fixed(c(6, 1, 0).plus(ea_time(*s, size)))
        }
        ("ADD" | "SUB" | "AND" | "OR", [O::Ea(s), O::Ea(Dn)]) => {
            fixed(pick(c(4, 1, 0), six_or_eight(*s)).plus(ea_time(*s, size)))
        }
        ("CMP", [O::Ea(s), O::Ea(Dn)]) => {
            fixed(pick(c(4, 1, 0), c(6, 1, 0)).plus(ea_time(*s, size)))
        }
        ("EOR", [O::Ea(Dn), O::Ea(Dn)]) => fixed(pick(c(4, 1, 0), c(8, 1, 0))),
        ("ADD" | "SUB" | "AND" | "OR" | "EOR", [O::Ea(Dn), O::Ea(d)]) if d.is_memory() => {
            fixed(pick(c(8, 1, 1), c(12, 1, 2)).plus(ea_time(*d, size)))
        }
        ("MULU" | "MULS", [O::Ea(s), O::Ea(Dn)]) => Some(Timing::Multiply {
            base: c(38, 1, 0).plus(ea_time(*s, Size::W)),
        }),
        ("DIVU" | "DIVS", [O::Ea(s), O::Ea(Dn)]) => {
            let ea = ea_time(*s, Size::W);
            let max = if mnemonic == "DIVU" { 140 } else { 158 };
            Some(Timing::Divide {
                floor: c(4, 1, 0).plus(ea),
                max: c(max, 1, 0).plus(ea),
                by_zero: c(38, 4, 3).plus(ea),
            })
        }

        // Table 8-5.
        ("ADDI" | "SUBI" | "ORI" | "EORI" | "ANDI", [O::Ea(Imm), O::Ea(Dn)]) => {
            fixed(pick(c(8, 2, 0), c(16, 3, 0)))
        }
        ("ADDI" | "SUBI" | "ORI" | "EORI" | "ANDI", [O::Ea(Imm), O::Ea(d)]) if d.is_memory() => {
            fixed(pick(c(12, 2, 1), c(20, 3, 2)).plus(ea_time(*d, size)))
        }
        ("CMPI", [O::Ea(Imm), O::Ea(Dn)]) => fixed(pick(c(8, 2, 0), c(14, 3, 0))),
        ("CMPI", [O::Ea(Imm), O::Ea(d)]) if d.is_memory() => {
            fixed(pick(c(8, 2, 0), c(12, 3, 0)).plus(ea_time(*d, size)))
        }
        ("ADDQ" | "SUBQ", [O::Quick(1..=8), O::Ea(Dn)]) => fixed(pick(c(4, 1, 0), c(8, 1, 0))),
        ("ADDQ" | "SUBQ", [O::Quick(1..=8), O::Ea(An)]) if size != Size::B => fixed(c(8, 1, 0)),
        ("ADDQ" | "SUBQ", [O::Quick(1..=8), O::Ea(d)]) if d.is_memory() => {
            fixed(pick(c(8, 1, 1), c(12, 1, 2)).plus(ea_time(*d, size)))
        }
        ("MOVEQ", [O::Quick(_), O::Ea(Dn)]) => fixed(c(4, 1, 0)),

        // Table 8-6.
        ("CLR" | "NEG" | "NEGX" | "NOT", [O::Ea(Dn)]) => fixed(pick(c(4, 1, 0), c(6, 1, 0))),
        ("CLR" | "NEG" | "NEGX" | "NOT", [O::Ea(d)]) if d.is_memory() => {
            fixed(pick(c(8, 1, 1), c(12, 1, 2)).plus(ea_time(*d, size)))
        }
        ("NBCD", [O::Ea(Dn)]) => fixed(c(6, 1, 0)),
        ("NBCD", [O::Ea(d)]) if d.is_memory() => fixed(c(8, 1, 1).plus(ea_time(*d, Size::B))),
        ("TAS", [O::Ea(Dn)]) => fixed(c(4, 1, 0)),
        ("TAS", [O::Ea(d)]) if d.is_memory() => fixed(c(10, 1, 1).plus(ea_time(*d, Size::B))),
        ("TST", [O::Ea(Dn)]) => fixed(c(4, 1, 0)),
        ("TST", [O::Ea(d)]) if d.is_memory() => fixed(c(4, 1, 0).plus(ea_time(*d, size))),

        // Table 8-8. A data-register source is dynamic, immediate static.
        ("BTST", [O::Ea(Dn), O::Ea(Dn)]) => fixed(c(6, 1, 0)),
        ("BTST", [O::Ea(Imm), O::Ea(Dn)]) => fixed(c(10, 2, 0)),
        ("BCHG" | "BSET" | "BCLR", [O::Ea(Dn), O::Ea(Dn)]) => Some(Timing::AtMost {
            floor: c(4, 1, 0),
            max: c(if mnemonic == "BCLR" { 10 } else { 8 }, 1, 0),
        }),
        ("BCHG" | "BSET" | "BCLR", [O::Ea(Imm), O::Ea(Dn)]) => Some(Timing::AtMost {
            floor: c(8, 2, 0),
            max: c(if mnemonic == "BCLR" { 14 } else { 12 }, 2, 0),
        }),
        ("BTST", [O::Ea(Dn), O::Ea(Imm)]) => fixed(c(10, 2, 0)),
        ("BTST", [O::Ea(Dn), O::Ea(d)]) if d.is_memory() => {
            fixed(c(4, 1, 0).plus(ea_time(*d, Size::B)))
        }
        ("BTST", [O::Ea(Imm), O::Ea(d)]) if d.is_memory() => {
            fixed(c(8, 2, 0).plus(ea_time(*d, Size::B)))
        }
        ("BCHG" | "BSET" | "BCLR", [O::Ea(Dn), O::Ea(d)]) if d.is_memory() => {
            fixed(c(8, 1, 1).plus(ea_time(*d, Size::B)))
        }
        ("BCHG" | "BSET" | "BCLR", [O::Ea(Imm), O::Ea(d)]) if d.is_memory() => {
            fixed(c(12, 2, 1).plus(ea_time(*d, Size::B)))
        }

        // Table 8-9; the conditional forms are handled above.
        ("BRA", [O::Branch { .. }]) => fixed(c(10, 2, 0)),
        ("BSR", [O::Branch { .. }]) => fixed(c(18, 2, 2)),

        // Table 8-10.
        ("JMP", [O::Ea(ea)]) => control_column(*ea).map(|i| Timing::Fixed(JMP[i])),
        ("JSR", [O::Ea(ea)]) => control_column(*ea).map(|i| Timing::Fixed(JSR[i])),
        ("LEA", [O::Ea(ea), O::Ea(An)]) => control_column(*ea).map(|i| Timing::Fixed(LEA[i])),
        ("PEA", [O::Ea(ea)]) => control_column(*ea).map(|i| Timing::Fixed(PEA[i])),
        ("MOVEM", [O::Ea(ea), O::Registers(n)]) if size != Size::B => movem_base(true, *ea)
            .map(|base| Timing::Fixed(base.plus(movem_each(true, size).times(*n)))),
        ("MOVEM", [O::Registers(n), O::Ea(ea)]) if size != Size::B => movem_base(false, *ea)
            .map(|base| Timing::Fixed(base.plus(movem_each(false, size).times(*n)))),

        // Table 8-11.
        ("ADDX" | "SUBX", [O::Ea(Dn), O::Ea(Dn)]) => fixed(pick(c(4, 1, 0), c(8, 1, 0))),
        ("ADDX" | "SUBX", [O::Ea(Ea::PreDecrement), O::Ea(Ea::PreDecrement)]) => {
            fixed(pick(c(18, 3, 1), c(30, 5, 2)))
        }
        ("CMPM", [O::Ea(Ea::PostIncrement), O::Ea(Ea::PostIncrement)]) => {
            fixed(pick(c(12, 3, 0), c(20, 5, 0)))
        }
        ("ABCD" | "SBCD", [O::Ea(Dn), O::Ea(Dn)]) => fixed(c(6, 1, 0)),
        ("ABCD" | "SBCD", [O::Ea(Ea::PreDecrement), O::Ea(Ea::PreDecrement)]) => fixed(c(18, 3, 1)),

        // Table 8-12.
        ("ANDI" | "EORI" | "ORI", [O::Ea(Imm), O::Ccr | O::Sr]) => fixed(c(20, 3, 0)),
        ("CHK", [O::Ea(s), O::Ea(Dn)]) => {
            let ea = ea_time(*s, Size::W);
            Some(Timing::Trap {
                no_trap: c(10, 1, 0).plus(ea),
                trap: c(40, 4, 3).plus(ea),
            })
        }
        ("MOVE", [O::Sr, O::Ea(Dn)]) => fixed(c(6, 1, 0)),
        ("MOVE", [O::Sr, O::Ea(d)]) if d.is_memory() => {
            fixed(c(8, 1, 1).plus(ea_time(*d, Size::W)))
        }
        ("MOVE", [O::Ea(s), O::Ccr | O::Sr]) if *s != An => {
            fixed(c(12, 2, 0).plus(ea_time(*s, Size::W)))
        }
        ("EXG", [O::Ea(Dn | An), O::Ea(Dn | An)]) => fixed(c(6, 1, 0)),
        ("EXT", [O::Ea(Dn)]) if size != Size::B => fixed(c(4, 1, 0)),
        ("LINK", [O::Ea(An), O::Ea(Imm)]) => fixed(c(16, 2, 2)),
        ("MOVE", [O::Usp, O::Ea(An)] | [O::Ea(An), O::Usp]) => fixed(c(4, 1, 0)),
        ("NOP", []) => fixed(c(4, 1, 0)),
        ("RESET", []) => fixed(c(132, 1, 0)),
        ("RTE" | "RTR", []) => fixed(c(20, 5, 0)),
        ("RTS", []) => fixed(c(16, 4, 0)),
        ("STOP", [O::Ea(Imm)]) => fixed(c(4, 0, 0)),
        ("SWAP", [O::Ea(Dn)]) => fixed(c(4, 1, 0)),
        ("TRAPV", []) => Some(Timing::Trap {
            no_trap: c(4, 1, 0),
            trap: c(34, 5, 3),
        }),
        ("UNLK", [O::Ea(An)]) => fixed(c(12, 3, 0)),

        // Table 8-13.
        ("MOVEP", [O::Ea(Dn), O::Ea(Ea::Displacement)]) => fixed(pick(c(16, 2, 2), c(24, 2, 4))),
        ("MOVEP", [O::Ea(Ea::Displacement), O::Ea(Dn)]) => fixed(pick(c(16, 4, 0), c(24, 6, 0))),

        // Table 8-14.
        ("TRAP", [O::Vector]) | ("ILLEGAL", []) => fixed(exception::ILLEGAL_INSTRUCTION),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOT_DN: [Ea; 11] = [
        Ea::AddressRegister,
        Ea::Indirect,
        Ea::PostIncrement,
        Ea::PreDecrement,
        Ea::Displacement,
        Ea::Indexed,
        Ea::AbsoluteShort,
        Ea::AbsoluteLong,
        Ea::PcDisplacement,
        Ea::PcIndexed,
        Ea::Immediate,
    ];

    fn fixed(mnemonic: &str, size: Size, operands: &[Operand]) -> Cost {
        match timing(mnemonic, size, operands) {
            Some(Timing::Fixed(cost)) => cost,
            other => panic!("{mnemonic} {operands:?}: {other:?}"),
        }
    }

    /// Every MOVE cell is the `Dn` row's cell plus the source's Table 8-1
    /// time: the manual's own arithmetic, which settles the misprinted cell.
    #[test]
    fn move_tables_are_the_dn_row_plus_the_source() {
        for (size, table) in [(Size::W, &MOVE_BW), (Size::L, &MOVE_L)] {
            for source in NOT_DN {
                for d in 0..9 {
                    let expected = table[0][d].plus(ea_time(source, size));
                    assert_eq!(
                        table[source as usize][d], expected,
                        "{size:?} {source:?} col {d}"
                    );
                }
            }
        }
    }

    /// No cell spends fewer clocks than its bus cycles take.
    #[test]
    fn every_cost_covers_its_bus_cycles() {
        let check = |cost: Cost, what: &str| {
            assert!(
                u32::from(cost.cycles) >= 4 * cost.accesses(),
                "{what}: {cost:?}"
            );
        };
        for table in [&MOVE_BW, &MOVE_L] {
            for row in table {
                for &cell in row {
                    check(cell, "MOVE");
                }
            }
        }
        for table in [&JMP, &JSR, &LEA, &PEA] {
            for &cell in table {
                check(cell, "Table 8-10");
            }
        }
        for to in [true, false] {
            for size in [Size::W, Size::L] {
                check(movem_each(to, size), "MOVEM per register");
                for ea in Ea::ALL {
                    if let Some(base) = movem_base(to, ea) {
                        check(base, "MOVEM");
                    }
                }
            }
        }
    }

    #[test]
    fn table_8_1() {
        assert_eq!(ea_time(Ea::PreDecrement, Size::B), c(6, 1, 0));
        assert_eq!(ea_time(Ea::Indexed, Size::L), c(14, 3, 0));
        assert_eq!(ea_time(Ea::AbsoluteLong, Size::W), c(12, 3, 0));
        assert_eq!(ea_time(Ea::Immediate, Size::L), c(8, 2, 0));
    }

    /// One cell from each table, as printed.
    #[test]
    fn manual_cells() {
        use Ea::*;
        use Operand::{Ea as E, Quick, Registers};
        let cases: &[(&str, Size, &[Operand], Cost)] = &[
            ("MOVE", Size::W, &[E(Indexed), E(AbsoluteLong)], c(26, 5, 1)),
            (
                "MOVE",
                Size::L,
                &[E(Immediate), E(PreDecrement)],
                c(20, 3, 2),
            ),
            (
                "MOVEA",
                Size::L,
                &[E(AbsoluteLong), E(AddressRegister)],
                c(20, 5, 0),
            ),
            (
                "ADD",
                Size::L,
                &[E(DataRegister), E(DataRegister)],
                c(8, 1, 0),
            ),
            ("ADD", Size::L, &[E(Indirect), E(DataRegister)], c(14, 3, 0)),
            (
                "ADDA",
                Size::W,
                &[E(Displacement), E(AddressRegister)],
                c(16, 3, 0),
            ),
            (
                "CMPA",
                Size::L,
                &[E(DataRegister), E(AddressRegister)],
                c(6, 1, 0),
            ),
            (
                "EOR",
                Size::L,
                &[E(DataRegister), E(DataRegister)],
                c(8, 1, 0),
            ),
            (
                "SUB",
                Size::B,
                &[E(DataRegister), E(PostIncrement)],
                c(12, 2, 1),
            ),
            (
                "CMPI",
                Size::L,
                &[E(Immediate), E(DataRegister)],
                c(14, 3, 0),
            ),
            (
                "ORI",
                Size::L,
                &[E(Immediate), E(DataRegister)],
                c(16, 3, 0),
            ),
            ("CMPI", Size::L, &[E(Immediate), E(Indirect)], c(20, 5, 0)),
            ("SUBQ", Size::W, &[Quick(1), E(AddressRegister)], c(8, 1, 0)),
            ("ADDQ", Size::L, &[Quick(8), E(Indirect)], c(20, 3, 2)),
            ("CLR", Size::L, &[E(DataRegister)], c(6, 1, 0)),
            ("TST", Size::L, &[E(AbsoluteLong)], c(20, 5, 0)),
            ("LSL", Size::L, &[Quick(8), E(DataRegister)], c(24, 1, 0)),
            ("ROR", Size::W, &[E(Indirect)], c(12, 2, 1)),
            (
                "BTST",
                Size::B,
                &[E(Immediate), E(DataRegister)],
                c(10, 2, 0),
            ),
            (
                "BSET",
                Size::B,
                &[E(DataRegister), E(Indirect)],
                c(12, 2, 1),
            ),
            ("JSR", Size::W, &[E(AbsoluteLong)], c(20, 3, 2)),
            (
                "LEA",
                Size::L,
                &[E(PcIndexed), E(AddressRegister)],
                c(12, 2, 0),
            ),
            (
                "MOVEM",
                Size::L,
                &[Registers(3), E(PreDecrement)],
                c(32, 2, 6),
            ),
            (
                "MOVEM",
                Size::W,
                &[E(AbsoluteLong), Registers(2)],
                c(28, 7, 0),
            ),
            (
                "ADDX",
                Size::L,
                &[E(PreDecrement), E(PreDecrement)],
                c(30, 5, 2),
            ),
            (
                "CMPM",
                Size::B,
                &[E(PostIncrement), E(PostIncrement)],
                c(12, 3, 0),
            ),
            ("MOVE", Size::W, &[Operand::Sr, E(Indirect)], c(12, 2, 1)),
            ("MOVE", Size::W, &[E(Indirect), Operand::Sr], c(16, 3, 0)),
            ("ORI", Size::W, &[E(Immediate), Operand::Ccr], c(20, 3, 0)),
            (
                "LINK",
                Size::W,
                &[E(AddressRegister), E(Immediate)],
                c(16, 2, 2),
            ),
            ("RESET", Size::W, &[], c(132, 1, 0)),
            (
                "MOVEP",
                Size::L,
                &[E(DataRegister), E(Displacement)],
                c(24, 2, 4),
            ),
            ("TRAP", Size::W, &[Operand::Vector], c(34, 4, 3)),
        ];
        for (mnemonic, size, operands, cost) in cases {
            assert_eq!(
                fixed(mnemonic, *size, operands),
                *cost,
                "{mnemonic} {operands:?}"
            );
        }
    }

    /// The ten corrected cells, each as the module documentation lists.
    #[test]
    fn misprints_are_corrected() {
        use Ea::*;
        use Operand::{Ea as E, Quick, Registers};
        let cases: &[(&str, Size, &[Operand], Cost)] = &[
            (
                "MOVE",
                Size::L,
                &[E(PcDisplacement), E(AbsoluteLong)],
                c(32, 6, 2),
            ),
            (
                "MOVEM",
                Size::W,
                &[E(PcDisplacement), Registers(4)],
                c(32, 8, 0),
            ),
            (
                "MOVEM",
                Size::L,
                &[E(PostIncrement), Registers(4)],
                c(44, 11, 0),
            ),
            ("ADDQ", Size::W, &[Quick(1), E(AddressRegister)], c(8, 1, 0)),
            ("RTR", Size::W, &[], c(20, 5, 0)),
            (
                "MOVE",
                Size::W,
                &[E(DataRegister), Operand::Ccr],
                c(12, 2, 0),
            ),
            ("TAS", Size::B, &[E(Indirect)], c(14, 2, 1)),
            (
                "ANDI",
                Size::L,
                &[E(Immediate), E(DataRegister)],
                c(16, 3, 0),
            ),
            ("JMP", Size::W, &[E(PcIndexed)], c(14, 2, 0)),
            (
                "BTST",
                Size::B,
                &[E(DataRegister), E(Immediate)],
                c(10, 2, 0),
            ),
        ];
        for (mnemonic, size, operands, cost) in cases {
            assert_eq!(
                fixed(mnemonic, *size, operands),
                *cost,
                "{mnemonic} {operands:?}"
            );
        }
    }

    #[test]
    fn data_dependent_cases() {
        use Ea::*;
        use Operand::{Branch, Displacement as Disp, Ea as E};
        assert_eq!(
            timing("BNE", Size::W, &[Branch { word: false }]),
            Some(Timing::Branch {
                taken: c(10, 2, 0),
                not_taken: c(8, 1, 0)
            })
        );
        assert_eq!(
            timing("BRA", Size::W, &[Branch { word: true }]).map(|t| t.bounds(0)),
            Some((10, 10))
        );
        assert_eq!(timing("BT", Size::W, &[Branch { word: true }]), None);
        let dbf = timing("DBRA", Size::W, &[E(DataRegister), Disp]);
        assert_eq!(dbf, timing("DBF", Size::W, &[E(DataRegister), Disp]));
        assert_eq!(dbf.map(|t| t.bounds(0)), Some((10, 14)));
        assert_eq!(
            timing("DBEQ", Size::W, &[E(DataRegister), Disp]).map(|t| t.bounds(0)),
            Some((10, 14))
        );
        assert_eq!(
            timing("ST", Size::B, &[E(DataRegister)]).map(|t| t.bounds(0)),
            Some((6, 6))
        );
        assert_eq!(
            timing("SNE", Size::B, &[E(DataRegister)]).map(|t| t.bounds(0)),
            Some((4, 6))
        );
        assert_eq!(
            timing("SNE", Size::B, &[E(Indirect)]).map(|t| t.bounds(0)),
            Some((12, 12))
        );
        // ASR.L D0,D1: 8 + 2n for n from 0 to 63.
        assert_eq!(
            timing("ASR", Size::L, &[E(DataRegister), E(DataRegister)]).map(|t| t.bounds(0)),
            Some((8, 134))
        );
        // MULU (A0),D0: 38 + 2n + 4, n up to 16.
        assert_eq!(
            timing("MULU", Size::W, &[E(Indirect), E(DataRegister)]).map(|t| t.bounds(0)),
            Some((42, 74))
        );
        // DIVS #n,D0: the floor is its two reads; the most is 158 + 4.
        assert_eq!(
            timing("DIVS", Size::W, &[E(Immediate), E(DataRegister)]).map(|t| t.bounds(0)),
            Some((8, 162))
        );
        // With enough wait states, a zero divisor's seven bus cycles cost
        // more than the slowest divide's two.
        assert_eq!(
            timing("DIVU", Size::W, &[E(DataRegister), E(DataRegister)]).map(|t| t.bounds(30)),
            Some((34, 248))
        );
        assert_eq!(
            timing("BCLR", Size::B, &[E(Immediate), E(DataRegister)]).map(|t| t.bounds(0)),
            Some((8, 14))
        );
        assert_eq!(
            timing("CHK", Size::W, &[E(DataRegister), E(DataRegister)]).map(|t| t.bounds(0)),
            Some((10, 40))
        );
        assert_eq!(
            timing("TRAPV", Size::W, &[]).map(|t| t.bounds(0)),
            Some((4, 34))
        );
    }

    #[test]
    fn unencodable_combinations_have_no_timing() {
        use Ea::*;
        use Operand::{Ea as E, Quick};
        assert_eq!(
            timing("MOVE", Size::W, &[E(DataRegister), E(Immediate)]),
            None
        );
        assert_eq!(
            timing("MOVE", Size::W, &[E(DataRegister), E(PcDisplacement)]),
            None
        );
        assert_eq!(
            timing("MOVEA", Size::B, &[E(DataRegister), E(AddressRegister)]),
            None
        );
        assert_eq!(timing("ADDQ", Size::W, &[Quick(9), E(DataRegister)]), None);
        assert_eq!(timing("JMP", Size::W, &[E(PostIncrement)]), None);
        assert_eq!(timing("LSL", Size::L, &[E(Indirect)]), None);
        assert_eq!(timing("NOPE", Size::W, &[]), None);
    }
}
