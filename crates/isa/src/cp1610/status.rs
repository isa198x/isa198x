//! CP1610 status-flag effects, resolved from an opcode word.
//!
//! Source: General Instrument, *CP-1600 Microprocessor User's Manual* (May
//! 1975), the "STATUS CHANGE" column and the descriptions in the instruction
//! set tables (PDF pp. 53–58), read from the page images. Distilled in
//! `reference/by-topic/cpu-cp1610/`.
//!
//! The CP1610 has four status flags. Masks use the bit positions `RSWD` loads
//! them from and `GSWD` stores them to: "Bit 4 to C, Bit 5 to OV, Bit 6 to Z,
//! Bit 7 to S" (PDF p. 56). `GSWD` stores the same four again in bits 12–15.
//!
//! `SDBD` changes where an instruction's data comes from, not which flags it
//! sets, so the effects of a word are the same after it.

/// Carry.
pub const C: u8 = 0x10;
/// Overflow.
pub const OV: u8 = 0x20;
/// Zero.
pub const Z: u8 = 0x40;
/// Sign.
pub const S: u8 = 0x80;
/// Every status flag.
pub const ALL: u8 = S | Z | OV | C;

const SZ: u8 = S | Z;
const SZC: u8 = SZ | C;

/// What an instruction does to the status flags. The output masks are
/// disjoint, and a flag in none of them keeps its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusEffects {
    /// Flags the instruction takes in: the flags a branch tests, a carry or
    /// overflow rotated or added into the result, or all four when `GSWD`
    /// stores them.
    pub read: u8,
    /// Flags set from the result, or loaded by `RSWD`.
    pub calculated: u8,
    /// Flags always cleared to 0.
    pub cleared: u8,
    /// Flags always set to 1.
    pub set: u8,
}

impl StatusEffects {
    const NONE: Self = Self::new(0, 0, 0, 0);

    const fn new(read: u8, calculated: u8, cleared: u8, set: u8) -> Self {
        Self {
            read,
            calculated,
            cleared,
            set,
        }
    }

    /// Every flag that may change.
    #[must_use]
    pub const fn written(self) -> u8 {
        self.calculated | self.cleared | self.set
    }

    /// Every flag that keeps its incoming value.
    #[must_use]
    pub const fn preserved(self) -> u8 {
        ALL & !self.written()
    }
}

/// The documented status effects of the instruction whose first word is
/// `word`, or `None` for a word outside the 10-bit decle space and for `MVO@`
/// with the same register as data and pointer when that register is R4–R7,
/// which the manual says is not supported (PDF p. 55).
///
/// ```
/// use isa198x::cp1610::status::{self, status_effects};
/// // ADDR R1,R2 sets all four flags from its result.
/// let addr = status_effects(0x0CA).unwrap();
/// assert_eq!(addr.calculated, status::ALL);
/// // RLC R0 rotates the carry into bit 0, so it reads C as well.
/// let rlc = status_effects(0x050).unwrap();
/// assert_eq!((rlc.read, rlc.calculated), (status::C, status::S | status::Z | status::C));
/// ```
#[must_use]
pub fn status_effects(word: u16) -> Option<StatusEffects> {
    let calc = |bits| StatusEffects::new(0, bits, 0, 0);
    if word > 0x3FF {
        return None;
    }
    let two = word & 0x004 != 0;
    Some(match word {
        // CLRC and SETC (PDF p. 56).
        0x006 => StatusEffects::new(0, 0, C, 0),
        0x007 => StatusEffects::new(0, 0, 0, C),
        // HLT, SDBD, EIS, DIS, J and JSR, TCI.
        0x000..=0x005 => StatusEffects::NONE,
        // INCR, DECR, COMR: S, Z. NEGR: all four. ADCR adds the carry in.
        0x008..=0x01F => calc(SZ),
        0x020..=0x027 => calc(ALL),
        0x028..=0x02F => StatusEffects::new(C, ALL, 0, 0),
        // GSWD stores all four; NOP and SIN change none; RSWD loads all four.
        0x030..=0x033 => StatusEffects::new(ALL, 0, 0, 0),
        0x034..=0x037 => StatusEffects::NONE,
        0x038..=0x03F => calc(ALL),
        // Shifts (PDF p. 53). SWAP, SLL, SLR and SAR set S and Z.
        0x040..=0x04F | 0x060..=0x06F => calc(SZ),
        // RLC and RRC rotate through C, and through OV as well for two bits.
        0x050..=0x057 | 0x070..=0x077 if two => StatusEffects::new(C | OV, ALL, 0, 0),
        0x050..=0x057 | 0x070..=0x077 => StatusEffects::new(C, SZC, 0, 0),
        // SLLC and SARC shift out into C, and into OV as well for two bits.
        0x058..=0x05F | 0x078..=0x07F => calc(if two { ALL } else { SZC }),
        // MOVR (TSTR, JR) and ANDR, XORR (CLRR): S, Z. ADDR, SUBR, CMPR: all.
        0x080..=0x0BF | 0x180..=0x1FF => calc(SZ),
        0x0C0..=0x17F => calc(ALL),
        // Branches test flags and change none (PDF p. 54).
        0x200..=0x23F => StatusEffects::new(branch_reads(word), 0, 0, 0),
        // MVO, MVO@, PSHR, MVOI change no flags (PDF pp. 55, 57).
        0x240..=0x27F => {
            let (mode, register) = ((word >> 3) & 7, word & 7);
            if mode >= 4 && mode == register {
                return None;
            }
            StatusEffects::NONE
        }
        // MVI in every mode changes none; ADD, SUB, CMP set all four; AND,
        // XOR set S and Z.
        0x280..=0x2BF => StatusEffects::NONE,
        0x2C0..=0x37F => calc(ALL),
        _ => calc(SZ),
    })
}

/// The flags a branch word tests. Bit 4 selects `BEXT`, whose condition comes
/// from outside the CPU; otherwise the low three bits pick the condition and
/// bit 3 negates it.
const fn branch_reads(word: u16) -> u8 {
    if word & 0x010 != 0 {
        return 0;
    }
    match word & 7 {
        1 => C,
        2 => OV,
        3 => S,
        4 => Z,
        // S XOR OV.
        5 => S | OV,
        // Z OR (S XOR OV).
        6 => Z | S | OV,
        // C XOR S.
        7 => C | S,
        // B and NOPP.
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effects(word: u16) -> StatusEffects {
        status_effects(word).unwrap_or_else(|| panic!("{word:03X}"))
    }

    /// The manual's "STATUS CHANGE" column, one row per line, read from the
    /// page images. A blank column is no change.
    #[test]
    fn the_manual_tables() {
        let rows: &[(&str, u16, u8)] = &[
            // PDF p. 53, register-register.
            ("MOVR", 0x08A, SZ),
            ("TSTR", 0x089, SZ),
            ("JR", 0x0AF, SZ),
            ("ADDR", 0x0CA, ALL),
            ("SUBR", 0x10A, ALL),
            ("CMPR", 0x14A, ALL),
            ("ANDR", 0x18A, SZ),
            ("XORR", 0x1CA, SZ),
            ("CLRR", 0x1DB, SZ),
            ("INCR", 0x009, SZ),
            ("DECR", 0x011, SZ),
            ("COMR", 0x019, SZ),
            ("NEGR", 0x021, ALL),
            ("ADCR", 0x029, ALL),
            // PDF p. 53, shifts, once and twice.
            ("SWAP", 0x041, SZ),
            ("SWAP 2", 0x045, SZ),
            ("SLL", 0x049, SZ),
            ("SLL 2", 0x04D, SZ),
            ("RLC", 0x051, SZC),
            ("RLC 2", 0x055, ALL),
            ("SLLC", 0x059, SZC),
            ("SLLC 2", 0x05D, ALL),
            ("SLR", 0x061, SZ),
            ("SLR 2", 0x065, SZ),
            ("SAR", 0x069, SZ),
            ("SAR 2", 0x06D, SZ),
            ("RRC", 0x071, SZC),
            ("RRC 2", 0x075, ALL),
            ("SARC", 0x079, SZC),
            ("SARC 2", 0x07D, ALL),
            // PDF p. 56, control and jumps.
            ("GSWD", 0x031, 0),
            ("NOP", 0x034, 0),
            ("SIN", 0x036, 0),
            ("RSWD", 0x039, ALL),
            ("HLT", 0x000, 0),
            ("SDBD", 0x001, 0),
            ("EIS", 0x002, 0),
            ("DIS", 0x003, 0),
            ("J", 0x004, 0),
            ("TCI", 0x005, 0),
            ("CLRC", 0x006, C),
            ("SETC", 0x007, C),
            // PDF p. 55, direct and indirect.
            ("MVO", 0x241, 0),
            ("MVO@", 0x24A, 0),
            ("PSHR", 0x271, 0),
            ("MVI", 0x281, 0),
            ("MVI@", 0x28A, 0),
            ("PULR", 0x2B1, 0),
            ("ADD", 0x2C1, ALL),
            ("ADD@", 0x2CA, ALL),
            ("SUB", 0x301, ALL),
            ("SUB@", 0x30A, ALL),
            ("CMP", 0x341, ALL),
            ("CMP@", 0x34A, ALL),
            ("AND", 0x381, SZ),
            ("AND@", 0x38A, SZ),
            ("XOR", 0x3C1, SZ),
            ("XOR@", 0x3CA, SZ),
            // PDF p. 57, immediate.
            ("MVOI", 0x279, 0),
            ("MVII", 0x2B9, 0),
            ("ADDI", 0x2F9, ALL),
            ("SUBI", 0x339, ALL),
            ("CMPI", 0x379, ALL),
            ("ANDI", 0x3B9, SZ),
            ("XORI", 0x3F9, SZ),
        ];
        for &(name, word, changed) in rows {
            assert_eq!(effects(word).written(), changed, "{name}");
        }
        assert_eq!(effects(0x006).cleared, C, "CLRC");
        assert_eq!(effects(0x007).set, C, "SETC");
    }

    /// What each instruction takes in, from the manual's descriptions: the
    /// carry ADCR adds, the bits RLC and RRC rotate in ("using Carry as bit
    /// 16"; for two bits, "C as bit 17 and OV as bit 16"), and GSWD's store.
    /// SLLC and SARC shift out into C and OV without reading them.
    #[test]
    fn reads_follow_the_descriptions() {
        for (name, word, read) in [
            ("ADCR", 0x029u16, C),
            ("RLC", 0x050, C),
            ("RLC 2", 0x054, C | OV),
            ("RRC", 0x070, C),
            ("RRC 2", 0x074, C | OV),
            ("SLLC", 0x058, 0),
            ("SLLC 2", 0x05C, 0),
            ("SARC", 0x078, 0),
            ("SARC 2", 0x07C, 0),
            ("GSWD", 0x030, ALL),
            ("RSWD", 0x038, 0),
            ("ADDR", 0x0CA, 0),
        ] {
            assert_eq!(effects(word).read, read, "{name}");
        }
    }

    /// PDF p. 54: each branch's condition, and no branch writes a flag.
    #[test]
    fn branches_read_their_conditions() {
        let rows: [(&str, u16, u8); 16] = [
            ("B", 0x0, 0),
            ("BC", 0x1, C),
            ("BOV", 0x2, OV),
            ("BPL", 0x3, S),
            ("BEQ", 0x4, Z),
            ("BLT", 0x5, S | OV),
            ("BLE", 0x6, Z | S | OV),
            ("BUSC", 0x7, C | S),
            ("NOPP", 0x8, 0),
            ("BNC", 0x9, C),
            ("BNOV", 0xA, OV),
            ("BMI", 0xB, S),
            ("BNEQ", 0xC, Z),
            ("BGE", 0xD, S | OV),
            ("BGT", 0xE, Z | S | OV),
            ("BESC", 0xF, C | S),
        ];
        for (name, cond, read) in rows {
            for direction in [0x200, 0x220] {
                let e = effects(direction | cond);
                assert_eq!((e.read, e.written()), (read, 0), "{name}");
            }
        }
        for e in 0..16 {
            assert_eq!(effects(0x210 | e), StatusEffects::NONE, "BEXT {e}");
        }
    }

    /// Every decle has effects except the unsupported `MVO@` forms, and the
    /// masks never overlap or name a bit that is not a flag.
    #[test]
    fn every_word_is_covered_and_masks_are_disjoint() {
        for word in 0..=0x3FFu16 {
            let mvo_self = word & 0x3C0 == 0x240 && {
                let (mode, register) = ((word >> 3) & 7, word & 7);
                mode >= 4 && mode == register
            };
            let Some(e) = status_effects(word) else {
                assert!(mvo_self, "{word:03X}");
                continue;
            };
            assert!(!mvo_self, "{word:03X}");
            assert_eq!(e.calculated & e.cleared, 0, "{word:03X}");
            assert_eq!(e.calculated & e.set, 0, "{word:03X}");
            assert_eq!(e.cleared & e.set, 0, "{word:03X}");
            assert_eq!((e.read | e.written()) & !ALL, 0, "{word:03X}");
        }
        assert_eq!(status_effects(0x400), None);
        assert_eq!(effects(0x241).preserved(), ALL);
    }

    /// An independent check against MAME's CP1610 core
    /// (`emulators/multi-system/mame/src/devices/cpu/cp1610/cp1610.cpp`): the
    /// flags each handler clears and recomputes, and the flags it tests
    /// (`m_flags & C` and the like). MAME is implementation precedent, not a
    /// GI source; agreement with it is the check.
    ///
    /// Columns: handler, word, flags MAME reads, flags MAME writes.
    #[test]
    fn mame_agrees() {
        let rows: &[(&str, u16, u8, u8)] = &[
            ("clrc", 0x006, 0, C),
            ("setc", 0x007, 0, C),
            ("incr", 0x009, 0, SZ),
            ("decr", 0x011, 0, SZ),
            ("comr", 0x019, 0, SZ),
            ("negr", 0x021, 0, ALL),
            ("adcr", 0x029, C, ALL),
            ("gswd", 0x031, ALL, 0),
            ("rswd", 0x039, 0, ALL),
            ("swap", 0x041, 0, SZ),
            ("dswap", 0x045, 0, SZ),
            ("sll_1", 0x049, 0, SZ),
            ("sll_2", 0x04D, 0, SZ),
            ("rlc_1", 0x051, C, SZC),
            ("rlc_2", 0x055, C | OV, ALL),
            ("sllc_1", 0x059, 0, SZC),
            ("sllc_2", 0x05D, 0, ALL),
            ("slr_1", 0x061, 0, SZ),
            ("slr_2", 0x065, 0, SZ),
            ("sar_1", 0x069, 0, SZ),
            ("sar_2", 0x06D, 0, SZ),
            ("rrc_1", 0x071, C, SZC),
            ("rrc_2", 0x075, C | OV, ALL),
            ("sarc_1", 0x079, 0, SZC),
            ("sarc_2", 0x07D, 0, ALL),
            ("tstr", 0x092, 0, SZ),
            ("movr", 0x08A, 0, SZ),
            ("addr", 0x0CA, 0, ALL),
            ("subr", 0x10A, 0, ALL),
            ("cmpr", 0x14A, 0, ALL),
            ("andr", 0x18A, 0, SZ),
            ("xorr", 0x1CA, 0, SZ),
            ("clrr", 0x1C9, 0, SZ),
            ("b", 0x200, 0, 0),
            ("nopp", 0x208, 0, 0),
            ("bc", 0x201, C, 0),
            ("bnc", 0x209, C, 0),
            ("bov", 0x202, OV, 0),
            ("bnov", 0x20A, OV, 0),
            ("bpl", 0x203, S, 0),
            ("bmi", 0x20B, S, 0),
            ("bze", 0x204, Z, 0),
            ("bnze", 0x20C, Z, 0),
            ("blt", 0x205, S | OV, 0),
            ("bge", 0x20D, S | OV, 0),
            ("ble", 0x206, Z | S | OV, 0),
            ("bgt", 0x20E, Z | S | OV, 0),
            ("busc", 0x207, C | S, 0),
            ("besc", 0x20F, C | S, 0),
            ("hlt", 0x000, 0, 0),
            ("eis", 0x002, 0, 0),
            ("dis", 0x003, 0, 0),
            ("do_jumps", 0x004, 0, 0),
            ("tci", 0x005, 0, 0),
            ("nop", 0x034, 0, 0),
            ("sin", 0x036, 0, 0),
            ("mvo", 0x241, 0, 0),
            ("mvoat", 0x24A, 0, 0),
            ("mvoi", 0x279, 0, 0),
            ("mvi", 0x281, 0, 0),
            ("mviat", 0x28A, 0, 0),
            ("pulr", 0x2B2, 0, 0),
            ("mvii", 0x2B9, 0, 0),
            ("add", 0x2C1, 0, ALL),
            ("addat", 0x2CA, 0, ALL),
            ("addat_d", 0x2F2, 0, ALL),
            ("addi", 0x2F9, 0, ALL),
            ("sub", 0x301, 0, ALL),
            ("subi", 0x339, 0, ALL),
            ("cmp", 0x341, 0, ALL),
            ("cmpat_i", 0x362, 0, ALL),
            ("and", 0x381, 0, SZ),
            ("andat_d", 0x3B2, 0, SZ),
            ("xor", 0x3C1, 0, SZ),
            ("xori", 0x3F9, 0, SZ),
        ];
        for &(handler, word, read, written) in rows {
            let e = effects(word);
            assert_eq!((e.read, e.written()), (read, written), "{handler}");
        }
    }
}
