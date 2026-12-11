#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The NMOS 6502 through both entry points: the slice and the memory-read
// callback Emu198x's debugger uses. 3 bytes is the longest instruction.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    let (lines, offsets) = check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_6502,
        isa198x_disasm::listing_6502,
    );
    check::decode_one_agrees(code, origin, &lines, &offsets, 3, |addr, read| {
        isa198x_disasm::decode_one_6502(addr, read)
    });
});
