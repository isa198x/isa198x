#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The Z80, with and without the Spectrum Next's Z80N opcodes.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    for z80n in [false, true] {
        check::byte_cpu(
            code,
            origin,
            |code, origin| isa198x_disasm::disassemble_z80(code, origin, z80n),
            |code, origin| isa198x_disasm::listing_z80(code, origin, z80n),
        );
    }
});
