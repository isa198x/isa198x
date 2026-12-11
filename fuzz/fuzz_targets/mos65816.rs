#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The 65816 in native mode, which tracks the accumulator and index widths
// through REP and SEP and emits a byte-less directive when one changes.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    let lines = probe!(isa198x_disasm::disassemble_65816(code, origin));
    check::tiles(code, &lines, origin.into(), check::Step::Byte16, true);
    check::listing(&probe!(isa198x_disasm::listing_65816(code, origin)), &lines);
});
