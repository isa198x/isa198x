#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The PC Engine's HuC6280: the 6502 set plus its extension, which wins any opcode both define.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_huc6280,
        isa198x_disasm::listing_huc6280,
    );
});
