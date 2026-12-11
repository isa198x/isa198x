#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

// The DEC PDP-11: little-endian words with up to two extension words, and a
// trailing odd byte as data. Then the spec's own decode of every word.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_pdp11,
        isa198x_disasm::listing_pdp11,
    );
    for word in check::words(code, false) {
        if let Some(insn) = isa::pdp11::decode(word) {
            probe!((insn.mnemonic, insn.base, insn.class, insn.class.name()));
        }
    }
});
