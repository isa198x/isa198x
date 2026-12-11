#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

use isa::tms9900::{self, status::Status, timing};

// The TI TMS9900: big-endian words with up to two extension words, and a
// trailing odd byte as data. Then the spec's decode, timing, access split and
// status effects of every word.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_tms9900,
        isa198x_disasm::listing_tms9900,
    );
    for word in check::words(code, true) {
        if let Some(insn) = tms9900::decode(word) {
            probe!((insn.mnemonic, insn.base, insn.class, insn.class.name()));
        }
        let cost = probe!(timing::timing(word));
        if let Some(bounds) = cost.and_then(timing::Timing::bounds) {
            let (least, greatest) = probe!(bounds);
            // "The least and greatest cost."
            assert!(
                least.clocks(0) <= greatest.clocks(0),
                "{word:#06X}: least {least:?} costs more than greatest {greatest:?}"
            );
            for waits in check::WAITS {
                probe!((least.clocks(waits), greatest.clocks(waits)));
            }
        }
        let split = probe!(timing::access_split(word));
        // "`None` where [`timing`] has no timing, or for an undefined opcode."
        if cost.is_none() {
            assert!(
                split.is_none(),
                "{word:#06X}: no timing, but accesses {split:?}"
            );
        }
        if let Some((low, high)) = split {
            probe!((low.total(), high.total()));
        }
        probe!(timing::shift_cost_from_r0(word));
        if let Some(Status::Known(status)) = probe!(tms9900::status::status_effects(word)) {
            probe!((status.written(), status.preserved()));
            check::disjoint(
                "TMS9900 status",
                &[
                    status.calculated.into(),
                    status.cleared.into(),
                    status.set.into(),
                ],
            );
        }
    }
});
