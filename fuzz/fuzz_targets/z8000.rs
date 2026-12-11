#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

use isa::z8000::{self, Size};
use isa198x_disasm::{
    disassemble_z8000, disassemble_z8001, listing_z8000, listing_z8001, z8000_cycles,
};

const SIZES: [Size; 5] = [
    Size::Byte,
    Size::Word,
    Size::Long,
    Size::Quad,
    Size::Address,
];

// The Zilog Z8000 in both models, the non-segmented Z8002 and the segmented
// Z8001; the cycles of the instruction at every line start; the condition
// and flag effects of every decoded mnemonic; and the spec's per-family
// decode lookups, fed the fields of every word.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    for seg in [false, true] {
        let (disassemble, list): (fn(&[u8], u16) -> _, fn(&[u8], u16) -> _) = if seg {
            (disassemble_z8001, listing_z8001)
        } else {
            (disassemble_z8000, listing_z8000)
        };
        let (lines, offsets) = check::byte_cpu(code, origin, disassemble, list);
        for (line, &at) in lines.iter().zip(&offsets).take(check::PER_LINE) {
            let cycles = probe!(z8000_cycles(&code[at..], seg));
            let mnemonic = line.text.split(' ').next().unwrap_or_default();
            // "Returns `None` for a word the decoder leaves as data."
            if matches!(mnemonic, "word" | "byte") {
                assert!(
                    cycles.is_none(),
                    "seg {seg}: the decoder leaves {line:?} as data, but cycles are {cycles:?}"
                );
                continue;
            }
            // "The fewest and the most."
            if let Some((fewest, Some(most))) = cycles {
                assert!(
                    fewest <= most,
                    "seg {seg}: {line:?}: fewest {fewest} above most {most}"
                );
            }
            let cc = line.bytes.get(1).copied().unwrap_or(0);
            for cc in [None, Some(cc), Some(cc >> 4)] {
                if let Some(status) = probe!(z8000::status::status_effects(mnemonic, cc)) {
                    effects(&status);
                }
            }
            if let Some(status) = probe!(z8000::status::flag_effects(mnemonic, cc)) {
                effects(&status);
            }
        }
    }

    for word in check::words(code, true).take(64) {
        let [top, low] = word.to_be_bytes();
        let (high, nib) = (low >> 4, low & 0xF);
        probe!(z8000::extended_or_reserved(word));
        probe!(z8000::cc_name(nib));
        probe!(z8000::status::condition_reads(nib));
        probe!(z8000::ldb_short_reg(top));
        probe!(z8000::mode_of(top >> 6, word & 0xF0));
        for seg in [false, true] {
            probe!(z8000::word_ctrl_name(nib, seg));
        }
        probe!(z8000::decode(top, u16::from(high)).map(|i| i.mnemonic));
        probe!(z8000::mono_decode(top, nib).map(|i| i.mnemonic));
        probe!(z8000::stack_decode(top).map(|i| i.mnemonic));
        for right in [false, true] {
            probe!(z8000::shift_decode(top & 0x3F, nib, right).map(|i| i.mnemonic));
        }
        probe!(z8000::rotate_decode(top & 0x3F, nib >> 2).map(|i| i.mnemonic));
        probe!(z8000::dynamic_shift_decode(top & 0x3F, nib).map(|i| i.mnemonic));
        probe!(z8000::extend_decode(nib).map(|i| i.mnemonic));
        probe!(z8000::bit_decode(top).map(|i| i.mnemonic));
        probe!(z8000::muldiv_decode(top).map(|i| i.mnemonic));
        probe!(z8000::block_decode(top, nib, high).map(|i| i.mnemonic));
        probe!(z8000::simple_io_indirect(top).map(|i| i.mnemonic));
        probe!(z8000::misc_decode(top).map(|(i, store)| (i.mnemonic, store)));
        probe!(z8000::based_decode(top).map(|(i, store)| (i.mnemonic, store)));
        probe!(z8000::memory_immediate_decode(top, high, nib).map(|i| i.mnemonic));
        probe!(z8000::multiple_decode(top, high, nib).map(|i| i.mnemonic));
        probe!(z8000::adjust_decode(top, nib).map(|i| i.mnemonic));
        for size in SIZES {
            probe!(z8000::reg_aligned(word & 0xF, size));
            probe!(z8000::simple_io_direct(size, nib).map(|i| i.mnemonic));
            probe!(z8000::block_io_decode(size, nib, high).map(|i| i.mnemonic));
        }
    }
});

fn effects(status: &z8000::status::StatusEffects) {
    probe!((status.written(), status.preserved()));
    check::disjoint(
        "Z8000 status",
        &[
            status.calculated.into(),
            status.cleared.into(),
            status.set.into(),
            status.undefined.into(),
        ],
    );
}
