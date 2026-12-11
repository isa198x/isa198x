//! How the targets split their input, and the invariants every disassembler
//! promises about its result.
//!
//! An input is a control byte, sometimes an explicit origin, then the machine
//! code. A control byte below `0x80` picks an origin from a table of edges, so
//! half of all inputs load against the top of the address space and their
//! addresses and branch targets wrap. Any other control byte reads the origin
//! from the bytes that follow it, big-endian.
//!
//! The invariants checked are the ones the crate's documentation states:
//!
//! - [`Line::bytes`] is "the raw encoded bytes", and [`Line::addr`] is the
//!   "address the instruction loads at". So each line's bytes are the next
//!   slice of the input, the lines cover the input with no gap or overlap
//!   (every disassembler renders a byte it cannot decode, and a trailing
//!   partial instruction, as data), and each line's address is the origin plus
//!   its offset, wrapped to the CPU's address width. The CP1610 is
//!   word-addressed, so its address advances by one per two-byte decle.
//! - Only the 65816 emits lines with no bytes: its `.a8`/`.a16`/`.i8`/`.i16`
//!   width directives, which "carry no bytes".
//! - A listing is "reassemblable source text (one instruction per line)": the
//!   lines' texts, in order, each on a line of its own.
//! - `decode_one_*` renders "the same as the slice path": at every line start
//!   with a whole longest instruction's bytes behind it, it returns that
//!   line's text and length.
#![allow(dead_code)]

use isa198x_disasm::Line;

/// Origins a control byte below `0x80` picks for a 16-bit CPU: zero, the last
/// few addresses before the wrap, and two that are not edges at all.
pub const EDGES16: [u16; 8] = [
    0x0000, 0xFFFF, 0xFFFE, 0xFFFD, 0xFFFC, 0xFFFA, 0xFF00, 0x8000,
];

/// Origins for the 68000's 32-bit addresses: the top of its 24-bit bus, the
/// top of 32 bits, and the sign boundary.
pub const EDGES32: [u32; 8] = [
    0x0000_0000,
    0x00FF_FFFE,
    0x00FF_FFFF,
    0x00FF_FFFC,
    0xFFFF_FFFE,
    0xFFFF_FFFF,
    0xFFFF_FFFC,
    0x7FFF_FFFE,
];

/// The most lines a per-line check visits, so a 64 KB input stays quick.
pub const PER_LINE: usize = 512;

/// Wait states to price every timing at: none, one, and the most a `u8` holds.
pub const WAITS: [u8; 3] = [0, 1, 255];

/// Split a 16-bit CPU's input into its origin and its code.
pub fn origin16(data: &[u8]) -> (u16, &[u8]) {
    match data {
        [] => (0, data),
        [control, rest @ ..] if control & 0x80 == 0 => (EDGES16[usize::from(control & 7)], rest),
        [_, hi, lo, rest @ ..] => (u16::from_be_bytes([*hi, *lo]), rest),
        [_, rest @ ..] => (0, rest),
    }
}

/// Split a 68000 input into its 32-bit origin and its code.
pub fn origin32(data: &[u8]) -> (u32, &[u8]) {
    match data {
        [] => (0, data),
        [control, rest @ ..] if control & 0x80 == 0 => (EDGES32[usize::from(control & 7)], rest),
        [_, a, b, c, d, rest @ ..] => (u32::from_be_bytes([*a, *b, *c, *d]), rest),
        [_, rest @ ..] => (0, rest),
    }
}

/// How a CPU's line address advances with the bytes it consumes.
#[derive(Clone, Copy)]
pub enum Step {
    /// One address per byte, in a 16-bit space.
    Byte16,
    /// One address per byte, in a 32-bit space (the 68000).
    Byte32,
    /// One address per two-byte decle, in a 16-bit space (the CP1610).
    Decle16,
}

impl Step {
    fn addr(self, origin: u32, offset: usize) -> u32 {
        match self {
            Step::Byte16 => (origin as u16).wrapping_add(offset as u16).into(),
            Step::Byte32 => origin.wrapping_add(offset as u32),
            Step::Decle16 => (origin as u16).wrapping_add((offset / 2) as u16).into(),
        }
    }
}

/// Check that `lines` tile `code` loaded at `origin`, and return the offset
/// each line starts at. `directives` allows the 65816's byte-less lines.
pub fn tiles(code: &[u8], lines: &[Line], origin: u32, step: Step, directives: bool) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(lines.len());
    let mut at = 0;
    for (i, line) in lines.iter().enumerate() {
        offsets.push(at);
        assert!(
            !line.text.is_empty() && !line.text.contains('\n'),
            "line {i}: text {:?} is not one line of source",
            line.text
        );
        if line.bytes.is_empty() {
            assert!(
                directives,
                "line {i} at offset {at}: no bytes, but only the 65816's width directives carry none: {line:?}"
            );
            continue;
        }
        let end = at + line.bytes.len();
        assert!(
            code.get(at..end) == Some(line.bytes.as_slice()),
            "line {i} at offset {at}: bytes {:02X?} are not the input's next {} bytes {:02X?}",
            line.bytes,
            line.bytes.len(),
            code.get(at..end.min(code.len())),
        );
        let want = step.addr(origin, at);
        assert_eq!(
            line.addr, want,
            "line {i} at offset {at}: address {:#X}, but loaded at {origin:#X} it is at {want:#X}",
            line.addr
        );
        at = end;
    }
    assert_eq!(
        at,
        code.len(),
        "the lines cover {at} of the input's {} bytes",
        code.len()
    );
    offsets
}

/// Check that `listing` holds every line's text, in order, one per line.
pub fn listing(listing: &str, lines: &[Line]) {
    let rows: Vec<&str> = listing.lines().map(str::trim_start).collect();
    let texts: Vec<&str> = lines.iter().map(|line| line.text.trim_start()).collect();
    assert!(
        texts.is_empty() || rows.windows(texts.len()).any(|run| run == texts.as_slice()),
        "the listing is not the lines' texts one per line:\n{listing}\nlines: {texts:?}"
    );
}

/// The memory a `decode_one_*` reads: `code` loaded at `origin`, zero
/// elsewhere, wrapping at the top of the address space.
pub fn memory(code: &[u8], origin: u16) -> impl Fn(u16) -> u8 + '_ {
    move |addr| {
        code.get(usize::from(addr.wrapping_sub(origin)))
            .copied()
            .unwrap_or(0)
    }
}

/// Check that `decode_one` agrees with the slice path at every line start
/// (up to [`PER_LINE`]) that has `longest` bytes of input behind it, and call
/// it at a few addresses that are not line starts as well.
pub fn decode_one_agrees(
    code: &[u8],
    origin: u16,
    lines: &[Line],
    offsets: &[usize],
    longest: usize,
    decode_one: impl Fn(u16, &dyn Fn(u16) -> u8) -> Option<(String, u8)>,
) {
    // Beyond 64 KB the memory wraps onto itself, so the slice and the memory
    // no longer hold the same bytes at the same address.
    let mapped = &code[..code.len().min(0x1_0000)];
    let read = memory(mapped, origin);
    for (line, &at) in lines.iter().zip(offsets).take(PER_LINE) {
        if at + longest > mapped.len() {
            break;
        }
        let one = probe!(decode_one(line.addr as u16, &read));
        assert_eq!(
            one,
            Some((line.text.clone(), line.bytes.len() as u8)),
            "decode_one at {:#06X} (offset {at}) disagrees with the slice path's {line:?}",
            line.addr
        );
    }
    for addr in [origin.wrapping_add(1), 0xFFFF, 0xFFFE, 0x0000] {
        probe!(decode_one(addr, &read));
    }
}

/// Every line, its listing, and the tiling, for a byte-addressed 16-bit CPU.
pub fn byte_cpu(
    code: &[u8],
    origin: u16,
    disassemble: impl Fn(&[u8], u16) -> Vec<Line>,
    list: impl Fn(&[u8], u16) -> String,
) -> (Vec<Line>, Vec<usize>) {
    let lines = probe!(disassemble(code, origin));
    let offsets = tiles(code, &lines, origin.into(), Step::Byte16, false);
    listing(&probe!(list(code, origin)), &lines);
    (lines, offsets)
}

/// The 16-bit words of `code`, big- or little-endian, up to [`PER_LINE`].
pub fn words(code: &[u8], big: bool) -> impl Iterator<Item = u16> + '_ {
    code.chunks_exact(2).take(PER_LINE).map(move |pair| {
        if big {
            u16::from_be_bytes([pair[0], pair[1]])
        } else {
            u16::from_le_bytes([pair[0], pair[1]])
        }
    })
}

/// Check a status result's output masks are disjoint, as every status type's
/// documentation says ("The output masks are disjoint").
pub fn disjoint(what: &str, masks: &[u32]) {
    let mut seen = 0;
    for mask in masks {
        assert!(
            seen & mask == 0,
            "{what}: output masks overlap: {masks:#X?}"
        );
        seen |= mask;
    }
}
