//! CP1610 instruction timing, resolved from an opcode word.
//!
//! Source: General Instrument, *CP-1600 Microprocessor User's Manual* (May
//! 1975), the instruction set tables (PDF pp. 53–58) and the timing rule
//! before them (PDF p. 43). Distilled in `reference/by-topic/cpu-cp1610/`.
//!
//! The manual counts CPU cycles: microcycles of the four-phase clock, 400 ns
//! each at the rated speed. Each memory access can add wait cycles `W`, which
//! depend on the memory being accessed. The manual does not tabulate how many
//! accesses an instruction makes, but states the rule: "each instruction fetch
//! has an associated wait time as does each word of a multi word instruction.
//! If data is addressed during execution of an instruction, this additional
//! memory access also has an associated potential wait time." Its worked
//! example is `MVI@` from fast memory reading slow data: `8 + W + W`. So
//! [`Cost::accesses`] counts the words an instruction occupies plus the data
//! words it reads or writes, and [`Cost::total`] gives `C + W·M`.
//!
//! `SDBD` makes the instruction after it read two bytes of data instead of one
//! word. [`timing`] takes whether `SDBD` came first and gives the cost of the
//! instruction alone; `SDBD` has its own entry. The manual lists both parts for
//! an indirect read (`SDBD` 4, then 10) and the sum for an immediate one (14),
//! so the immediate instruction alone is 10 as well.

/// CPU cycles and memory accesses, the manual's base cycles and the accesses
/// that each take `W`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    /// CPU cycles, excluding wait cycles.
    pub cycles: u8,
    /// Memory accesses: words fetched plus data words read or written.
    pub accesses: u8,
}

impl Cost {
    const fn new(cycles: u8, accesses: u8) -> Self {
        Self { cycles, accesses }
    }

    /// Total CPU cycles with `wait_cycles` per memory access: `C + W·M`.
    ///
    /// ```
    /// use isa198x::cp1610::timing::{Timing, timing};
    /// // The manual's example: MVI@ R1,R0 is 8 cycles, plus W for its fetch
    /// // and W for its data. With W = 1 everywhere, 10.
    /// let Some(Timing::Fixed(cost)) = timing(0x288, false) else { panic!() };
    /// assert_eq!(cost.total(1), 10);
    /// ```
    #[must_use]
    pub const fn total(self, wait_cycles: u8) -> u32 {
        self.cycles as u32 + wait_cycles as u32 * self.accesses as u32
    }
}

/// The cost of one instruction, with each data-dependent case listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Timing {
    /// The same cost whatever the data.
    Fixed(Cost),
    /// A conditional branch: 9 cycles when the condition is true, 7 when it is
    /// false. `B` is always [`Timing::Fixed`] at the taken cost and `NOPP` at
    /// the not-taken cost, since their conditions are always true and always
    /// false. `BEXT`'s condition comes from outside the CPU.
    Branch { taken: Cost, not_taken: Cost },
}

impl Timing {
    /// The least and greatest cost.
    #[must_use]
    pub const fn bounds(self) -> (Cost, Cost) {
        match self {
            Timing::Fixed(c) => (c, c),
            Timing::Branch { taken, not_taken } => (not_taken, taken),
        }
    }
}

/// `SDBD`'s own cost (PDF p. 57).
pub const SDBD: Cost = Cost::new(4, 1);

/// The cost of the instruction whose first word is `word`, run after `SDBD`
/// when `sdbd` is true.
///
/// Returns `None` for a word outside the 10-bit decle space, and for anything
/// the manual does not give a cost for: `SDBD` before an instruction that
/// reads no data, before a direct or `@R6` address ("modes 0 and 6 are not
/// supported", PDF p. 57) or before `MVO`; and `MVO@` with the same register
/// as data and pointer when that register is R4–R7 ("not supported", PDF
/// p. 55). A jump's cost does not depend on its second word, so only its first
/// is needed.
#[must_use]
pub fn timing(word: u16, sdbd: bool) -> Option<Timing> {
    let fixed = |cycles, accesses| Some(Timing::Fixed(Cost::new(cycles, accesses)));
    if word > 0x3FF {
        return None;
    }
    if word >= 0x240 {
        return memory(word, sdbd);
    }
    if sdbd {
        return None;
    }
    match word {
        // HLT, SDBD, EIS, DIS, TCI, CLRC, SETC (PDF p. 56).
        0x000..=0x003 | 0x005..=0x007 => fixed(4, 1),
        // J, JE, JD, JSR, JSRE, JSRD: three words (PDF p. 56).
        0x004 => fixed(12, 3),
        // INCR, DECR, COMR, NEGR, ADCR (PDF p. 53); GSWD, NOP, SIN, RSWD
        // (PDF p. 56).
        0x008..=0x03F => fixed(6, 1),
        // Shifts: 6, plus 2 for a two-bit shift or a double SWAP (PDF p. 53).
        0x040..=0x07F => fixed(if word & 0x004 == 0 { 6 } else { 8 }, 1),
        // MOVR and TSTR take 1 more when the destination is R6 or R7, which
        // makes JR 7 (PDF p. 53). ADDR to XORR, CLRR among them, take 6.
        0x080..=0x0BF => fixed(if word & 0x006 == 0x006 { 7 } else { 6 }, 1),
        0x0C0..=0x1FF => fixed(6, 1),
        // Branches: the opcode and its displacement (PDF p. 54).
        _ => branch(word),
    }
}

/// A branch word, `0x200`–`0x23F`: bit 4 selects `BEXT`, and the low four bits
/// are its external condition or the condition code, whose bit 3 negates it.
fn branch(word: u16) -> Option<Timing> {
    let taken = Cost::new(9, 2);
    let not_taken = Cost::new(7, 2);
    Some(match (word & 0x010 != 0, word & 0x00F) {
        (false, 0x0) => Timing::Fixed(taken),
        (false, 0x8) => Timing::Fixed(not_taken),
        _ => Timing::Branch { taken, not_taken },
    })
}

/// A memory-referencing word, `0x240`–`0x3FF`: the family in bits 9–6, the
/// address mode `MMM` in bits 5–3 and the data register in bits 2–0.
fn memory(word: u16, sdbd: bool) -> Option<Timing> {
    let fixed = |cycles, accesses| Some(Timing::Fixed(Cost::new(cycles, accesses)));
    let store = word & 0x3C0 == 0x240;
    let mode = (word >> 3) & 7;
    let register = word & 7;
    match (store, mode, sdbd) {
        // MVO: two words, and one data write (PDF p. 55).
        (true, 0, false) => fixed(11, 3),
        (true, 4..=7, false) if register == mode => None,
        // MVO@, PSHR, MVOI: one word, and one data write (PDF pp. 55, 57).
        (true, _, false) => fixed(9, 2),
        (true, _, true) => None,
        // MVI to XOR, direct: two words, and one data read (PDF p. 55).
        (false, 0, false) => fixed(10, 3),
        // Through R6 the read pre-decrements, adding 3: PULR (PDF p. 55).
        (false, 6, false) => fixed(11, 2),
        // Indirect, and immediate through R7: one word, and one data read
        // (PDF pp. 55, 57).
        (false, _, false) => fixed(8, 2),
        (false, 0 | 6, true) => None,
        // After SDBD, two data reads (PDF pp. 57–58).
        (false, _, true) => fixed(10, 3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(word: u16, sdbd: bool) -> (u8, u8) {
        match timing(word, sdbd) {
            Some(Timing::Fixed(c)) => (c.cycles, c.accesses),
            other => panic!("{word:03X}: {other:?}"),
        }
    }

    /// One row per line of the manual's tables, read from the page images.
    #[test]
    fn the_manual_tables() {
        let rows: &[(&str, u16, u8)] = &[
            // PDF p. 53, register-register.
            ("MOVR R1,R2", 0x08A, 6),
            ("MOVR R1,R6", 0x08E, 7),
            ("TSTR R1", 0x089, 6),
            ("TSTR R7", 0x0BF, 7),
            ("JR R5", 0x0AF, 7),
            ("ADDR R1,R7", 0x0CF, 6),
            ("SUBR R1,R2", 0x10A, 6),
            ("CMPR R1,R2", 0x14A, 6),
            ("ANDR R1,R2", 0x18A, 6),
            ("XORR R1,R2", 0x1CA, 6),
            ("CLRR R3", 0x1DB, 6),
            ("INCR R1", 0x009, 6),
            ("DECR R1", 0x011, 6),
            ("COMR R1", 0x019, 6),
            ("NEGR R1", 0x021, 6),
            ("ADCR R1", 0x029, 6),
            // PDF p. 53, shifts.
            ("SWAP R1", 0x041, 6),
            ("SWAP R1,2", 0x045, 8),
            ("SLL R2", 0x04A, 6),
            ("SLL R2,2", 0x04E, 8),
            ("RLC R0,2", 0x054, 8),
            ("SLLC R3", 0x05B, 6),
            ("SLR R0,2", 0x064, 8),
            ("SAR R0", 0x068, 6),
            ("RRC R0,2", 0x074, 8),
            ("SARC R0", 0x078, 6),
            ("SARC R0,2", 0x07C, 8),
            // PDF p. 56, control.
            ("GSWD R2", 0x032, 6),
            ("NOP", 0x034, 6),
            ("SIN", 0x036, 6),
            ("RSWD R1", 0x039, 6),
            ("HLT", 0x000, 4),
            ("SDBD", 0x001, 4),
            ("EIS", 0x002, 4),
            ("DIS", 0x003, 4),
            ("TCI", 0x005, 4),
            ("CLRC", 0x006, 4),
            ("SETC", 0x007, 4),
            ("J", 0x004, 12),
            // PDF p. 55, direct and indirect.
            ("MVO R1,A", 0x241, 11),
            ("MVI A,R1", 0x281, 10),
            ("ADD A,R1", 0x2C1, 10),
            ("SUB A,R1", 0x301, 10),
            ("CMP A,R1", 0x341, 10),
            ("AND A,R1", 0x381, 10),
            ("XOR A,R1", 0x3C1, 10),
            ("MVO@ R1,R4", 0x261, 9),
            ("PSHR R1", 0x271, 9),
            ("MVI@ R4,R1", 0x2A1, 8),
            ("PULR R1", 0x2B1, 11),
            ("ADD@ R5,R1", 0x2E9, 8),
            ("ADD@ R6,R1", 0x2F1, 11),
            ("SUB@ R1,R2", 0x30A, 8),
            ("CMP@ R1,R2", 0x34A, 8),
            ("AND@ R1,R2", 0x38A, 8),
            ("XOR@ R1,R2", 0x3CA, 8),
            // PDF p. 57, immediate.
            ("MVOI R1", 0x279, 9),
            ("MVII R1", 0x2B9, 8),
            ("ADDI R1", 0x2F9, 8),
            ("SUBI R1", 0x339, 8),
            ("CMPI R1", 0x379, 8),
            ("ANDI R1", 0x3B9, 8),
            ("XORI R1", 0x3F9, 8),
        ];
        for &(name, word, cycles) in rows {
            assert_eq!(cost(word, false).0, cycles, "{name}");
        }
        // PDF p. 57: SDBD then an indirect read is 4 and 10. PDF p. 58: SDBD
        // then an immediate is 14 in all.
        for word in [0x28A, 0x2CA, 0x30A, 0x34A, 0x38A, 0x3CA] {
            assert_eq!(cost(word, true).0, 10, "{word:03X}");
        }
        for word in [0x2B9, 0x2F9, 0x339, 0x379, 0x3B9, 0x3F9] {
            assert_eq!(SDBD.cycles + cost(word, true).0, 14, "{word:03X}");
        }
    }

    /// PDF p. 54: every branch is 7/9, read as the manual's note in jzIntv's
    /// copy says, 7 when the condition is false and 9 when it is true.
    #[test]
    fn branches() {
        let range = Timing::Branch {
            taken: Cost::new(9, 2),
            not_taken: Cost::new(7, 2),
        };
        for cond in 1..16u16 {
            if cond != 8 {
                assert_eq!(timing(0x200 | cond, false), Some(range), "{cond}");
                assert_eq!(timing(0x220 | cond, false), Some(range), "{cond}");
            }
        }
        assert_eq!(cost(0x200, false), (9, 2), "B");
        assert_eq!(cost(0x220, false), (9, 2), "B backward");
        assert_eq!(cost(0x208, false), (7, 2), "NOPP");
        for e in 0..16u16 {
            assert_eq!(timing(0x210 | e, false), Some(range), "BEXT {e}");
        }
        assert_eq!(range.bounds(), (Cost::new(7, 2), Cost::new(9, 2)));
    }

    /// The manual's rule for accesses (PDF p. 43): every word of the
    /// instruction, plus every data word. Its worked example is MVI@, 8 + 2W.
    #[test]
    fn accesses_follow_the_manuals_rule() {
        assert_eq!(cost(0x288, false), (8, 2), "MVI@: fetch and data");
        assert_eq!(cost(0x09A, false).1, 1, "MOVR");
        assert_eq!(cost(0x004, false).1, 3, "J: three words");
        assert_eq!(cost(0x241, false).1, 3, "MVO: two words and a write");
        assert_eq!(cost(0x2B9, false).1, 2, "MVII: a word and its data");
        assert_eq!(cost(0x2B9, true).1, 3, "MVII after SDBD: two data words");
        assert_eq!(cost(0x28A, true).1, 3, "MVI@ after SDBD: two data reads");
        assert_eq!(SDBD.accesses, 1);
    }

    /// What the manual leaves out has no cost, and every other decle does.
    #[test]
    fn undocumented_cases_have_no_cost() {
        for word in 0..=0x3FFu16 {
            let mvo_self = word & 0x3C0 == 0x240 && {
                let (mode, register) = ((word >> 3) & 7, word & 7);
                mode >= 4 && mode == register
            };
            assert_eq!(timing(word, false).is_some(), !mvo_self, "{word:03X}");
            let sdbd_reads = word >= 0x280 && !matches!((word >> 3) & 7, 0 | 6);
            assert_eq!(
                timing(word, true).is_some(),
                sdbd_reads,
                "{word:03X} after SDBD"
            );
        }
        assert_eq!(timing(0x400, false), None);
        assert_eq!(timing(0x400, true), None);
    }

    /// An independent check against MAME's CP1610 core
    /// (`emulators/multi-system/mame/src/devices/cpu/cp1610/cp1610.cpp`):
    /// the cycles each handler charges, and the memory operations it makes
    /// (`cp1610_readop`, `cp1610_readmem16` and `cp1610_writemem16`) plus
    /// the opcode fetch in `execute_run`. MAME is implementation precedent,
    /// not a GI source; agreement with it is the check.
    ///
    /// MAME charges the instruction after `SDBD` together with `SDBD`
    /// itself, so those rows add [`SDBD`] to this crate's figure.
    #[test]
    fn mame_agrees() {
        // (handler, word, after SDBD, MAME cycles, MAME accesses)
        let rows: &[(&str, u16, bool, u8, u8)] = &[
            ("hlt", 0x000, false, 4, 1),
            ("eis", 0x002, false, 4, 1),
            ("dis", 0x003, false, 4, 1),
            ("do_jumps", 0x004, false, 12, 3),
            ("tci", 0x005, false, 4, 1),
            ("clrc", 0x006, false, 4, 1),
            ("incr", 0x009, false, 6, 1),
            ("decr", 0x011, false, 6, 1),
            ("comr", 0x019, false, 6, 1),
            ("negr", 0x021, false, 6, 1),
            ("adcr", 0x029, false, 6, 1),
            ("gswd", 0x031, false, 6, 1),
            ("nop", 0x035, false, 6, 1),
            ("sin", 0x037, false, 6, 1),
            ("rswd", 0x03A, false, 6, 1),
            ("swap", 0x041, false, 6, 1),
            ("dswap", 0x045, false, 8, 1),
            ("sll_1", 0x049, false, 6, 1),
            ("sll_2", 0x04D, false, 8, 1),
            ("rlc_1", 0x051, false, 6, 1),
            ("rlc_2", 0x055, false, 8, 1),
            ("sllc_1", 0x059, false, 6, 1),
            ("sllc_2", 0x05D, false, 8, 1),
            ("slr_1", 0x061, false, 6, 1),
            ("slr_2", 0x065, false, 8, 1),
            ("sar_1", 0x069, false, 6, 1),
            ("sar_2", 0x06D, false, 8, 1),
            ("rrc_1", 0x071, false, 6, 1),
            ("rrc_2", 0x075, false, 8, 1),
            ("sarc_1", 0x079, false, 6, 1),
            ("tstr", 0x092, false, 6, 1),
            ("tstr to R6", 0x0B6, false, 7, 1),
            ("movr", 0x08A, false, 6, 1),
            ("movr to R7", 0x08F, false, 7, 1),
            ("addr", 0x0CA, false, 6, 1),
            ("subr", 0x10A, false, 6, 1),
            ("cmpr", 0x14A, false, 6, 1),
            ("andr", 0x18A, false, 6, 1),
            ("xorr", 0x1CA, false, 6, 1),
            ("clrr", 0x1C9, false, 6, 1),
            ("b", 0x200, false, 9, 2),
            ("nopp", 0x208, false, 7, 2),
            ("mvo", 0x241, false, 11, 3),
            ("mvoat", 0x24A, false, 9, 2),
            ("mvoat_i", 0x262, false, 9, 2),
            ("mvoi", 0x279, false, 9, 2),
            ("mvi", 0x281, false, 10, 3),
            ("mviat", 0x28A, false, 8, 2),
            ("mviat_i", 0x2A2, false, 8, 2),
            ("pulr", 0x2B2, false, 11, 2),
            ("mvii", 0x2B9, false, 8, 2),
            ("add", 0x2C1, false, 10, 3),
            ("addat", 0x2CA, false, 8, 2),
            ("addat_i", 0x2E2, false, 8, 2),
            ("addat_d", 0x2F2, false, 11, 2),
            ("addi", 0x2F9, false, 8, 2),
            ("sub", 0x301, false, 10, 3),
            ("subat_d", 0x332, false, 11, 2),
            ("subi", 0x339, false, 8, 2),
            ("cmp", 0x341, false, 10, 3),
            ("cmpat", 0x34A, false, 8, 2),
            ("cmpi", 0x379, false, 8, 2),
            ("and", 0x381, false, 10, 3),
            ("andat_i", 0x3A2, false, 8, 2),
            ("andi", 0x3B9, false, 8, 2),
            ("xor", 0x3C1, false, 10, 3),
            ("xorat_d", 0x3F2, false, 11, 2),
            ("xori", 0x3F9, false, 8, 2),
            ("sdbd_mviat", 0x28A, true, 14, 4),
            ("sdbd_mviat_i", 0x2A2, true, 14, 4),
            ("sdbd_mvii", 0x2B9, true, 14, 4),
            ("sdbd_addat", 0x2CA, true, 14, 4),
            ("sdbd_addi", 0x2F9, true, 14, 4),
            ("sdbd_subat_i", 0x322, true, 14, 4),
            ("sdbd_subi", 0x339, true, 14, 4),
            ("sdbd_cmpat", 0x34A, true, 14, 4),
            ("sdbd_cmpi", 0x379, true, 14, 4),
            ("sdbd_andat", 0x38A, true, 14, 4),
            ("sdbd_andi", 0x3B9, true, 14, 4),
            ("sdbd_xorat_i", 0x3E2, true, 14, 4),
            ("sdbd_xori", 0x3F9, true, 14, 4),
        ];
        for &(handler, word, sdbd, cycles, accesses) in rows {
            let (c, a) = cost(word, sdbd);
            let (c, a) = if sdbd {
                (c + SDBD.cycles, a + SDBD.accesses)
            } else {
                (c, a)
            };
            assert_eq!((c, a), (cycles, accesses), "{handler}");
        }
        // Conditional branches: 9 taken, 7 not, and the displacement read.
        for (handler, word) in [("bc", 0x201u16), ("bnc", 0x209), ("besc", 0x20F)] {
            let (lo, hi) = timing(word, false).expect(handler).bounds();
            assert_eq!(
                ((lo.cycles, lo.accesses), (hi.cycles, hi.accesses)),
                ((7, 2), (9, 2)),
                "{handler}"
            );
        }
        // Where MAME differs, GI's table and jzIntv's reference agree with
        // each other: SETC is 4 like CLRC beside it, where MAME's `setc`
        // charges 6; and a two-bit SARC is 8 like every other two-bit shift,
        // where MAME's `sarc_2` charges 6. Both look like slips in MAME.
        assert_eq!(cost(0x007, false), (4, 1), "setc: MAME 6");
        assert_eq!(cost(0x07D, false), (8, 1), "sarc_2: MAME 6");
        // MAME prices SDBD before @R6 (`sdbd_*at_d`, 17), which GI says is
        // not supported, so it has no cost here.
        assert_eq!(timing(0x2B2, true), None);
    }
}
