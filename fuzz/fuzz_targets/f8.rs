#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The Fairchild F8 (3850).
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_f8,
        isa198x_disasm::listing_f8,
    );
});
