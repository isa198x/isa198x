#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

use isa::m68k::status::{StatusEffects, condition_reads, immediate_effects};
use isa198x_disasm::{disassemble_68000, listing_68000, m68k_status, m68k_timing};

// The 68000 at a 32-bit origin, and the timing and condition-code effects of
// the instruction at every line start.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin32(data);
    let lines = probe!(disassemble_68000(code, origin));
    let offsets = check::tiles(code, &lines, origin, check::Step::Byte32, false);
    check::listing(&probe!(listing_68000(code, origin)), &lines);

    for (line, &at) in lines.iter().zip(&offsets).take(check::PER_LINE) {
        let rest = &code[at..];
        let timing = probe!(m68k_timing(rest));
        let status = probe!(m68k_status(rest));
        // Both say: "Returns `None` for a word the decoder leaves as data",
        // and that nothing but `MOVEM`'s register list is read past the
        // opcode word. So the test is whether the decoder leaves the word as
        // data with room for every extension word, not whether the input
        // happened to end inside the instruction.
        if opcode_is_data(rest) {
            assert!(
                timing.is_none() && status.is_none(),
                "the decoder leaves {line:?} as data, but timing is {timing:?} and status {status:?}"
            );
        }
        if let Some(timing) = timing {
            for waits in check::WAITS {
                let (fewest, most) = probe!(timing.bounds(waits));
                assert!(
                    fewest <= most,
                    "{line:?}: bounds({waits}) gives fewest {fewest} above most {most}"
                );
            }
        }
        if let Some(status) = status {
            effects(&status);
        }
    }

    // The pieces m68k_status calls, with operands straight from the input.
    for word in check::words(code, true).take(16) {
        probe!(condition_reads(word as u8));
        for mnemonic in ["ANDI", "ORI", "EORI", "MOVE", ""] {
            if let Some(status) = probe!(immediate_effects(mnemonic, word)) {
                effects(&status);
            }
        }
    }
});

/// Whether the decoder leaves the word at the start of `code` as data even
/// when every extension word it could want is there: the instruction's own
/// bytes, then zeros to the longest 68000 instruction.
fn opcode_is_data(code: &[u8]) -> bool {
    let mut padded = code[..code.len().min(LONGEST)].to_vec();
    padded.resize(LONGEST, 0);
    disassemble_68000(&padded, 0)
        .first()
        .is_none_or(|line| line.text.starts_with("dc."))
}

/// The longest 68000 instruction: an opcode word and four extension words.
const LONGEST: usize = 10;

fn effects(status: &StatusEffects) {
    probe!((status.written(), status.preserved()));
    check::disjoint(
        "68000 status",
        &[
            status.calculated.into(),
            status.cleared.into(),
            status.set.into(),
            status.undefined.into(),
        ],
    );
}
