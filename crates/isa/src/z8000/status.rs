//! Z8000 status-flag effects, by mnemonic.
//!
//! Source: Zilog, *Z8000 CPU Technical Manual* (January 1983), the "Flags"
//! section of each instruction's description in chapter 6, and the condition
//! codes on PDF p. 72. Distilled in `reference/by-topic/cpu-z8000/`.
//!
//! Masks use the flags' bits in the low byte of the Flag and Control Word
//! (Figure 2-6, PDF p. 28): C, Z, S, P/V, DA and H in bits 7 to 2.

/// Carry.
pub const C: u8 = 0x80;
/// Zero.
pub const Z: u8 = 0x40;
/// Sign.
pub const S: u8 = 0x20;
/// Parity or overflow.
pub const PV: u8 = 0x10;
/// Decimal adjust.
pub const DA: u8 = 0x08;
/// Half carry.
pub const H: u8 = 0x04;
/// Every flag.
pub const ALL: u8 = C | Z | S | PV | DA | H;

/// The flags a condition code tests. The low three bits choose the test and
/// bit 3 negates it, so a code and its negation read the same flags.
///
/// ```
/// use isa198x::z8000::status::{S, PV, Z, condition_reads};
/// // GT, code 1010: Z OR (S XOR V).
/// assert_eq!(condition_reads(0b1010), Z | S | PV);
/// ```
#[must_use]
pub const fn condition_reads(cc: u8) -> u8 {
    match cc & 7 {
        // LT, GE: S XOR V.
        1 => S | PV,
        // LE, GT: Z OR (S XOR V).
        2 => Z | S | PV,
        // ULE, UGT: C OR Z.
        3 => C | Z,
        // OV, NOV (PE, PO).
        4 => PV,
        // MI, PL.
        5 => S,
        // Z, NZ.
        6 => Z,
        // C, NC.
        7 => C,
        // F, T.
        _ => 0,
    }
}

/// What an instruction does to the flags. The output masks are disjoint, and
/// a flag in none of them keeps its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusEffects {
    /// Flags the instruction uses as data: a carry added in, a rotate
    /// through carry, `DAB`'s adjustment, or flags it saves. A condition-code
    /// operand's flags are [`condition_reads`].
    pub read: u8,
    /// Flags set from the result, or loaded from memory, the stack or a
    /// register.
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
    pub mnemonic: &'static str,
    pub effects: StatusEffects,
    /// Whether it takes a condition-code operand, whose flags it also reads.
    pub condition: bool,
    /// The PDF page of its "Flags" section.
    pub page: u16,
}

#[allow(clippy::too_many_arguments)]
const fn row(
    page: u16,
    mnemonic: &'static str,
    read: u8,
    calculated: u8,
    cleared: u8,
    set: u8,
    undefined: u8,
    condition: bool,
) -> Row {
    Row {
        mnemonic,
        effects: StatusEffects::new(read, calculated, cleared, set, undefined),
        condition,
        page,
    }
}

/// The flag effects of `mnemonic` (any case), with its size suffix, plus the
/// flags of its condition code when it takes one.
///
/// `LDCTL`, `LDCTLB`, `SETFLG`, `RESFLG` and `COMFLG` depend on their
/// operands: see [`control_effects`] and [`flag_effects`].
///
/// One figure differs from the page: `IND`, `INDB`, `SIND` and `SINDB` print
/// Z as unaffected, where every other block input instruction, and Leventhal,
/// *Z8000 Assembly Language Programming* (1980), Table 3-5, have it
/// undefined.
///
/// ```
/// use isa198x::z8000::status::{self, status_effects};
/// // ADC adds the carry in and sets C, Z, S and V from the result.
/// let adc = status_effects("ADC", None).unwrap();
/// assert_eq!(adc.read, status::C);
/// assert_eq!(adc.calculated, status::C | status::Z | status::S | status::PV);
/// // JP NZ reads Z.
/// assert_eq!(status_effects("JP", Some(0b1110)).unwrap().read, status::Z);
/// ```
#[must_use]
pub fn status_effects(mnemonic: &str, cc: Option<u8>) -> Option<StatusEffects> {
    let row = ROWS
        .iter()
        .find(|r| r.mnemonic.eq_ignore_ascii_case(mnemonic))?;
    let mut effects = row.effects;
    if row.condition {
        effects.read |= condition_reads(cc?);
    }
    Some(effects)
}

/// A control register `LDCTL` or `LDCTLB` moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// The Flag and Control Word, whose low byte holds the flags.
    Fcw,
    /// `FLAGS`, the FCW's low byte, moved by `LDCTLB`.
    Flags,
    /// `REFRESH`, `PSAPSEG`, `PSAPOFF`, `NSPSEG` or `NSPOFF`.
    Other,
}

/// `LDCTL` and `LDCTLB` (PDF pp. 133–137): loading the FCW or `FLAGS` loads
/// every flag, storing either reads every flag, and the other control
/// registers leave the flags alone.
#[must_use]
pub const fn control_effects(register: Control, into_control: bool) -> StatusEffects {
    match (register, into_control) {
        (Control::Fcw | Control::Flags, true) => StatusEffects::new(0, ALL, 0, 0, 0),
        (Control::Fcw | Control::Flags, false) => StatusEffects::new(ALL, 0, 0, 0, 0),
        (Control::Other, _) => StatusEffects::NONE,
    }
}

/// `SETFLG`, `RESFLG` and `COMFLG` (PDF pp. 85, 181, 200), naming `flags`
/// from C, Z, S and P/V: they set, clear or complement just those. `COMFLG`
/// leaves H undefined.
#[must_use]
pub fn flag_effects(mnemonic: &str, flags: u8) -> Option<StatusEffects> {
    let flags = flags & (C | Z | S | PV);
    Some(match mnemonic.to_ascii_uppercase().as_str() {
        "SETFLG" => StatusEffects::new(0, 0, 0, flags, 0),
        "RESFLG" => StatusEffects::new(0, 0, flags, 0, 0),
        "COMFLG" => StatusEffects::new(flags, flags, 0, 0, H),
        _ => return None,
    })
}

/// Every instruction in chapter 6 but the five above.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    row(74, "ADC", C, C | Z | S | PV, 0, 0, 0, false),
    row(74, "ADCB", C, C | Z | S | PV | H, DA, 0, 0, false),
    row(75, "ADD", 0, C | Z | S | PV, 0, 0, 0, false),
    row(75, "ADDB", 0, C | Z | S | PV | H, DA, 0, 0, false),
    row(75, "ADDL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(77, "AND", 0, Z | S, 0, 0, 0, false),
    row(77, "ANDB", 0, Z | S | PV, 0, 0, 0, false),
    row(79, "BIT", 0, Z, 0, 0, 0, false),
    row(79, "BITB", 0, Z, 0, 0, 0, false),
    row(81, "CALL", 0, 0, 0, 0, 0, false),
    row(82, "CALR", 0, 0, 0, 0, 0, false),
    row(83, "CLR", 0, 0, 0, 0, 0, false),
    row(83, "CLRB", 0, 0, 0, 0, 0, false),
    row(84, "COM", 0, Z | S, 0, 0, 0, false),
    row(84, "COMB", 0, Z | S | PV, 0, 0, 0, false),
    row(86, "CP", 0, C | Z | S | PV, 0, 0, 0, false),
    row(86, "CPB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(86, "CPL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(89, "CPD", 0, Z | PV, 0, 0, C | S, true),
    row(89, "CPDB", 0, Z | PV, 0, 0, C | S, true),
    row(90, "CPDR", 0, Z | PV, 0, 0, C | S, true),
    row(90, "CPDRB", 0, Z | PV, 0, 0, C | S, true),
    row(91, "CPI", 0, Z | PV, 0, 0, C | S, true),
    row(91, "CPIB", 0, Z | PV, 0, 0, C | S, true),
    row(93, "CPIR", 0, Z | PV, 0, 0, C | S, true),
    row(93, "CPIRB", 0, Z | PV, 0, 0, C | S, true),
    row(95, "CPSD", 0, C | Z | S | PV, 0, 0, 0, true),
    row(95, "CPSDB", 0, C | Z | S | PV, 0, 0, 0, true),
    row(96, "CPSDR", 0, C | Z | S | PV, 0, 0, 0, true),
    row(96, "CPSDRB", 0, C | Z | S | PV, 0, 0, 0, true),
    row(98, "CPSI", 0, C | Z | S | PV, 0, 0, 0, true),
    row(98, "CPSIB", 0, C | Z | S | PV, 0, 0, 0, true),
    row(100, "CPSIR", 0, C | Z | S | PV, 0, 0, 0, true),
    row(100, "CPSIRB", 0, C | Z | S | PV, 0, 0, 0, true),
    row(102, "DAB", C | DA | H, C | Z | S, 0, 0, 0, false),
    row(104, "DEC", 0, Z | S | PV, 0, 0, 0, false),
    row(104, "DECB", 0, Z | S | PV, 0, 0, 0, false),
    row(105, "DI", 0, 0, 0, 0, 0, false),
    row(106, "DIV", 0, C | Z | S | PV, 0, 0, 0, false),
    row(106, "DIVL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(109, "DJNZ", 0, 0, 0, 0, 0, false),
    row(109, "DBJNZ", 0, 0, 0, 0, 0, false),
    row(110, "EI", 0, 0, 0, 0, 0, false),
    row(111, "EX", 0, 0, 0, 0, 0, false),
    row(111, "EXB", 0, 0, 0, 0, 0, false),
    row(112, "EXTSB", 0, 0, 0, 0, 0, false),
    row(112, "EXTS", 0, 0, 0, 0, 0, false),
    row(112, "EXTSL", 0, 0, 0, 0, 0, false),
    row(113, "HALT", 0, 0, 0, 0, 0, false),
    row(114, "IN", 0, 0, 0, 0, 0, false),
    row(114, "INB", 0, 0, 0, 0, 0, false),
    row(114, "SIN", 0, 0, 0, 0, 0, false),
    row(114, "SINB", 0, 0, 0, 0, 0, false),
    row(115, "INC", 0, Z | S | PV, 0, 0, 0, false),
    row(115, "INCB", 0, Z | S | PV, 0, 0, 0, false),
    row(116, "IND", 0, PV, 0, 0, Z, false),
    row(116, "INDB", 0, PV, 0, 0, Z, false),
    row(116, "SIND", 0, PV, 0, 0, Z, false),
    row(116, "SINDB", 0, PV, 0, 0, Z, false),
    row(117, "INDR", 0, 0, 0, PV, Z, false),
    row(117, "INDRB", 0, 0, 0, PV, Z, false),
    row(117, "SINDR", 0, 0, 0, PV, Z, false),
    row(117, "SINDRB", 0, 0, 0, PV, Z, false),
    row(119, "INI", 0, PV, 0, 0, Z, false),
    row(119, "INIB", 0, PV, 0, 0, Z, false),
    row(119, "SINI", 0, PV, 0, 0, Z, false),
    row(119, "SINIB", 0, PV, 0, 0, Z, false),
    row(120, "INIR", 0, 0, 0, PV, Z, false),
    row(120, "INIRB", 0, 0, 0, PV, Z, false),
    row(120, "SINIR", 0, 0, 0, PV, Z, false),
    row(120, "SINIRB", 0, 0, 0, PV, Z, false),
    row(122, "IRET", 0, C | Z | S | PV | DA | H, 0, 0, 0, false),
    row(123, "JP", 0, 0, 0, 0, 0, true),
    row(124, "JR", 0, 0, 0, 0, 0, true),
    row(125, "LD", 0, 0, 0, 0, 0, false),
    row(125, "LDB", 0, 0, 0, 0, 0, false),
    row(125, "LDL", 0, 0, 0, 0, 0, false),
    row(130, "LDA", 0, 0, 0, 0, 0, false),
    row(132, "LDAR", 0, 0, 0, 0, 0, false),
    row(140, "LDD", 0, PV, 0, 0, Z, false),
    row(140, "LDDB", 0, PV, 0, 0, Z, false),
    row(141, "LDDR", 0, 0, 0, PV, Z, false),
    row(141, "LDDRB", 0, 0, 0, PV, Z, false),
    row(143, "LDI", 0, PV, 0, 0, Z, false),
    row(143, "LDIB", 0, PV, 0, 0, Z, false),
    row(144, "LDIR", 0, 0, 0, PV, Z, false),
    row(144, "LDIRB", 0, 0, 0, PV, Z, false),
    row(146, "LDK", 0, 0, 0, 0, 0, false),
    row(147, "LDM", 0, 0, 0, 0, 0, false),
    row(149, "LDPS", 0, C | Z | S | PV | DA | H, 0, 0, 0, false),
    row(151, "LDR", 0, 0, 0, 0, 0, false),
    row(151, "LDRB", 0, 0, 0, 0, 0, false),
    row(151, "LDRL", 0, 0, 0, 0, 0, false),
    row(153, "MBIT", 0, S, 0, 0, Z, false),
    row(154, "MREQ", 0, Z | S, 0, 0, 0, false),
    row(156, "MRES", 0, 0, 0, 0, 0, false),
    row(157, "MSET", 0, 0, 0, 0, 0, false),
    row(158, "MULT", 0, C | Z | S, PV, 0, 0, false),
    row(158, "MULTL", 0, C | Z | S, PV, 0, 0, false),
    row(161, "NEG", 0, C | Z | S | PV, 0, 0, 0, false),
    row(161, "NEGB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(162, "NOP", 0, 0, 0, 0, 0, false),
    row(163, "OR", 0, Z | S, 0, 0, 0, false),
    row(163, "ORB", 0, Z | S | PV, 0, 0, 0, false),
    row(165, "OTDR", 0, 0, 0, PV, Z, false),
    row(165, "OTDRB", 0, 0, 0, PV, Z, false),
    row(165, "SOTDR", 0, 0, 0, PV, Z, false),
    row(165, "SOTDRB", 0, 0, 0, PV, Z, false),
    row(167, "OTIR", 0, 0, 0, PV, Z, false),
    row(167, "OTIRB", 0, 0, 0, PV, Z, false),
    row(167, "SOTIR", 0, 0, 0, PV, Z, false),
    row(167, "SOTIRB", 0, 0, 0, PV, Z, false),
    row(171, "OUT", 0, 0, 0, 0, 0, false),
    row(171, "OUTB", 0, 0, 0, 0, 0, false),
    row(171, "SOUT", 0, 0, 0, 0, 0, false),
    row(171, "SOUTB", 0, 0, 0, 0, 0, false),
    row(172, "OUTD", 0, PV, 0, 0, Z, false),
    row(172, "OUTDB", 0, PV, 0, 0, Z, false),
    row(172, "SOUTD", 0, PV, 0, 0, Z, false),
    row(172, "SOUTDB", 0, PV, 0, 0, Z, false),
    row(173, "OUTI", 0, PV, 0, 0, Z, false),
    row(173, "OUTIB", 0, PV, 0, 0, Z, false),
    row(173, "SOUTI", 0, PV, 0, 0, Z, false),
    row(173, "SOUTIB", 0, PV, 0, 0, Z, false),
    row(175, "POP", 0, 0, 0, 0, 0, false),
    row(175, "POPL", 0, 0, 0, 0, 0, false),
    row(177, "PUSH", 0, 0, 0, 0, 0, false),
    row(177, "PUSHL", 0, 0, 0, 0, 0, false),
    row(179, "RES", 0, 0, 0, 0, 0, false),
    row(179, "RESB", 0, 0, 0, 0, 0, false),
    row(182, "RET", 0, 0, 0, 0, 0, true),
    row(183, "RL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(183, "RLB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(184, "RLC", C, C | Z | S | PV, 0, 0, 0, false),
    row(184, "RLCB", C, C | Z | S | PV, 0, 0, 0, false),
    row(185, "RLDB", 0, Z, 0, 0, S, false),
    row(187, "RR", 0, C | Z | S | PV, 0, 0, 0, false),
    row(187, "RRB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(188, "RRC", C, C | Z | S | PV, 0, 0, 0, false),
    row(188, "RRCB", C, C | Z | S | PV, 0, 0, 0, false),
    row(189, "RRDB", 0, Z, 0, 0, S, false),
    row(191, "SBC", C, C | Z | S | PV, 0, 0, 0, false),
    row(191, "SBCB", C, C | Z | S | PV | H, 0, DA, 0, false),
    row(192, "SC", C | Z | S | PV | DA | H, C | Z | S | PV | DA | H, 0, 0, 0, false),
    row(194, "SDA", 0, C | Z | S | PV, 0, 0, 0, false),
    row(194, "SDAB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(194, "SDAL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(196, "SDL", 0, C | Z | S, 0, 0, PV, false),
    row(196, "SDLB", 0, C | Z | S, 0, 0, PV, false),
    row(196, "SDLL", 0, C | Z | S, 0, 0, PV, false),
    row(198, "SET", 0, 0, 0, 0, 0, false),
    row(198, "SETB", 0, 0, 0, 0, 0, false),
    row(201, "SLA", 0, C | Z | S | PV, 0, 0, 0, false),
    row(201, "SLAB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(201, "SLAL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(203, "SLL", 0, C | Z | S, 0, 0, PV, false),
    row(203, "SLLB", 0, C | Z | S, 0, 0, PV, false),
    row(203, "SLLL", 0, C | Z | S, 0, 0, PV, false),
    row(205, "SRA", 0, C | Z | S, PV, 0, 0, false),
    row(205, "SRAB", 0, C | Z | S, PV, 0, 0, false),
    row(205, "SRAL", 0, C | Z | S, PV, 0, 0, false),
    row(207, "SRL", 0, C | Z | S, 0, 0, PV, false),
    row(207, "SRLB", 0, C | Z | S, 0, 0, PV, false),
    row(207, "SRLL", 0, C | Z | S, 0, 0, PV, false),
    row(209, "SUB", 0, C | Z | S | PV, 0, 0, 0, false),
    row(209, "SUBB", 0, C | Z | S | PV | H, 0, DA, 0, false),
    row(209, "SUBL", 0, C | Z | S | PV, 0, 0, 0, false),
    row(211, "TCC", 0, 0, 0, 0, 0, true),
    row(211, "TCCB", 0, 0, 0, 0, 0, true),
    row(212, "TEST", 0, Z | S, 0, 0, 0, false),
    row(212, "TESTB", 0, Z | S | PV, 0, 0, 0, false),
    row(212, "TESTL", 0, Z | S, 0, 0, PV, false),
    row(214, "TRDB", 0, PV, 0, 0, Z, false),
    row(215, "TRDRB", 0, 0, 0, PV, Z, false),
    row(217, "TRIB", 0, PV, 0, 0, Z, false),
    row(219, "TRIRB", 0, 0, 0, PV, Z, false),
    row(221, "TRTDB", 0, Z | PV, 0, 0, 0, false),
    row(222, "TRTDRB", 0, Z | PV, 0, 0, 0, false),
    row(224, "TRTIB", 0, Z | PV, 0, 0, 0, false),
    row(226, "TRTIRB", 0, Z | PV, 0, 0, 0, false),
    row(228, "TSET", 0, S, 0, 0, 0, false),
    row(228, "TSETB", 0, S, 0, 0, 0, false),
    row(230, "XOR", 0, Z | S, 0, 0, 0, false),
    row(230, "XORB", 0, Z | S | PV, 0, 0, 0, false),
];

#[cfg(test)]
mod tests {
    use super::*;

    const SPECIAL: [&str; 5] = ["LDCTL", "LDCTLB", "SETFLG", "RESFLG", "COMFLG"];

    /// Every instruction with a cycle figure has flag effects.
    #[test]
    fn every_timed_instruction_has_effects() {
        for r in super::super::timing::ROWS {
            if SPECIAL.contains(&r.mnemonic) {
                continue;
            }
            assert!(
                status_effects(r.mnemonic, Some(8)).is_some(),
                "{}",
                r.mnemonic
            );
        }
        for r in ROWS {
            assert!(!SPECIAL.contains(&r.mnemonic), "{}", r.mnemonic);
            let e = r.effects;
            assert_eq!(e.calculated & e.cleared, 0, "{}", r.mnemonic);
            assert_eq!(e.calculated & (e.set | e.undefined), 0, "{}", r.mnemonic);
            assert_eq!(e.cleared & (e.set | e.undefined), 0, "{}", r.mnemonic);
            assert_eq!(e.set & e.undefined, 0, "{}", r.mnemonic);
            assert_eq!((e.read | e.written()) & !ALL, 0, "{}", r.mnemonic);
            let twice = ROWS.iter().filter(|o| o.mnemonic == r.mnemonic).count();
            assert_eq!(twice, 1, "{}", r.mnemonic);
        }
    }

    /// PDF p. 72's table, one code at a time.
    #[test]
    fn condition_codes() {
        let table: [(u8, u8); 16] = [
            (0b0000, 0),
            (0b1000, 0),
            (0b0110, Z),
            (0b1110, Z),
            (0b0111, C),
            (0b1111, C),
            (0b1101, S),
            (0b0101, S),
            (0b0100, PV),
            (0b1100, PV),
            (0b1001, S | PV),
            (0b0001, S | PV),
            (0b1010, Z | S | PV),
            (0b0010, Z | S | PV),
            (0b1011, C | Z),
            (0b0011, C | Z),
        ];
        for (cc, flags) in table {
            assert_eq!(condition_reads(cc), flags, "{cc:04b}");
        }
        // An instruction with a condition code needs one to say what it reads.
        assert_eq!(status_effects("RET", None), None);
        let tcc = status_effects("TCC", Some(0b0111)).expect("documented");
        assert_eq!((tcc.read, tcc.written()), (C, 0));
    }

    /// The flags each instruction uses as data, from its description: the
    /// carry ADC and SBC take in, the carry RLC and RRC rotate through,
    /// DAB's carry, half carry and decimal-adjust flag, and the FCW that SC
    /// saves. Leventhal has no column for these, so the list is pinned.
    #[test]
    fn reads_follow_the_descriptions() {
        let reads: Vec<(&str, u8)> = ROWS
            .iter()
            .filter(|r| r.effects.read != 0)
            .map(|r| (r.mnemonic, r.effects.read))
            .collect();
        assert_eq!(
            reads,
            [
                ("ADC", C),
                ("ADCB", C),
                ("DAB", C | DA | H),
                ("RLC", C),
                ("RLCB", C),
                ("RRC", C),
                ("RRCB", C),
                ("SBC", C),
                ("SBCB", C),
                ("SC", ALL),
            ]
        );
    }

    #[test]
    fn operand_dependent_instructions() {
        assert_eq!(control_effects(Control::Fcw, true).calculated, ALL);
        assert_eq!(control_effects(Control::Flags, false).read, ALL);
        assert_eq!(control_effects(Control::Other, true), StatusEffects::NONE);
        assert_eq!(
            flag_effects("SETFLG", C | Z).expect("documented").set,
            C | Z
        );
        assert_eq!(flag_effects("RESFLG", S).expect("documented").cleared, S);
        let com = flag_effects("COMFLG", PV).expect("documented");
        assert_eq!((com.read, com.calculated, com.undefined), (PV, PV, H));
        // DA and H cannot be named.
        assert_eq!(flag_effects("SETFLG", DA | H).expect("documented").set, 0);
        assert_eq!(flag_effects("LD", C), None);
    }

    /// Leventhal, Osborne and Collins, *Z8000 Assembly Language Programming*
    /// (1980), Table 3-5, transcribed from the page images: its status
    /// columns, H D V P S Z C, where X means affected, 0 cleared, 1 set, U
    /// undefined and a blank unaffected. Its P and V columns are the one
    /// P/V flag.
    ///
    /// Where the two disagree, Zilog's explicit statement is kept. Each
    /// disagreement is listed here, and the test fails if one stops being a
    /// disagreement:
    ///
    /// - the string compares `CPSD`, `CPSI` and their repeats: Zilog
    ///   calculates C and S from the comparison; Leventhal leaves them
    ///   undefined;
    /// - `TEST`: Zilog leaves C unaffected, as MAME does; Leventhal marks it
    ///   affected. `TESTL`: Zilog leaves P/V undefined; Leventhal unaffected;
    /// - `SC`: Zilog loads every flag from the Program Status Area;
    ///   Leventhal marks none;
    /// - `DAB`'s V, unaffected in Zilog, and `MBIT`'s Z and `RLDB`'s and
    ///   `RRDB`'s S, undefined in Zilog: Leventhal has U, blank and X.
    #[test]
    fn leventhal_agrees() {
        let disagree: &[(&str, &str)] = &[
            ("CPSD", "CS"),
            ("CPSDB", "CS"),
            ("CPSDR", "CS"),
            ("CPSDRB", "CS"),
            ("CPSI", "CS"),
            ("CPSIB", "CS"),
            ("CPSIR", "CS"),
            ("CPSIRB", "CS"),
            ("TEST", "C"),
            ("TESTB", "C"),
            ("TESTL", "CV"),
            ("SC", "HDVSZC"),
            ("DAB", "V"),
            ("MBIT", "Z"),
            ("RLDB", "S"),
            ("RRDB", "S"),
        ];
        let mut checked = 0;
        for &(mnemonic, columns) in LEVENTHAL {
            let Some(e) = status_effects(mnemonic, Some(8)) else {
                continue;
            };
            let c: Vec<char> = columns.chars().collect();
            let pv = if c[2] == '.' { c[3] } else { c[2] };
            let theirs = [
                ('H', H, c[0]),
                ('D', DA, c[1]),
                ('V', PV, pv),
                ('S', S, c[4]),
                ('Z', Z, c[5]),
                ('C', C, c[6]),
            ];
            let mut differing = String::new();
            for (name, bit, symbol) in theirs {
                let ours = if e.undefined & bit != 0 {
                    'U'
                } else if e.cleared & bit != 0 {
                    '0'
                } else if e.set & bit != 0 {
                    '1'
                } else if e.calculated & bit != 0 {
                    'X'
                } else {
                    '.'
                };
                // X means affected, which a flag set every time also is.
                if !(ours == symbol || symbol == 'X' && ours == '1') {
                    differing.push(name);
                }
            }
            let expected = disagree
                .iter()
                .find(|d| d.0 == mnemonic)
                .map_or("", |d| d.1);
            let sorted = |s: &str| {
                let mut v: Vec<char> = s.chars().collect();
                v.sort_unstable();
                v
            };
            assert_eq!(
                sorted(&differing),
                sorted(expected),
                "{mnemonic}: Leventhal {columns}, ours {e:?}"
            );
            checked += 1;
        }
        assert!(checked > 170, "{checked}");
    }

    /// Table 3-5's status columns, H D V P S Z C, one row per mnemonic.
    #[rustfmt::skip]
    const LEVENTHAL: &[(&str, &str)] = &[
        ("ADC", "..X.XXX"),
        ("ADCB", "X0X.XXX"),
        ("ADD", "..X.XXX"),
        ("ADDB", "X0X.XXX"),
        ("ADDL", "..X.XXX"),
        ("AND", "....XX."),
        ("ANDB", "...XXX."),
        ("BIT", ".....X."),
        ("BITB", ".....X."),
        ("CALL", "......."),
        ("CALR", "......."),
        ("CLR", "......."),
        ("CLRB", "......."),
        ("COMFLG", "..XXXXX"),
        ("CP", "..X.XXX"),
        ("CPB", "..X.XXX"),
        ("CPD", "..X.UXU"),
        ("CPDB", "..X.UXU"),
        ("CPDR", "..X.UXU"),
        ("CPDRB", "..X.UXU"),
        ("CPI", "..X.UXU"),
        ("CPIB", "..X.UXU"),
        ("CPIR", "..X.UXU"),
        ("CPIRB", "..X.UXU"),
        ("CPL", "..X.XXX"),
        ("CPSD", "..X.UXU"),
        ("CPSDB", "..X.UXU"),
        ("CPSDR", "..X.UXU"),
        ("CPSDRB", "..X.UXU"),
        ("CPSI", "..X.UXU"),
        ("CPSIB", "..X.UXU"),
        ("CPSIR", "..X.UXU"),
        ("CPSIRB", "..X.UXU"),
        ("DAB", "...UXXX"),
        ("DBJNZ", "......."),
        ("DEC", "..X.XX."),
        ("DECB", "..X.XX."),
        ("DI", "......."),
        ("DIV", "..X.XXX"),
        ("DIVL", "..X.XXX"),
        ("DJNZ", "......."),
        ("EI", "......."),
        ("EX", "......."),
        ("EXB", "......."),
        ("EXTS", "......."),
        ("EXTSB", "......."),
        ("EXTSL", "......."),
        ("HALT", "......."),
        ("IN", "......."),
        ("INB", "......."),
        ("INC", "..X.XX."),
        ("INCB", "..X.XX."),
        ("IND", "..X..U."),
        ("INDB", "..X..U."),
        ("INDR", "..X..U."),
        ("INDRB", "..X..U."),
        ("INI", "..X..U."),
        ("INIB", "..X..U."),
        ("INIR", "..X..U."),
        ("INIRB", "..X..U."),
        ("IRET", "XXXXXXX"),
        ("JP", "......."),
        ("JR", "......."),
        ("LD", "......."),
        ("LDA", "......."),
        ("LDAR", "......."),
        ("LDB", "......."),
        ("LDD", "..X..U."),
        ("LDDB", "..X..U."),
        ("LDDR", "..1..U."),
        ("LDDRB", "..1..U."),
        ("LDI", "..X..U."),
        ("LDIB", "..X..U."),
        ("LDIR", "..1..U."),
        ("LDIRB", "..1..U."),
        ("LDK", "......."),
        ("LDL", "......."),
        ("LDM", "......."),
        ("LDPS", "XXXXXXX"),
        ("LDR", "......."),
        ("LDRB", "......."),
        ("LDRL", "......."),
        ("MBIT", "....X.."),
        ("MREQ", "....XX."),
        ("MRES", "......."),
        ("MSET", "......."),
        ("MULT", "..0.XXX"),
        ("MULTL", "..0.XXX"),
        ("NEG", "..X.XXX"),
        ("NEGB", "..X.XXX"),
        ("NOP", "......."),
        ("OR", "....XX."),
        ("ORB", "...XXX."),
        ("OTDR", "..X..U."),
        ("OTDRB", "..X..U."),
        ("OTIR", "..X..U."),
        ("OTIRB", "..X..U."),
        ("OUT", "......."),
        ("OUTB", "......."),
        ("OUTD", "..X..U."),
        ("OUTDB", "..X..U."),
        ("OUTI", "..X..U."),
        ("OUTIB", "..X..U."),
        ("POP", "......."),
        ("POPL", "......."),
        ("PUSH", "......."),
        ("PUSHL", "......."),
        ("RES", "......."),
        ("RESB", "......."),
        ("RESFLG", "..XXXXX"),
        ("RET", "......."),
        ("RL", "..X.XXX"),
        ("RLB", "..X.XXX"),
        ("RLC", "..X.XXX"),
        ("RLCB", "..X.XXX"),
        ("RLDB", "....XX."),
        ("RR", "..X.XXX"),
        ("RRB", "..X.XXX"),
        ("RRC", "..X.XXX"),
        ("RRCB", "..X.XXX"),
        ("RRDB", "....XX."),
        ("SBC", "..X.XXX"),
        ("SBCB", "X1X.XXX"),
        ("SC", "......."),
        ("SDA", "..X.XXX"),
        ("SDAB", "..X.XXX"),
        ("SDAL", "..X.XXX"),
        ("SDL", "..U.XXX"),
        ("SDLB", "..U.XXX"),
        ("SDLL", "..U.XXX"),
        ("SET", "......."),
        ("SETB", "......."),
        ("SETFLG", "..XXXXX"),
        ("SIN", "......."),
        ("SINB", "......."),
        ("SIND", "..X..U."),
        ("SINDB", "..X..U."),
        ("SINDR", "..X..U."),
        ("SINDRB", "..X..U."),
        ("SINI", "..X..U."),
        ("SINIB", "..X..U."),
        ("SINIR", "..X..U."),
        ("SINIRB", "..X..U."),
        ("SLA", "..X.XXX"),
        ("SLAB", "..X.XXX"),
        ("SLAL", "..X.XXX"),
        ("SLL", "..U.XXX"),
        ("SLLB", "..U.XXX"),
        ("SLLL", "..U.XXX"),
        ("SOTDR", "..X..U."),
        ("SOTDRB", "..X..U."),
        ("SOTIR", "..X..U."),
        ("SOTIRB", "..X..U."),
        ("SOUT", "......."),
        ("SOUTB", "......."),
        ("SOUTD", "..X..U."),
        ("SOUTDB", "..X..U."),
        ("SOUTI", "..X..U."),
        ("SOUTIB", "..X..U."),
        ("SRA", "..0.XXX"),
        ("SRAB", "..0.XXX"),
        ("SRAL", "..0.XXX"),
        ("SRL", "..U.XXX"),
        ("SRLB", "..U.XXX"),
        ("SRLL", "..U.XXX"),
        ("SUB", "..X.XXX"),
        ("SUBB", "X1X.XXX"),
        ("SUBL", "..X.XXX"),
        ("TCC", "......."),
        ("TCCB", "......."),
        ("TEST", "....XXX"),
        ("TESTB", "...XXXX"),
        ("TESTL", "....XXX"),
        ("TRDB", "..X..U."),
        ("TRDRB", "..1..U."),
        ("TRIB", "..X..U."),
        ("TRIRB", "..1..U."),
        ("TRTDB", "..X..X."),
        ("TRTDRB", "..X..X."),
        ("TRTIB", "..X..X."),
        ("TRTIRB", "..X..X."),
        ("TSET", "....X.."),
        ("TSETB", "....X.."),
        ("XCTL", "......."),
        ("XLDM", "......."),
        ("XOR", "....XX."),
        ("XORB", "...XXX."),
        ("COM", "....XX."),
        ("COMB", "...XXX."),
    ];
}
