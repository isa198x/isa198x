//! Z8000 instruction timing, by mnemonic and operand shape.
//!
//! Source: Zilog, *Z8000 CPU Technical Manual* (January 1983), chapter 6. Each
//! instruction's description ends in a table of its forms, with "Cycles" for
//! the nonsegmented mode and for the segmented mode, which splits a direct or
//! indexed address into a short offset (one word) and a long offset (two
//! words). Every figure was read from the page images; each row cites its PDF
//! page. Distilled in `reference/by-topic/cpu-z8000/`.
//!
//! The figures are CPU clock cycles with no wait states. A system adds a cycle
//! each time WAIT is sampled low (§9.4.1), and the refresh controller inserts
//! its own transactions (chapter 8); neither is counted here.
//!
//! Four figures differ from the page, where it misprints and a second source
//! settles the value:
//!
//! | Form | Printed | Used | Second source |
//! |---|---|---|---|
//! | `DIVL RQd,@Rs` | 107 | 744 | MAME; and DIV's own `@Rs` row equals its register row |
//! | `DIVL RQd,address`, nonsegmented | 445 | 745 | MAME; and DIV's own direct row is its register row plus one |
//! | `PUSHL @Rd,address`, short offset | 13 | 21 | Leventhal, *Z8000 Assembly Language Programming* (1980), Table 3-6; and the indexed row's 21 |
//! | `PUSHL @Rd,RRs`, segmented | blank | 12 | Leventhal, Table 3-6 |

/// Which figure a [`Cost`] gives: the CPU's mode, and for a segmented direct
/// or indexed address, whether its offset is short or long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The Z8002, or a Z8001 in nonsegmented mode.
    Nonsegmented,
    /// Segmented, with a one-word (short offset) address.
    SegmentedShort,
    /// Segmented, with a two-word (long offset) address. Forms with no
    /// address cost the same short or long.
    SegmentedLong,
}

/// One form's cycles in each [`Model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    pub nonsegmented: u16,
    pub segmented_short: u16,
    pub segmented_long: u16,
}

impl Cost {
    /// The cycles in `model`.
    #[must_use]
    pub const fn get(self, model: Model) -> u16 {
        match model {
            Model::Nonsegmented => self.nonsegmented,
            Model::SegmentedShort => self.segmented_short,
            Model::SegmentedLong => self.segmented_long,
        }
    }
}

const fn cost(nonsegmented: u16, segmented_short: u16, segmented_long: u16) -> Cost {
    Cost {
        nonsegmented,
        segmented_short,
        segmented_long,
    }
}

/// What the `n` in a per-count cost counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Count {
    /// `LDM`'s registers, its `#n` operand.
    Registers,
    /// A static shift's bit positions, its `#b` operand. Zero costs the same
    /// as one.
    BitPositions,
    /// A dynamic shift's bit positions, read from a register at run time:
    /// up to `bits` either way. Zero costs the same as one.
    ShiftRegister { bits: u16 },
    /// The elements a repeating block instruction processes, at run time: 1
    /// to 65,536. Each interrupt it accepts adds 7 more, not counted here.
    Elements,
    /// How many times `MREQ` decrements its destination waiting for the bus,
    /// at run time: 0 if the request is not made, at most 65,535.
    Decrements,
    /// `HALT`'s 3-cycle periods before an interrupt arrives: no limit.
    HaltPeriods,
}

/// A form's cost, with each documented data-dependent case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Timing {
    /// The same whatever the data.
    Fixed(Cost),
    /// `JP cc` and `RET cc`: taken or not.
    Branch { taken: Cost, not_taken: Cost },
    /// A rotate by one bit or by two, its `#n` operand.
    Rotate { one: Cost, two: Cost },
    /// `base + each·n`, with `n` described by `count`.
    PerCount { base: Cost, each: u16, count: Count },
    /// `MULT` and `MULTL`: `normal + each·n`, where `n` is the number of 1
    /// bits in the low word of the multiplier (0 to 16), or `zero` when the
    /// multiplier is zero. `MULT` has `each` 0.
    Multiply { normal: Cost, each: u16, zero: Cost },
    /// `DIV` and `DIVL`: `normal`, or less for a zero divisor or an overflow.
    Divide {
        normal: Cost,
        by_zero: Cost,
        overflow: Cost,
    },
}

impl Timing {
    /// The fewest and most cycles in `model`, with `operand` the count an
    /// instruction states (a rotate's, a static shift's or `LDM`'s `#n`).
    /// The most is `None` when there is no limit. Returns `None` when a count
    /// the form needs is missing, or a rotate's count is not 1 or 2.
    #[must_use]
    pub fn bounds(self, model: Model, operand: Option<u32>) -> Option<(u32, Option<u32>)> {
        let at = |c: Cost| u32::from(c.get(model));
        Some(match self {
            Timing::Fixed(c) => (at(c), Some(at(c))),
            Timing::Branch { taken, not_taken } => {
                let (t, n) = (at(taken), at(not_taken));
                (t.min(n), Some(t.max(n)))
            }
            Timing::Rotate { one, two } => match operand? {
                1 => (at(one), Some(at(one))),
                2 => (at(two), Some(at(two))),
                _ => return None,
            },
            Timing::PerCount { base, each, count } => {
                let base = at(base);
                let each = u32::from(each);
                let (low, high) = match count {
                    Count::Registers => (operand?, Some(operand?)),
                    Count::BitPositions => (operand?.max(1), Some(operand?.max(1))),
                    Count::ShiftRegister { bits } => (1, Some(u32::from(bits))),
                    Count::Elements => (1, Some(65_536)),
                    Count::Decrements => (0, Some(65_535)),
                    Count::HaltPeriods => (0, None),
                };
                (base + each * low, high.map(|h| base + each * h))
            }
            Timing::Multiply { normal, each, zero } => {
                (at(zero), Some(at(normal) + u32::from(each) * 16))
            }
            Timing::Divide {
                normal, by_zero, ..
            } => (at(by_zero), Some(at(normal))),
        })
    }
}

/// An operand's shape, as the manual's syntax column writes it. Condition
/// codes, flags, interrupt types and control registers do not change a cost,
/// so they have no shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A register: `Rd`, `RRd`, `RQd`, a byte register, or a count register.
    Register,
    /// `@Rd`.
    Indirect,
    /// A direct address, a relative address or an I/O port.
    Direct,
    /// `addr(Rd)`.
    Indexed,
    /// `Rd(#disp)`.
    BaseAddress,
    /// `Rd(Rx)`.
    BaseIndexed,
    /// `#data`, `#n` or `#b`, in its own word or words.
    Immediate,
    /// `LDB`'s one-word form, with the byte in the opcode word.
    ShortImmediate,
}

/// One form of one instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Row {
    /// The mnemonic, with its size suffix: `ADD`, `ADDB`, `ADDL`.
    pub mnemonic: &'static str,
    /// The operands' shapes, in source order.
    pub operands: &'static [Shape],
    pub timing: Timing,
    /// The manual's PDF page.
    pub page: u16,
}

const fn row(page: u16, mnemonic: &'static str, operands: &'static [Shape], timing: Timing) -> Row {
    Row {
        mnemonic,
        operands,
        timing,
        page,
    }
}

/// The form with this mnemonic (any case) and these operand shapes.
///
/// ```
/// use isa198x::z8000::timing::{Model, Shape, timing};
/// // ADD R1,@R2: 7 cycles in either mode.
/// let add = timing("add", &[Shape::Register, Shape::Indirect]).unwrap();
/// assert_eq!(add.bounds(Model::Nonsegmented, None), Some((7, Some(7))));
/// // ADD R1,addr: 9 nonsegmented, 12 with a long segmented offset.
/// let add = timing("ADD", &[Shape::Register, Shape::Direct]).unwrap();
/// assert_eq!(add.bounds(Model::SegmentedLong, None), Some((12, Some(12))));
/// ```
#[must_use]
pub fn timing(mnemonic: &str, operands: &[Shape]) -> Option<Timing> {
    ROWS.iter()
        .find(|r| r.mnemonic.eq_ignore_ascii_case(mnemonic) && r.operands == operands)
        .map(|r| r.timing)
}

use Shape::{
    BaseAddress, BaseIndexed, Direct, Immediate, Indexed, Indirect, Register, ShortImmediate,
};

/// Every form in chapter 6, in the manual's order. The extended-processor
/// templates of §6.8 are left out: they describe an external EPU's cost.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    row(74, "ADC", &[Register, Register], Timing::Fixed(cost(5, 5, 5))),
    row(74, "ADCB", &[Register, Register], Timing::Fixed(cost(5, 5, 5))),
    row(75, "ADD", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(75, "ADDB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(75, "ADDL", &[Register, Register], Timing::Fixed(cost(8, 8, 8))),
    row(75, "ADD", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(75, "ADDB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(75, "ADDL", &[Register, Immediate], Timing::Fixed(cost(14, 14, 14))),
    row(75, "ADD", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(75, "ADDB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(75, "ADDL", &[Register, Indirect], Timing::Fixed(cost(14, 14, 14))),
    row(76, "ADD", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(76, "ADDB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(76, "ADDL", &[Register, Direct], Timing::Fixed(cost(15, 16, 18))),
    row(76, "ADD", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(76, "ADDB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(76, "ADDL", &[Register, Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(77, "AND", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(77, "ANDB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(77, "AND", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(77, "ANDB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(77, "AND", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(77, "ANDB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(77, "AND", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(77, "ANDB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(77, "AND", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(77, "ANDB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(79, "BIT", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(79, "BITB", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(79, "BIT", &[Indirect, Immediate], Timing::Fixed(cost(8, 8, 8))),
    row(79, "BITB", &[Indirect, Immediate], Timing::Fixed(cost(8, 8, 8))),
    row(79, "BIT", &[Direct, Immediate], Timing::Fixed(cost(10, 11, 13))),
    row(79, "BITB", &[Direct, Immediate], Timing::Fixed(cost(10, 11, 13))),
    row(79, "BIT", &[Indexed, Immediate], Timing::Fixed(cost(11, 11, 14))),
    row(79, "BITB", &[Indexed, Immediate], Timing::Fixed(cost(11, 11, 14))),
    row(80, "BIT", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(80, "BITB", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(81, "CALL", &[Indirect], Timing::Fixed(cost(10, 15, 15))),
    row(81, "CALL", &[Direct], Timing::Fixed(cost(12, 18, 20))),
    row(81, "CALL", &[Indexed], Timing::Fixed(cost(13, 18, 21))),
    row(82, "CALR", &[Direct], Timing::Fixed(cost(10, 15, 15))),
    row(83, "CLR", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(83, "CLRB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(83, "CLR", &[Indirect], Timing::Fixed(cost(8, 8, 8))),
    row(83, "CLRB", &[Indirect], Timing::Fixed(cost(8, 8, 8))),
    row(83, "CLR", &[Direct], Timing::Fixed(cost(11, 12, 14))),
    row(83, "CLRB", &[Direct], Timing::Fixed(cost(11, 12, 14))),
    row(83, "CLR", &[Indexed], Timing::Fixed(cost(12, 12, 15))),
    row(83, "CLRB", &[Indexed], Timing::Fixed(cost(12, 12, 15))),
    row(84, "COM", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(84, "COMB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(84, "COM", &[Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(84, "COMB", &[Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(84, "COM", &[Direct], Timing::Fixed(cost(15, 16, 18))),
    row(84, "COMB", &[Direct], Timing::Fixed(cost(15, 16, 18))),
    row(84, "COM", &[Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(84, "COMB", &[Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(85, "COMFLG", &[], Timing::Fixed(cost(7, 7, 7))),
    row(86, "CP", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(86, "CPB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(86, "CPL", &[Register, Register], Timing::Fixed(cost(8, 8, 8))),
    row(86, "CP", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(86, "CPB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(86, "CPL", &[Register, Immediate], Timing::Fixed(cost(14, 14, 14))),
    row(86, "CP", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(86, "CPB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(86, "CPL", &[Register, Indirect], Timing::Fixed(cost(14, 14, 14))),
    row(87, "CP", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(87, "CPB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(87, "CPL", &[Register, Direct], Timing::Fixed(cost(15, 16, 18))),
    row(87, "CP", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(87, "CPB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(87, "CPL", &[Register, Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(87, "CP", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(87, "CPB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(88, "CP", &[Direct, Immediate], Timing::Fixed(cost(14, 15, 17))),
    row(88, "CPB", &[Direct, Immediate], Timing::Fixed(cost(14, 15, 17))),
    row(88, "CP", &[Indexed, Immediate], Timing::Fixed(cost(15, 15, 18))),
    row(88, "CPB", &[Indexed, Immediate], Timing::Fixed(cost(15, 15, 18))),
    row(89, "CPD", &[Register, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(89, "CPDB", &[Register, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(90, "CPDR", &[Register, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(90, "CPDRB", &[Register, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(91, "CPI", &[Register, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(91, "CPIB", &[Register, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(93, "CPIR", &[Register, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(93, "CPIRB", &[Register, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(95, "CPSD", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(95, "CPSDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(96, "CPSDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(96, "CPSDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(98, "CPSI", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(98, "CPSIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(100, "CPSIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(100, "CPSIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(102, "DAB", &[Register], Timing::Fixed(cost(5, 5, 5))),
    row(104, "DEC", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(104, "DECB", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(104, "DEC", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(104, "DECB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(104, "DEC", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(104, "DECB", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(104, "DEC", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(104, "DECB", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(105, "DI", &[], Timing::Fixed(cost(7, 7, 7))),
    row(107, "DIV", &[Register, Register], Timing::Divide { normal: cost(107, 107, 107), by_zero: cost(13, 13, 13), overflow: cost(25, 25, 25) }),
    row(107, "DIVL", &[Register, Register], Timing::Divide { normal: cost(744, 744, 744), by_zero: cost(30, 30, 30), overflow: cost(51, 51, 51) }),
    row(107, "DIV", &[Register, Immediate], Timing::Divide { normal: cost(107, 107, 107), by_zero: cost(13, 13, 13), overflow: cost(25, 25, 25) }),
    row(107, "DIVL", &[Register, Immediate], Timing::Divide { normal: cost(744, 744, 744), by_zero: cost(30, 30, 30), overflow: cost(51, 51, 51) }),
    row(107, "DIV", &[Register, Indirect], Timing::Divide { normal: cost(107, 107, 107), by_zero: cost(13, 13, 13), overflow: cost(25, 25, 25) }),
    row(107, "DIVL", &[Register, Indirect], Timing::Divide { normal: cost(744, 744, 744), by_zero: cost(30, 30, 30), overflow: cost(51, 51, 51) }),
    row(107, "DIVL", &[Register, Direct], Timing::Divide { normal: cost(745, 746, 748), by_zero: cost(31, 32, 34), overflow: cost(52, 53, 55) }),
    row(107, "DIV", &[Register, Direct], Timing::Divide { normal: cost(108, 109, 111), by_zero: cost(14, 15, 17), overflow: cost(26, 27, 29) }),
    row(107, "DIV", &[Register, Indexed], Timing::Divide { normal: cost(109, 109, 112), by_zero: cost(15, 15, 18), overflow: cost(27, 27, 30) }),
    row(107, "DIVL", &[Register, Indexed], Timing::Divide { normal: cost(746, 746, 749), by_zero: cost(32, 32, 35), overflow: cost(53, 53, 56) }),
    row(109, "DJNZ", &[Register, Direct], Timing::Fixed(cost(11, 11, 11))),
    row(109, "DBJNZ", &[Register, Direct], Timing::Fixed(cost(11, 11, 11))),
    row(110, "EI", &[], Timing::Fixed(cost(7, 7, 7))),
    row(111, "EX", &[Register, Register], Timing::Fixed(cost(6, 6, 6))),
    row(111, "EXB", &[Register, Register], Timing::Fixed(cost(6, 6, 6))),
    row(111, "EX", &[Register, Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(111, "EXB", &[Register, Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(111, "EX", &[Register, Direct], Timing::Fixed(cost(15, 16, 18))),
    row(111, "EXB", &[Register, Direct], Timing::Fixed(cost(15, 16, 18))),
    row(111, "EX", &[Register, Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(111, "EXB", &[Register, Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(112, "EXTSB", &[Register], Timing::Fixed(cost(11, 11, 11))),
    row(112, "EXTS", &[Register], Timing::Fixed(cost(11, 11, 11))),
    row(112, "EXTSL", &[Register], Timing::Fixed(cost(11, 11, 11))),
    row(113, "HALT", &[], Timing::PerCount { base: cost(8, 8, 8), each: 3, count: Count::HaltPeriods }),
    row(114, "IN", &[Register, Indirect], Timing::Fixed(cost(10, 10, 10))),
    row(114, "INB", &[Register, Indirect], Timing::Fixed(cost(10, 10, 10))),
    row(114, "IN", &[Register, Direct], Timing::Fixed(cost(12, 12, 12))),
    row(114, "INB", &[Register, Direct], Timing::Fixed(cost(12, 12, 12))),
    row(114, "SIN", &[Register, Direct], Timing::Fixed(cost(12, 12, 12))),
    row(114, "SINB", &[Register, Direct], Timing::Fixed(cost(12, 12, 12))),
    row(115, "INC", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(115, "INCB", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(115, "INC", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(115, "INCB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(115, "INC", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(115, "INCB", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(115, "INC", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(115, "INCB", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(116, "IND", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(116, "INDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(116, "SIND", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(116, "SINDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(117, "INDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(117, "INDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(117, "SINDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(117, "SINDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(119, "INI", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(119, "INIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(119, "SINI", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(119, "SINIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(120, "INIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(120, "INIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(120, "SINIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(120, "SINIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(122, "IRET", &[], Timing::Fixed(cost(13, 16, 16))),
    row(123, "JP", &[Indirect], Timing::Branch { taken: cost(10, 15, 15), not_taken: cost(7, 7, 7) }),
    row(123, "JP", &[Direct], Timing::Branch { taken: cost(7, 8, 10), not_taken: cost(7, 8, 10) }),
    row(123, "JP", &[Indexed], Timing::Branch { taken: cost(8, 8, 11), not_taken: cost(8, 8, 11) }),
    row(124, "JR", &[Direct], Timing::Fixed(cost(6, 6, 6))),
    row(125, "LD", &[Register, Register], Timing::Fixed(cost(3, 3, 3))),
    row(125, "LDB", &[Register, Register], Timing::Fixed(cost(3, 3, 3))),
    row(125, "LDL", &[Register, Register], Timing::Fixed(cost(5, 5, 5))),
    row(125, "LD", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(125, "LDB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(125, "LDL", &[Register, Indirect], Timing::Fixed(cost(11, 11, 11))),
    row(125, "LD", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(125, "LDB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(125, "LDL", &[Register, Direct], Timing::Fixed(cost(12, 13, 15))),
    row(126, "LD", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(126, "LDB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(126, "LDL", &[Register, Indexed], Timing::Fixed(cost(13, 13, 16))),
    row(126, "LD", &[Register, BaseAddress], Timing::Fixed(cost(14, 14, 14))),
    row(126, "LDB", &[Register, BaseAddress], Timing::Fixed(cost(14, 14, 14))),
    row(126, "LDL", &[Register, BaseAddress], Timing::Fixed(cost(17, 17, 17))),
    row(126, "LD", &[Register, BaseIndexed], Timing::Fixed(cost(14, 14, 14))),
    row(126, "LDB", &[Register, BaseIndexed], Timing::Fixed(cost(14, 14, 14))),
    row(126, "LDL", &[Register, BaseIndexed], Timing::Fixed(cost(17, 17, 17))),
    row(126, "LD", &[Indirect, Register], Timing::Fixed(cost(8, 8, 8))),
    row(126, "LDB", &[Indirect, Register], Timing::Fixed(cost(8, 8, 8))),
    row(126, "LDL", &[Indirect, Register], Timing::Fixed(cost(11, 11, 11))),
    row(126, "LD", &[Direct, Register], Timing::Fixed(cost(11, 12, 14))),
    row(126, "LDB", &[Direct, Register], Timing::Fixed(cost(11, 12, 14))),
    row(127, "LDL", &[Direct, Register], Timing::Fixed(cost(14, 15, 17))),
    row(127, "LD", &[Indexed, Register], Timing::Fixed(cost(12, 12, 15))),
    row(127, "LDB", &[Indexed, Register], Timing::Fixed(cost(12, 12, 15))),
    row(127, "LDL", &[Indexed, Register], Timing::Fixed(cost(15, 15, 18))),
    row(127, "LD", &[BaseAddress, Register], Timing::Fixed(cost(14, 14, 14))),
    row(127, "LDB", &[BaseAddress, Register], Timing::Fixed(cost(14, 14, 14))),
    row(127, "LDL", &[BaseAddress, Register], Timing::Fixed(cost(17, 17, 17))),
    row(127, "LD", &[BaseIndexed, Register], Timing::Fixed(cost(14, 14, 14))),
    row(127, "LDB", &[BaseIndexed, Register], Timing::Fixed(cost(14, 14, 14))),
    row(127, "LDL", &[BaseIndexed, Register], Timing::Fixed(cost(17, 17, 17))),
    row(128, "LD", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(128, "LDB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(128, "LDB", &[Register, ShortImmediate], Timing::Fixed(cost(5, 5, 5))),
    row(128, "LDL", &[Register, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(128, "LD", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(128, "LDB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(128, "LD", &[Direct, Immediate], Timing::Fixed(cost(14, 15, 17))),
    row(128, "LDB", &[Direct, Immediate], Timing::Fixed(cost(14, 15, 17))),
    row(129, "LD", &[Indexed, Immediate], Timing::Fixed(cost(15, 15, 18))),
    row(129, "LDB", &[Indexed, Immediate], Timing::Fixed(cost(15, 15, 18))),
    row(130, "LDA", &[Register, Direct], Timing::Fixed(cost(12, 13, 15))),
    row(130, "LDA", &[Register, Indexed], Timing::Fixed(cost(13, 13, 16))),
    row(130, "LDA", &[Register, BaseAddress], Timing::Fixed(cost(15, 15, 15))),
    row(130, "LDA", &[Register, BaseIndexed], Timing::Fixed(cost(15, 15, 15))),
    row(132, "LDAR", &[Register, Direct], Timing::Fixed(cost(15, 15, 15))),
    row(137, "LDCTL", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(139, "LDCTLB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(140, "LDD", &[Indirect, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(140, "LDDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(141, "LDDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(141, "LDDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(143, "LDI", &[Indirect, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(143, "LDIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(20, 20, 20))),
    row(144, "LDIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(144, "LDIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 9, count: Count::Elements }),
    row(146, "LDK", &[Register, Immediate], Timing::Fixed(cost(5, 5, 5))),
    row(147, "LDM", &[Register, Indirect, Immediate], Timing::PerCount { base: cost(11, 11, 11), each: 3, count: Count::Registers }),
    row(147, "LDM", &[Register, Direct, Immediate], Timing::PerCount { base: cost(14, 15, 17), each: 3, count: Count::Registers }),
    row(148, "LDM", &[Register, Indexed, Immediate], Timing::PerCount { base: cost(15, 15, 18), each: 3, count: Count::Registers }),
    row(148, "LDM", &[Indirect, Register, Immediate], Timing::PerCount { base: cost(11, 11, 11), each: 3, count: Count::Registers }),
    row(148, "LDM", &[Direct, Register, Immediate], Timing::PerCount { base: cost(14, 15, 17), each: 3, count: Count::Registers }),
    row(148, "LDM", &[Indexed, Register, Immediate], Timing::PerCount { base: cost(15, 15, 18), each: 3, count: Count::Registers }),
    row(149, "LDPS", &[Indirect], Timing::Fixed(cost(12, 16, 16))),
    row(149, "LDPS", &[Direct], Timing::Fixed(cost(16, 20, 22))),
    row(149, "LDPS", &[Indexed], Timing::Fixed(cost(17, 20, 23))),
    row(151, "LDR", &[Register, Direct], Timing::Fixed(cost(14, 14, 14))),
    row(151, "LDRB", &[Register, Direct], Timing::Fixed(cost(14, 14, 14))),
    row(151, "LDRL", &[Register, Direct], Timing::Fixed(cost(17, 17, 17))),
    row(152, "LDR", &[Direct, Register], Timing::Fixed(cost(14, 14, 14))),
    row(152, "LDRB", &[Direct, Register], Timing::Fixed(cost(14, 14, 14))),
    row(152, "LDRL", &[Direct, Register], Timing::Fixed(cost(17, 17, 17))),
    row(153, "MBIT", &[], Timing::Fixed(cost(7, 7, 7))),
    row(155, "MREQ", &[Register], Timing::PerCount { base: cost(12, 12, 12), each: 7, count: Count::Decrements }),
    row(156, "MRES", &[], Timing::Fixed(cost(5, 5, 5))),
    row(157, "MSET", &[], Timing::Fixed(cost(5, 5, 5))),
    row(158, "MULT", &[Register, Register], Timing::Multiply { normal: cost(70, 70, 70), each: 0, zero: cost(18, 18, 18) }),
    row(158, "MULT", &[Register, Immediate], Timing::Multiply { normal: cost(70, 70, 70), each: 0, zero: cost(18, 18, 18) }),
    row(158, "MULT", &[Register, Indirect], Timing::Multiply { normal: cost(70, 70, 70), each: 0, zero: cost(18, 18, 18) }),
    row(158, "MULT", &[Register, Direct], Timing::Multiply { normal: cost(71, 72, 74), each: 0, zero: cost(19, 20, 22) }),
    row(158, "MULT", &[Register, Indexed], Timing::Multiply { normal: cost(72, 72, 75), each: 0, zero: cost(20, 20, 23) }),
    row(158, "MULTL", &[Register, Register], Timing::Multiply { normal: cost(282, 282, 282), each: 7, zero: cost(30, 30, 30) }),
    row(158, "MULTL", &[Register, Immediate], Timing::Multiply { normal: cost(282, 282, 282), each: 7, zero: cost(30, 30, 30) }),
    row(158, "MULTL", &[Register, Indirect], Timing::Multiply { normal: cost(282, 282, 282), each: 7, zero: cost(30, 30, 30) }),
    row(158, "MULTL", &[Register, Direct], Timing::Multiply { normal: cost(283, 284, 286), each: 7, zero: cost(31, 32, 34) }),
    row(158, "MULTL", &[Register, Indexed], Timing::Multiply { normal: cost(284, 284, 287), each: 7, zero: cost(32, 32, 35) }),
    row(161, "NEG", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(161, "NEG", &[Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(161, "NEG", &[Direct], Timing::Fixed(cost(15, 16, 18))),
    row(161, "NEG", &[Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(161, "NEGB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(161, "NEGB", &[Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(161, "NEGB", &[Direct], Timing::Fixed(cost(15, 16, 18))),
    row(161, "NEGB", &[Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(162, "NOP", &[], Timing::Fixed(cost(7, 7, 7))),
    row(163, "OR", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(163, "ORB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(163, "OR", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(163, "ORB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(163, "OR", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(163, "ORB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(163, "OR", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(163, "ORB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(163, "OR", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(163, "ORB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(165, "OTDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(165, "OTDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(165, "SOTDR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(165, "SOTDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(167, "OTIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(167, "OTIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(167, "SOTIR", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(167, "SOTIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 10, count: Count::Elements }),
    row(171, "OUT", &[Indirect, Register], Timing::Fixed(cost(10, 10, 10))),
    row(171, "OUTB", &[Indirect, Register], Timing::Fixed(cost(10, 10, 10))),
    row(171, "OUT", &[Direct, Register], Timing::Fixed(cost(12, 12, 12))),
    row(171, "OUTB", &[Direct, Register], Timing::Fixed(cost(12, 12, 12))),
    row(171, "SOUT", &[Direct, Register], Timing::Fixed(cost(12, 12, 12))),
    row(171, "SOUTB", &[Direct, Register], Timing::Fixed(cost(12, 12, 12))),
    row(172, "OUTD", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(172, "OUTDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(172, "SOUTD", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(172, "SOUTDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(173, "OUTI", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(173, "OUTIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(173, "SOUTI", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(173, "SOUTIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(21, 21, 21))),
    row(175, "POP", &[Register, Indirect], Timing::Fixed(cost(8, 8, 8))),
    row(175, "POPL", &[Register, Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(175, "POP", &[Indirect, Indirect], Timing::Fixed(cost(12, 12, 12))),
    row(175, "POPL", &[Indirect, Indirect], Timing::Fixed(cost(19, 19, 19))),
    row(175, "POP", &[Direct, Indirect], Timing::Fixed(cost(16, 16, 18))),
    row(175, "POPL", &[Direct, Indirect], Timing::Fixed(cost(23, 23, 25))),
    row(176, "POP", &[Indexed, Indirect], Timing::Fixed(cost(16, 16, 19))),
    row(176, "POPL", &[Indexed, Indirect], Timing::Fixed(cost(23, 23, 26))),
    row(177, "PUSH", &[Indirect, Register], Timing::Fixed(cost(9, 9, 9))),
    row(177, "PUSHL", &[Indirect, Register], Timing::Fixed(cost(12, 12, 12))),
    row(177, "PUSH", &[Indirect, Immediate], Timing::Fixed(cost(12, 12, 12))),
    row(177, "PUSH", &[Indirect, Indirect], Timing::Fixed(cost(13, 13, 13))),
    row(177, "PUSHL", &[Indirect, Indirect], Timing::Fixed(cost(20, 20, 20))),
    row(177, "PUSH", &[Indirect, Direct], Timing::Fixed(cost(14, 14, 17))),
    row(177, "PUSHL", &[Indirect, Direct], Timing::Fixed(cost(21, 21, 24))),
    row(178, "PUSH", &[Indirect, Indexed], Timing::Fixed(cost(14, 14, 17))),
    row(178, "PUSHL", &[Indirect, Indexed], Timing::Fixed(cost(21, 21, 24))),
    row(179, "RES", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(179, "RES", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(179, "RES", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(179, "RES", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(179, "RESB", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(179, "RESB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(179, "RESB", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(179, "RESB", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(180, "RES", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(180, "RESB", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(181, "RESFLG", &[], Timing::Fixed(cost(7, 7, 7))),
    row(182, "RET", &[], Timing::Branch { taken: cost(10, 13, 13), not_taken: cost(7, 7, 7) }),
    row(183, "RL", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(183, "RLB", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(184, "RLC", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(184, "RLCB", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(185, "RLDB", &[Register, Register], Timing::Fixed(cost(9, 9, 9))),
    row(187, "RR", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(187, "RRB", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(188, "RRC", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(188, "RRCB", &[Register, Immediate], Timing::Rotate { one: cost(6, 6, 6), two: cost(7, 7, 7) }),
    row(189, "RRDB", &[Register, Register], Timing::Fixed(cost(9, 9, 9))),
    row(191, "SBC", &[Register, Register], Timing::Fixed(cost(5, 5, 5))),
    row(191, "SBCB", &[Register, Register], Timing::Fixed(cost(5, 5, 5))),
    row(193, "SC", &[Immediate], Timing::Fixed(cost(33, 39, 39))),
    row(195, "SDA", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 16 } }),
    row(195, "SDAB", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 8 } }),
    row(195, "SDAL", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 32 } }),
    row(197, "SDL", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 16 } }),
    row(197, "SDLB", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 8 } }),
    row(197, "SDLL", &[Register, Register], Timing::PerCount { base: cost(15, 15, 15), each: 3, count: Count::ShiftRegister { bits: 32 } }),
    row(198, "SET", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(198, "SETB", &[Register, Immediate], Timing::Fixed(cost(4, 4, 4))),
    row(198, "SET", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(198, "SETB", &[Indirect, Immediate], Timing::Fixed(cost(11, 11, 11))),
    row(198, "SET", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(198, "SETB", &[Direct, Immediate], Timing::Fixed(cost(13, 14, 16))),
    row(198, "SET", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(198, "SETB", &[Indexed, Immediate], Timing::Fixed(cost(14, 14, 17))),
    row(199, "SET", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(199, "SETB", &[Register, Register], Timing::Fixed(cost(10, 10, 10))),
    row(200, "SETFLG", &[], Timing::Fixed(cost(7, 7, 7))),
    row(202, "SLA", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(202, "SLAB", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(202, "SLAL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(204, "SLL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(204, "SLLB", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(204, "SLLL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(206, "SRA", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(206, "SRAB", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(206, "SRAL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(208, "SRL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(208, "SRLB", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(208, "SRLL", &[Register, Immediate], Timing::PerCount { base: cost(13, 13, 13), each: 3, count: Count::BitPositions }),
    row(209, "SUB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(209, "SUBB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(209, "SUBL", &[Register, Register], Timing::Fixed(cost(8, 8, 8))),
    row(209, "SUB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(209, "SUBB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(209, "SUBL", &[Register, Immediate], Timing::Fixed(cost(14, 14, 14))),
    row(209, "SUB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(209, "SUBB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(209, "SUBL", &[Register, Indirect], Timing::Fixed(cost(14, 14, 14))),
    row(210, "SUB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(210, "SUBB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(210, "SUBL", &[Register, Direct], Timing::Fixed(cost(15, 16, 18))),
    row(210, "SUB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(210, "SUBB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(210, "SUBL", &[Register, Indexed], Timing::Fixed(cost(16, 16, 19))),
    row(211, "TCC", &[Register], Timing::Fixed(cost(5, 5, 5))),
    row(211, "TCCB", &[Register], Timing::Fixed(cost(5, 5, 5))),
    row(212, "TEST", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(212, "TESTB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(212, "TESTL", &[Register], Timing::Fixed(cost(13, 13, 13))),
    row(212, "TEST", &[Indirect], Timing::Fixed(cost(8, 8, 8))),
    row(212, "TESTB", &[Indirect], Timing::Fixed(cost(8, 8, 8))),
    row(212, "TESTL", &[Indirect], Timing::Fixed(cost(13, 13, 13))),
    row(212, "TEST", &[Direct], Timing::Fixed(cost(11, 12, 14))),
    row(212, "TESTB", &[Direct], Timing::Fixed(cost(11, 12, 14))),
    row(212, "TESTL", &[Direct], Timing::Fixed(cost(16, 17, 19))),
    row(213, "TEST", &[Indexed], Timing::Fixed(cost(12, 12, 15))),
    row(213, "TESTB", &[Indexed], Timing::Fixed(cost(12, 12, 15))),
    row(213, "TESTL", &[Indexed], Timing::Fixed(cost(17, 17, 20))),
    row(214, "TRDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(215, "TRDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(217, "TRIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(219, "TRIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(221, "TRTDB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(222, "TRTDRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(224, "TRTIB", &[Indirect, Indirect, Register], Timing::Fixed(cost(25, 25, 25))),
    row(226, "TRTIRB", &[Indirect, Indirect, Register], Timing::PerCount { base: cost(11, 11, 11), each: 14, count: Count::Elements }),
    row(228, "TSET", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(228, "TSETB", &[Register], Timing::Fixed(cost(7, 7, 7))),
    row(228, "TSET", &[Indirect], Timing::Fixed(cost(11, 11, 11))),
    row(228, "TSETB", &[Indirect], Timing::Fixed(cost(11, 11, 11))),
    row(228, "TSET", &[Direct], Timing::Fixed(cost(14, 15, 17))),
    row(228, "TSETB", &[Direct], Timing::Fixed(cost(14, 15, 17))),
    row(228, "TSET", &[Indexed], Timing::Fixed(cost(15, 15, 18))),
    row(228, "TSETB", &[Indexed], Timing::Fixed(cost(15, 15, 18))),
    row(230, "XOR", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(230, "XORB", &[Register, Register], Timing::Fixed(cost(4, 4, 4))),
    row(230, "XOR", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(230, "XORB", &[Register, Immediate], Timing::Fixed(cost(7, 7, 7))),
    row(230, "XOR", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(230, "XORB", &[Register, Indirect], Timing::Fixed(cost(7, 7, 7))),
    row(230, "XOR", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(230, "XORB", &[Register, Direct], Timing::Fixed(cost(9, 10, 12))),
    row(230, "XOR", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
    row(230, "XORB", &[Register, Indexed], Timing::Fixed(cost(10, 10, 13))),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn first(row: &Row) -> Timing {
        row.timing
    }

    /// Nonsegmented, short and long figures for the first case of a form: the
    /// taken branch, a count of one (or zero where the count starts there),
    /// one bit for a rotate.
    fn figures(timing: Timing, rotate: u32) -> (u32, u32, u32) {
        let at = |m| {
            timing.bounds(m, Some(rotate)).map(|(lo, hi)| match timing {
                Timing::Branch { .. } => hi.unwrap_or(lo),
                _ => lo,
            })
        };
        let pick = |m| at(m).unwrap_or_else(|| panic!("{timing:?}"));
        (
            pick(Model::Nonsegmented),
            pick(Model::SegmentedShort),
            pick(Model::SegmentedLong),
        )
    }

    fn row_for(mnemonic: &str, operands: &[Shape]) -> &'static Row {
        ROWS.iter()
            .find(|r| r.mnemonic == mnemonic && r.operands == operands)
            .unwrap_or_else(|| panic!("{mnemonic} {operands:?}"))
    }

    #[test]
    fn each_form_appears_once() {
        for (i, a) in ROWS.iter().enumerate() {
            for b in &ROWS[i + 1..] {
                assert!(
                    !(a.mnemonic == b.mnemonic && a.operands == b.operands),
                    "{} {:?}",
                    a.mnemonic,
                    a.operands
                );
            }
        }
        assert_eq!(ROWS.len(), 420);
    }

    /// The four figures that differ from the printed page, and why.
    #[test]
    fn misprints_are_corrected_from_a_second_source() {
        let divl = |shape| match timing("DIVL", &[Register, shape]) {
            Some(Timing::Divide { normal, .. }) => normal,
            other => panic!("{other:?}"),
        };
        // Printed 107, DIV's figure. MAME has 744, and DIV's @Rs row equals
        // its register row.
        assert_eq!(divl(Indirect), divl(Register));
        assert_eq!(divl(Indirect).nonsegmented, 744);
        // Printed 445. MAME has 745, and DIV's direct row is its register
        // row plus one.
        assert_eq!(divl(Direct).nonsegmented, divl(Register).nonsegmented + 1);
        let pushl = |shape| match timing("PUSHL", &[Indirect, shape]) {
            Some(Timing::Fixed(c)) => c,
            other => panic!("{other:?}"),
        };
        // Printed 13 for the short offset; Leventhal's "21-24" and the
        // indexed row both give 21.
        assert_eq!(pushl(Direct), cost(21, 21, 24));
        assert_eq!(pushl(Indexed).segmented_short, 21);
        // Printed blank; Leventhal gives 12 in every mode.
        assert_eq!(pushl(Register), cost(12, 12, 12));
    }

    /// Leventhal, Osborne and Collins, *Z8000 Assembly Language Programming*
    /// (Osborne/McGraw-Hill, 1980), Table 3-6, transcribed from the page
    /// images, as an independent check.
    ///
    /// The book compresses the columns. A range on an address operand
    /// (`adrsx`) stands for both direct and indexed: "x" is the fewest cycles
    /// of the six figures and "y" the most, and by the book's rule direct is
    /// x, y−3, y−1 and indexed is x+1, y−3, y. "a/b**" is a first element and
    /// each one more; "a,b" is nonsegmented then segmented; "a,b/c" is taken
    /// in each mode, then not taken.
    ///
    /// The rule's x+1 assumes indexing costs a cycle more than a direct
    /// address. Zilog's stack instructions cost the same either way, and there
    /// the rule is a summary, so for forms whose indexed and direct figures
    /// match only x and y are checked. Leventhal lists `LDA` twice, for the
    /// word register it loads nonsegmented and the long one it loads
    /// segmented, so each row checks its own mode.
    #[test]
    fn leventhal_agrees() {
        let cases = LEVENTHAL;
        let mut checked = 0;
        for &(mnemonic, operands, shapes, clocks, page) in cases {
            if clocks.starts_with("note") {
                continue;
            }
            let has_address = shapes.contains(&None);
            let forms: Vec<Vec<Shape>> = if has_address {
                [Direct, Indexed]
                    .iter()
                    .map(|&a| shapes.iter().map(|s| s.unwrap_or(a)).collect())
                    .collect()
            } else {
                vec![shapes.iter().map(|s| s.expect("shape")).collect()]
            };
            let (body, each) = match clocks.split_once('/') {
                Some((b, e)) if e.ends_with("**") => (b, Some(e.trim_end_matches('*'))),
                _ => (clocks, None),
            };
            for (i, form) in forms.iter().enumerate() {
                let row = row_for(mnemonic, form);
                let rotate = operands
                    .rsplit(',')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1);
                let ours = figures(first(row), rotate);
                let ctx = format!(
                    "{mnemonic} {operands} ({clocks}, Leventhal p. {page}, Zilog p. {})",
                    row.page
                );
                if let Some((x, y)) = body.split_once('-') {
                    let (x, y): (u32, u32) = (x.parse().expect(&ctx), y.parse().expect(&ctx));
                    let rule = if i == 0 {
                        (x, y - 3, y - 1)
                    } else {
                        (x + 1, y - 3, y)
                    };
                    let all = forms.iter().flat_map(|f| {
                        let (a, b, c) = figures(first(row_for(mnemonic, f)), rotate);
                        [a, b, c]
                    });
                    let (lo, hi) = (all.clone().min().expect(&ctx), all.max().expect(&ctx));
                    let direct = figures(first(row_for(mnemonic, &forms[0])), rotate);
                    let indexed = figures(first(row_for(mnemonic, &forms[1])), rotate);
                    match mnemonic {
                        "LDA" if operands.starts_with("rwd") => assert_eq!(ours.0, rule.0, "{ctx}"),
                        "LDA" => assert_eq!((ours.1, ours.2), (rule.1, rule.2), "{ctx}"),
                        _ if direct.0 == indexed.0 => assert_eq!((lo, hi), (x, y), "{ctx}"),
                        _ => assert_eq!(ours, rule, "{ctx}"),
                    }
                } else {
                    // "a,b/c": taken in each mode, then not taken.
                    if let (None, Some((taken, not_taken))) = (each, body.split_once('/'))
                        && taken.contains(',')
                    {
                        let n: u32 = not_taken.parse().expect(&ctx);
                        let lo = row.timing.bounds(Model::Nonsegmented, None).expect(&ctx).0;
                        assert_eq!(lo, n, "{ctx}");
                        let mut t = taken.split(',').map(|p| p.parse::<u32>().expect(&ctx));
                        let (a, b) = (t.next().expect(&ctx), t.next().expect(&ctx));
                        assert_eq!(ours, (a, b, b), "{ctx}");
                        checked += 1;
                        continue;
                    }
                    // "a,b" or "a/b": nonsegmented, then segmented.
                    let mut parts = body
                        .split([',', '/'])
                        .map(|p| p.parse::<u32>().expect(&ctx));
                    let ns = parts.next().expect(&ctx);
                    let seg = parts.next().unwrap_or(ns);
                    let expected = match (each, row.timing) {
                        (
                            Some(_),
                            Timing::PerCount {
                                count: Count::HaltPeriods | Count::Decrements,
                                base,
                                ..
                            },
                        ) => {
                            let at = |m| u32::from(base.get(m));
                            assert_eq!(
                                (at(Model::Nonsegmented), at(Model::SegmentedLong)),
                                (ns, seg),
                                "{ctx}"
                            );
                            continue;
                        }
                        _ => (ns, seg, seg),
                    };
                    if let Some(each) = each {
                        let Timing::PerCount {
                            each: ours_each, ..
                        } = row.timing
                        else {
                            panic!("{ctx}: {:?}", row.timing)
                        };
                        assert_eq!(
                            u32::from(ours_each),
                            each.parse::<u32>().expect(&ctx),
                            "{ctx}"
                        );
                    }
                    assert_eq!(ours, expected, "{ctx}");
                }
                checked += 1;
            }
        }
        assert!(checked > 350, "{checked}");
    }

    /// The manual gives the cheaper cases of multiply and divide as notes
    /// beside each table. Leventhal's notes agree on every one of them, and on
    /// `MULT`'s and `MULTL`'s normal figures. For `DIV` and `DIVL` his normal
    /// figures, 95 and 723, are lower than Zilog's 107 and 744; MAME has
    /// Zilog's, and the later manual is the one used.
    #[test]
    fn multiply_and_divide_notes() {
        let divide = |m| match timing(m, &[Register, Register]) {
            Some(Timing::Divide {
                normal,
                by_zero,
                overflow,
            }) => (
                normal.nonsegmented,
                by_zero.nonsegmented,
                overflow.nonsegmented,
            ),
            other => panic!("{other:?}"),
        };
        assert_eq!(divide("DIV"), (107, 13, 25));
        assert_eq!(divide("DIVL"), (744, 30, 51));
        let multiply = |m, shape| match timing(m, &[Register, shape]) {
            Some(Timing::Multiply { normal, each, zero }) => (normal, each, zero),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            multiply("MULT", Register),
            (cost(70, 70, 70), 0, cost(18, 18, 18))
        );
        assert_eq!(
            multiply("MULT", Direct),
            (cost(71, 72, 74), 0, cost(19, 20, 22))
        );
        assert_eq!(
            multiply("MULTL", Register),
            (cost(282, 282, 282), 7, cost(30, 30, 30))
        );
        assert_eq!(
            multiply("MULTL", Indexed),
            (cost(284, 284, 287), 7, cost(32, 32, 35))
        );
    }

    #[test]
    fn bounds_cover_each_data_dependent_case() {
        let ns = |m: &str, s: &[Shape], n| timing(m, s).expect(m).bounds(Model::Nonsegmented, n);
        // JP cc,@Rd: 7 not taken, 10 taken.
        assert_eq!(ns("JP", &[Indirect], None), Some((7, Some(10))));
        // A rotate's count chooses its figure, and must be 1 or 2.
        assert_eq!(
            ns("RL", &[Register, Immediate], Some(2)),
            Some((7, Some(7)))
        );
        assert_eq!(ns("RL", &[Register, Immediate], Some(3)), None);
        // SLA by 0 costs as by 1: 13 + 3.
        assert_eq!(
            ns("SLA", &[Register, Immediate], Some(0)),
            Some((16, Some(16)))
        );
        // LDM moving 4 registers: 11 + 3·4.
        assert_eq!(
            ns("LDM", &[Register, Indirect, Immediate], Some(4)),
            Some((23, Some(23)))
        );
        assert_eq!(ns("LDM", &[Register, Indirect, Immediate], None), None);
        // SDAL shifts up to 32 bits: 15 + 3 to 15 + 96.
        assert_eq!(
            ns("SDAL", &[Register, Register], None),
            Some((18, Some(111)))
        );
        // LDIR: 11 + 9n for 1 to 65,536 words.
        assert_eq!(
            ns("LDIR", &[Indirect, Indirect, Register], None),
            Some((20, Some(11 + 9 * 65_536)))
        );
        // HALT waits without limit.
        assert_eq!(ns("HALT", &[], None), Some((8, None)));
        // MULTL: 30 for a zero multiplier, up to 282 + 7·16.
        assert_eq!(
            ns("MULTL", &[Register, Register], None),
            Some((30, Some(394)))
        );
        // DIV: 13 for a zero divisor, 107 otherwise.
        assert_eq!(
            ns("DIV", &[Register, Register], None),
            Some((13, Some(107)))
        );
    }

    #[allow(clippy::type_complexity)]
    #[rustfmt::skip]
    const LEVENTHAL: &[(&str, &str, &[Option<Shape>], &str, u16)] = &[
        ("ADC", "rwd,rws", &[Some(Register), Some(Register)], "5", 153),
        ("ADCB", "rbd,rbs", &[Some(Register), Some(Register)], "5", 153),
        ("ADD", "rwd,adrsx", &[Some(Register), None], "9-13", 153),
        ("ADD", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 153),
        ("ADD", "rwd,rws", &[Some(Register), Some(Register)], "4", 153),
        ("ADD", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("ADDB", "rbd,adrsx", &[Some(Register), None], "9-13", 153),
        ("ADDB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 153),
        ("ADDB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 153),
        ("ADDB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("ADDL", "rld,adrsx", &[Some(Register), None], "15-19", 153),
        ("ADDL", "rld,data32", &[Some(Register), Some(Immediate)], "14", 153),
        ("ADDL", "rld,rls", &[Some(Register), Some(Register)], "8", 153),
        ("ADDL", "rld,@ris", &[Some(Register), Some(Indirect)], "14", 153),
        ("AND", "rwd,adrsx", &[Some(Register), None], "9-13", 153),
        ("AND", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 153),
        ("AND", "rwd,rws", &[Some(Register), Some(Register)], "4", 153),
        ("AND", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("ANDB", "rbd,adrsx", &[Some(Register), None], "9-13", 153),
        ("ANDB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 153),
        ("ANDB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 153),
        ("ANDB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("BIT", "adrsx,b16", &[None, Some(Immediate)], "10-14", 153),
        ("BIT", "rwd,b16", &[Some(Register), Some(Immediate)], "4", 153),
        ("BIT", "@rid,b16", &[Some(Indirect), Some(Immediate)], "8", 153),
        ("BIT", "rwd,rws", &[Some(Register), Some(Register)], "10", 153),
        ("BITB", "adrsx,b8", &[None, Some(Immediate)], "10-14", 153),
        ("BITB", "rbd,b8", &[Some(Register), Some(Immediate)], "4", 153),
        ("BITB", "@rid,b8", &[Some(Indirect), Some(Immediate)], "8", 153),
        ("BITB", "rbd,rws", &[Some(Register), Some(Register)], "10", 153),
        ("CALL", "adrsx", &[None], "12-21", 153),
        ("CALL", "@rid", &[Some(Indirect)], "10/15", 153),
        ("CALR", "disp", &[Some(Direct)], "10/15", 153),
        ("CLR", "adrsx", &[None], "11-15", 153),
        ("CLR", "rwd", &[Some(Register)], "7", 153),
        ("CLR", "@rid", &[Some(Indirect)], "8", 153),
        ("CLRB", "adrsx", &[None], "11-15", 153),
        ("CLRB", "rbd", &[Some(Register)], "7", 153),
        ("CLRB", "@rid", &[Some(Indirect)], "8", 153),
        ("COM", "adrsx", &[None], "15-19", 153),
        ("COM", "rwd", &[Some(Register)], "7", 153),
        ("COM", "@rid", &[Some(Indirect)], "12", 153),
        ("COMB", "adrsx", &[None], "15-19", 153),
        ("COMB", "rbd", &[Some(Register)], "7", 153),
        ("COMB", "@rid", &[Some(Indirect)], "12", 153),
        ("COMFLG", "flag", &[], "7", 153),
        ("CP", "adrsx,data16", &[None, Some(Immediate)], "14-18", 153),
        ("CP", "rwd,adrsx", &[Some(Register), None], "9-13", 153),
        ("CP", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 153),
        ("CP", "rwd,rws", &[Some(Register), Some(Register)], "4", 153),
        ("CP", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("CP", "@rid,data16", &[Some(Indirect), Some(Immediate)], "11", 153),
        ("CPB", "adrsx,data8", &[None, Some(Immediate)], "14-18", 153),
        ("CPB", "rbd,adrsx", &[Some(Register), None], "9-13", 153),
        ("CPB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 153),
        ("CPB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 153),
        ("CPB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 153),
        ("CPB", "@rid,data8", &[Some(Indirect), Some(Immediate)], "11", 153),
        ("CPL", "rld,adrsx", &[Some(Register), None], "15-19", 153),
        ("CPL", "rld,data32", &[Some(Register), Some(Immediate)], "14", 153),
        ("CPL", "rld,rls", &[Some(Register), Some(Register)], "8", 153),
        ("CPL", "rld,@ris", &[Some(Register), Some(Indirect)], "14", 153),
        ("CPD", "rwd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20", 154),
        ("CPDB", "rbd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20", 154),
        ("CPDR", "rwd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20/9**", 154),
        ("CPDRB", "rbd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20/9**", 154),
        ("CPI", "rwd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20", 154),
        ("CPIB", "rbd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20", 154),
        ("CPIR", "rwd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20/9**", 154),
        ("CPIRB", "rbd,@ris,rw,cc", &[Some(Register), Some(Indirect), Some(Register)], "20/9**", 154),
        ("CPSD", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 154),
        ("CPSDB", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 154),
        ("CPSDR", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 154),
        ("CPSDRB", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 154),
        ("CPSI", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 154),
        ("CPSIB", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 154),
        ("CPSIR", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 154),
        ("CPSIRB", "@rid,@ris,rw,cc", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 154),
        ("DAB", "rbd", &[Some(Register)], "5", 154),
        ("DEC", "adrsx,n16", &[None, Some(Immediate)], "13-17", 154),
        ("DEC", "rwd,n16", &[Some(Register), Some(Immediate)], "4", 154),
        ("DEC", "@rid,n16", &[Some(Indirect), Some(Immediate)], "11", 154),
        ("DECB", "adrsx,n16", &[None, Some(Immediate)], "13-17", 154),
        ("DECB", "rbd,n16", &[Some(Register), Some(Immediate)], "4", 154),
        ("DECB", "@rid,n16", &[Some(Indirect), Some(Immediate)], "11", 154),
        ("DI", "int", &[], "7", 154),
        ("DIV", "rld,adrsx", &[Some(Register), None], "note1", 154),
        ("DIV", "rld,data16", &[Some(Register), Some(Immediate)], "note1", 154),
        ("DIV", "rld,rws", &[Some(Register), Some(Register)], "note1", 154),
        ("DIV", "rld,@ris", &[Some(Register), Some(Indirect)], "note1", 154),
        ("DIVL", "rqd,adrsx", &[Some(Register), None], "note1", 154),
        ("DIVL", "rqd,data32", &[Some(Register), Some(Immediate)], "note1", 154),
        ("DIVL", "rqd,rls", &[Some(Register), Some(Register)], "note1", 154),
        ("DIVL", "rqd,@ris", &[Some(Register), Some(Indirect)], "note1", 154),
        ("DJNZ", "rw,disp", &[Some(Register), Some(Direct)], "11", 154),
        ("DBJNZ", "rb,disp", &[Some(Register), Some(Direct)], "11", 154),
        ("EI", "int", &[], "7", 154),
        ("EX", "rwd,adrsx", &[Some(Register), None], "15-19", 154),
        ("EX", "rwd,rws", &[Some(Register), Some(Register)], "6", 154),
        ("EX", "rwd,@ris", &[Some(Register), Some(Indirect)], "12", 154),
        ("EXB", "rbd,adrsx", &[Some(Register), None], "15-19", 154),
        ("EXB", "rbd,rbs", &[Some(Register), Some(Register)], "6", 154),
        ("EXB", "rbd,@ris", &[Some(Register), Some(Indirect)], "12", 154),
        ("EXTS", "rld", &[Some(Register)], "11", 154),
        ("EXTSB", "rwd", &[Some(Register)], "11", 154),
        ("EXTSL", "rqd", &[Some(Register)], "11", 154),
        ("HALT", "", &[], "8/3**", 154),
        ("IN", "rwd,ioaddr", &[Some(Register), Some(Direct)], "12", 154),
        ("IN", "rwd,@rw", &[Some(Register), Some(Indirect)], "10", 154),
        ("INB", "rbd,ioaddr", &[Some(Register), Some(Direct)], "12", 155),
        ("INB", "rbd,@rw", &[Some(Register), Some(Indirect)], "10", 155),
        ("INC", "adrsx,n16", &[None, Some(Immediate)], "13-17", 155),
        ("INC", "rwd,n16", &[Some(Register), Some(Immediate)], "4", 155),
        ("INC", "@rid,n16", &[Some(Indirect), Some(Immediate)], "11", 155),
        ("INCB", "adrsx,n16", &[None, Some(Immediate)], "13-17", 155),
        ("INCB", "rbd,n16", &[Some(Register), Some(Immediate)], "4", 155),
        ("INCB", "@rid,n16", &[Some(Indirect), Some(Immediate)], "11", 155),
        ("IND", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 155),
        ("INDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 155),
        ("INDR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 155),
        ("INDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 155),
        ("INI", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 155),
        ("INIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 155),
        ("INIR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 155),
        ("INIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 155),
        ("IRET", "", &[], "13,16", 155),
        ("JP", "cc,adrsx", &[None], "7-11", 155),
        ("JP", "cc,@rid", &[Some(Indirect)], "10,15/7", 155),
        ("JR", "cc,disp", &[Some(Direct)], "6", 155),
        ("LD", "adrsx,data16", &[None, Some(Immediate)], "14-18", 155),
        ("LD", "adrsx,rws", &[None, Some(Register)], "11-15", 155),
        ("LD", "rwd,adrsx", &[Some(Register), None], "9-13", 155),
        ("LD", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 155),
        ("LD", "rwd,rws", &[Some(Register), Some(Register)], "3", 155),
        ("LD", "rwd,ris(disp)", &[Some(Register), Some(BaseAddress)], "14", 155),
        ("LD", "rwd,ris(rw)", &[Some(Register), Some(BaseIndexed)], "14", 155),
        ("LD", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 155),
        ("LD", "rid(disp),rws", &[Some(BaseAddress), Some(Register)], "14", 155),
        ("LD", "rid(rw),rws", &[Some(BaseIndexed), Some(Register)], "14", 155),
        ("LD", "@rid,data16", &[Some(Indirect), Some(Immediate)], "11", 155),
        ("LD", "@rid,rws", &[Some(Indirect), Some(Register)], "8", 155),
        ("LDB", "adrsx,data8", &[None, Some(Immediate)], "14-18", 155),
        ("LDB", "adrsx,rbs", &[None, Some(Register)], "11-15", 155),
        ("LDB", "rbd,adrsx", &[Some(Register), None], "9-13", 155),
        ("LDB", "rbd,data8", &[Some(Register), Some(ShortImmediate)], "5", 155),
        ("LDB", "rbd,rbs", &[Some(Register), Some(Register)], "3", 155),
        ("LDB", "rbd,ris(disp)", &[Some(Register), Some(BaseAddress)], "14", 155),
        ("LDB", "rbd,ris(rw)", &[Some(Register), Some(BaseIndexed)], "14", 155),
        ("LDB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 155),
        ("LDB", "rid(disp),rbs", &[Some(BaseAddress), Some(Register)], "14", 155),
        ("LDB", "rid(rw),rbs", &[Some(BaseIndexed), Some(Register)], "14", 155),
        ("LDB", "@rid,data8", &[Some(Indirect), Some(Immediate)], "11", 155),
        ("LDB", "@rid,rbs", &[Some(Indirect), Some(Register)], "8", 155),
        ("LDL", "adrsx,rls", &[None, Some(Register)], "14-18", 156),
        ("LDL", "rld,adrsx", &[Some(Register), None], "12-16", 156),
        ("LDL", "rld,data32", &[Some(Register), Some(Immediate)], "11", 156),
        ("LDL", "rld,rls", &[Some(Register), Some(Register)], "5", 156),
        ("LDL", "rld,ris(disp)", &[Some(Register), Some(BaseAddress)], "17", 156),
        ("LDL", "rld,ris(rw)", &[Some(Register), Some(BaseIndexed)], "17", 156),
        ("LDL", "rld,@ris", &[Some(Register), Some(Indirect)], "11", 156),
        ("LDL", "rid(disp),rls", &[Some(BaseAddress), Some(Register)], "17", 156),
        ("LDL", "rid(rw),rls", &[Some(BaseIndexed), Some(Register)], "17", 156),
        ("LDL", "@rid,rls", &[Some(Indirect), Some(Register)], "11", 156),
        ("LDA", "rld,adrsx", &[Some(Register), None], "13-16", 156),
        ("LDA", "rld,ris(disp)", &[Some(Register), Some(BaseAddress)], "15", 156),
        ("LDA", "rld,ris(rw)", &[Some(Register), Some(BaseIndexed)], "15", 156),
        ("LDA", "rwd,adrsx", &[Some(Register), None], "12-13", 156),
        ("LDA", "rwd,ris(disp)", &[Some(Register), Some(BaseAddress)], "15", 156),
        ("LDA", "rwd,ris(rw)", &[Some(Register), Some(BaseIndexed)], "15", 156),
        ("LDAR", "rld,disp", &[Some(Register), Some(Direct)], "15", 156),
        ("LDAR", "rwd,disp", &[Some(Register), Some(Direct)], "15", 156),
        ("LDCTL", "FCW,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "NSPOFF,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "NSPSEG,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "PSAPOFF,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "PSAPSEG,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "REFRESH,rws", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,FCW", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,NSPOFF", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,NSPSEG", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,PSAPOFF", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,PSAPSEG", &[Some(Register)], "7", 156),
        ("LDCTL", "rwd,REFRESH", &[Some(Register)], "7", 156),
        ("LDCTLB", "FLAGS,rbs", &[Some(Register)], "7", 156),
        ("LDCTLB", "rbs,FLAGS", &[Some(Register)], "7", 156),
        ("LDD", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20", 156),
        ("LDDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20", 156),
        ("LDDR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20/9**", 156),
        ("LDDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20/9**", 156),
        ("LDI", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20", 156),
        ("LDIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20", 156),
        ("LDIR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20/9**", 156),
        ("LDIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "20/9**", 156),
        ("LDK", "rwd,b16", &[Some(Register), Some(Immediate)], "5", 156),
        ("LDM", "adrsx,rws,n16", &[None, Some(Register), Some(Immediate)], "17-21/3**", 156),
        ("LDM", "rwd,adrsx,n16", &[Some(Register), None, Some(Immediate)], "17-21/3**", 156),
        ("LDM", "rwd,@ris,n16", &[Some(Register), Some(Indirect), Some(Immediate)], "14/3**", 156),
        ("LDM", "@rid,rws,n16", &[Some(Indirect), Some(Register), Some(Immediate)], "14/3**", 156),
        ("LDPS", "adrsx", &[None], "16-23", 156),
        ("LDPS", "@ris", &[Some(Indirect)], "12,16", 156),
        ("LDR", "disp,rws", &[Some(Direct), Some(Register)], "14", 156),
        ("LDR", "rwd,disp", &[Some(Register), Some(Direct)], "14", 156),
        ("LDRB", "disp,rbs", &[Some(Direct), Some(Register)], "14", 156),
        ("LDRB", "rbd,disp", &[Some(Register), Some(Direct)], "14", 156),
        ("LDRL", "disp,rls", &[Some(Direct), Some(Register)], "17", 156),
        ("LDRL", "rld,disp", &[Some(Register), Some(Direct)], "17", 156),
        ("MBIT", "", &[], "7", 156),
        ("MREQ", "rwd", &[Some(Register)], "12/7**", 156),
        ("MRES", "", &[], "5", 156),
        ("MSET", "", &[], "5", 156),
        ("MULTL", "rqd,adrsx", &[Some(Register), None], "note2", 158),
        ("MULTL", "rqd,data32", &[Some(Register), Some(Immediate)], "note2", 158),
        ("MULTL", "rqd,rls", &[Some(Register), Some(Register)], "note2", 158),
        ("MULTL", "rqd,@ris", &[Some(Register), Some(Indirect)], "note2", 158),
        ("NEG", "adrsx", &[None], "15-19", 158),
        ("NEG", "rwd", &[Some(Register)], "7", 158),
        ("NEG", "@rid", &[Some(Indirect)], "12", 158),
        ("NEGB", "adrsx", &[None], "15-19", 158),
        ("NEGB", "rbd", &[Some(Register)], "7", 158),
        ("NEGB", "@rid", &[Some(Indirect)], "12", 158),
        ("NOP", "", &[], "7", 158),
        ("OR", "rwd,adrsx", &[Some(Register), None], "9-13", 158),
        ("OR", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 158),
        ("OR", "rwd,rws", &[Some(Register), Some(Register)], "4", 158),
        ("OR", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 158),
        ("ORB", "rbd,adrsx", &[Some(Register), None], "9-13", 158),
        ("ORB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 158),
        ("ORB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 158),
        ("ORB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 158),
        ("OTDR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 158),
        ("OTDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 158),
        ("OTIR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 158),
        ("OTIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 158),
        ("OUT", "ioaddr,rws", &[Some(Direct), Some(Register)], "12", 158),
        ("OUT", "@rw,rws", &[Some(Indirect), Some(Register)], "10", 158),
        ("OUTB", "ioaddr,rbs", &[Some(Direct), Some(Register)], "12", 158),
        ("OUTB", "@rw,rbs", &[Some(Indirect), Some(Register)], "10", 158),
        ("OUTD", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 158),
        ("OUTDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 158),
        ("OUTI", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 158),
        ("OUTIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 158),
        ("POP", "adrsx,@ris", &[None, Some(Indirect)], "16-19", 158),
        ("POP", "rwd,@ris", &[Some(Register), Some(Indirect)], "8", 158),
        ("POP", "@rid,@ris", &[Some(Indirect), Some(Indirect)], "12", 158),
        ("POPL", "adrsx,@ris", &[None, Some(Indirect)], "23-26", 158),
        ("POPL", "rld,@ris", &[Some(Register), Some(Indirect)], "12", 158),
        ("POPL", "@rid,@ris", &[Some(Indirect), Some(Indirect)], "19", 158),
        ("PUSH", "@rid,data16", &[Some(Indirect), Some(Immediate)], "12", 158),
        ("PUSH", "@rid,rws", &[Some(Indirect), Some(Register)], "9", 158),
        ("PUSH", "@rid,@ris", &[Some(Indirect), Some(Indirect)], "13", 158),
        ("PUSHL", "@rid,adrsx", &[Some(Indirect), None], "21-24", 158),
        ("PUSHL", "@rid,rls", &[Some(Indirect), Some(Register)], "12", 158),
        ("PUSHL", "@rid,@ris", &[Some(Indirect), Some(Indirect)], "20", 158),
        ("RES", "adrsx,b16", &[None, Some(Immediate)], "13-17", 158),
        ("RES", "rwd,b16", &[Some(Register), Some(Immediate)], "4", 158),
        ("RES", "rwd,rws", &[Some(Register), Some(Register)], "10", 158),
        ("RES", "@rid,b16", &[Some(Indirect), Some(Immediate)], "11", 158),
        ("RESB", "adrsx,b8", &[None, Some(Immediate)], "13-17", 158),
        ("RESB", "rbd,b8", &[Some(Register), Some(Immediate)], "4", 158),
        ("RESB", "rbd,rws", &[Some(Register), Some(Register)], "10", 158),
        ("RESB", "@rid,b8", &[Some(Indirect), Some(Immediate)], "11", 158),
        ("RESFLG", "flag", &[], "7", 158),
        ("RET", "cc", &[], "10,13/7", 158),
        ("RL", "rwd,1", &[Some(Register), Some(Immediate)], "6", 158),
        ("RL", "rwd,2", &[Some(Register), Some(Immediate)], "7", 158),
        ("RLB", "rbd,1", &[Some(Register), Some(Immediate)], "6", 158),
        ("RLB", "rbd,2", &[Some(Register), Some(Immediate)], "7", 158),
        ("RLC", "rwd,1", &[Some(Register), Some(Immediate)], "6", 158),
        ("RLC", "rwd,2", &[Some(Register), Some(Immediate)], "7", 158),
        ("RLCB", "rbd,1", &[Some(Register), Some(Immediate)], "6", 158),
        ("RLCB", "rbd,2", &[Some(Register), Some(Immediate)], "7", 158),
        ("RLDB", "rbd,rbs", &[Some(Register), Some(Register)], "9", 158),
        ("RR", "rwd,1", &[Some(Register), Some(Immediate)], "6", 159),
        ("RR", "rwd,2", &[Some(Register), Some(Immediate)], "7", 159),
        ("RRB", "rbd,1", &[Some(Register), Some(Immediate)], "6", 159),
        ("RRB", "rbd,2", &[Some(Register), Some(Immediate)], "7", 159),
        ("RRC", "rwd,1", &[Some(Register), Some(Immediate)], "6", 159),
        ("RRC", "rwd,2", &[Some(Register), Some(Immediate)], "7", 159),
        ("RRCB", "rbd,1", &[Some(Register), Some(Immediate)], "6", 159),
        ("RRCB", "rbd,2", &[Some(Register), Some(Immediate)], "7", 159),
        ("RRDB", "rbd,rbs", &[Some(Register), Some(Register)], "9", 159),
        ("SBC", "rwd,rws", &[Some(Register), Some(Register)], "5", 159),
        ("SBCB", "rbd,rbs", &[Some(Register), Some(Register)], "5", 159),
        ("SC", "data8", &[Some(Immediate)], "33,39", 159),
        ("SDA", "rwd,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SDAB", "rbd,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SDAL", "rld,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SDL", "rwd,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SDLB", "rbd,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SDLL", "rld,rw", &[Some(Register), Some(Register)], "18/3**", 159),
        ("SET", "adrsx,b16", &[None, Some(Immediate)], "13-17", 159),
        ("SET", "rwd,b16", &[Some(Register), Some(Immediate)], "4", 159),
        ("SET", "rwd,rws", &[Some(Register), Some(Register)], "10", 159),
        ("SET", "@rid,b16", &[Some(Indirect), Some(Immediate)], "11", 159),
        ("SETB", "adrsx,b8", &[None, Some(Immediate)], "13-17", 159),
        ("SETB", "rbd,b8", &[Some(Register), Some(Immediate)], "4", 159),
        ("SETB", "rbd,rws", &[Some(Register), Some(Register)], "10", 159),
        ("SETB", "@rid,b8", &[Some(Indirect), Some(Immediate)], "11", 159),
        ("SETFLG", "flag", &[], "7", 159),
        ("SIN", "rwd,ioaddr", &[Some(Register), Some(Direct)], "12", 159),
        ("SINB", "rbd,ioaddr", &[Some(Register), Some(Direct)], "12", 159),
        ("SIND", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SINDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SINDR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SINDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SINI", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SINIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SINIR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SINIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SLA", "rwd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SLAB", "rbd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SLAL", "rld,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SLL", "rwd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SLLB", "rbd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SLLL", "rld,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SOTDR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SOTDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SOTIR", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SOTIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21/10**", 159),
        ("SOUT", "ioaddr,rws", &[Some(Direct), Some(Register)], "12", 159),
        ("SOUTB", "ioaddr,rbs", &[Some(Direct), Some(Register)], "12", 159),
        ("SOUTD", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SOUTDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SOUTI", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SOUTIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "21", 159),
        ("SRA", "rwd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SRAB", "rbd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SRAL", "rld,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SRL", "rwd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SRLB", "rbd,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SRLL", "rld,data16", &[Some(Register), Some(Immediate)], "16/3**", 159),
        ("SUB", "rwd,adrsx", &[Some(Register), None], "9-13", 160),
        ("SUB", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 160),
        ("SUB", "rwd,rws", &[Some(Register), Some(Register)], "4", 160),
        ("SUB", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 160),
        ("SUBB", "rbd,adrsx", &[Some(Register), None], "9-13", 160),
        ("SUBB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 160),
        ("SUBB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 160),
        ("SUBB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 160),
        ("SUBL", "rld,adrsx", &[Some(Register), None], "15-19", 160),
        ("SUBL", "rld,data32", &[Some(Register), Some(Immediate)], "14", 160),
        ("SUBL", "rld,rls", &[Some(Register), Some(Register)], "8", 160),
        ("SUBL", "rld,@ris", &[Some(Register), Some(Indirect)], "14", 160),
        ("TCC", "cc,rwd", &[Some(Register)], "5", 160),
        ("TCCB", "cc,rbd", &[Some(Register)], "5", 160),
        ("TEST", "adrsx", &[None], "11-15", 160),
        ("TEST", "rwd", &[Some(Register)], "7", 160),
        ("TEST", "@rid", &[Some(Indirect)], "8", 160),
        ("TESTB", "adrsx", &[None], "11-15", 160),
        ("TESTB", "rbd", &[Some(Register)], "7", 160),
        ("TESTB", "@rid", &[Some(Indirect)], "8", 160),
        ("TESTL", "adrsx", &[None], "16-20", 160),
        ("TESTL", "rld", &[Some(Register)], "13", 160),
        ("TESTL", "@rid", &[Some(Indirect)], "13", 160),
        ("TRDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 160),
        ("TRDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 160),
        ("TRIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 160),
        ("TRIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 160),
        ("TRTDB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 160),
        ("TRTDRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 160),
        ("TRTIB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25", 160),
        ("TRTIRB", "@rid,@ris,rw", &[Some(Indirect), Some(Indirect), Some(Register)], "25/14**", 160),
        ("TSET", "adrsx", &[None], "14-18", 160),
        ("TSET", "rwd", &[Some(Register)], "7", 160),
        ("TSET", "@rid", &[Some(Indirect)], "11", 160),
        ("TSETB", "adrsx", &[None], "14-18", 160),
        ("TSETB", "rbd", &[Some(Register)], "7", 160),
        ("TSETB", "@rid", &[Some(Indirect)], "11", 160),
        ("XOR", "rwd,adrsx", &[Some(Register), None], "9-13", 160),
        ("XOR", "rwd,data16", &[Some(Register), Some(Immediate)], "7", 160),
        ("XOR", "rwd,rws", &[Some(Register), Some(Register)], "4", 160),
        ("XOR", "rwd,@ris", &[Some(Register), Some(Indirect)], "7", 160),
        ("XORB", "rbd,adrsx", &[Some(Register), None], "9-13", 160),
        ("XORB", "rbd,data8", &[Some(Register), Some(Immediate)], "7", 160),
        ("XORB", "rbd,rbs", &[Some(Register), Some(Register)], "4", 160),
        ("XORB", "rbd,@ris", &[Some(Register), Some(Indirect)], "7", 160),
    ];
}
