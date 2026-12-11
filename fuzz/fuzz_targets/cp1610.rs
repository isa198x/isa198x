#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

use isa::cp1610;

// The GI CP1610: word-addressed, each 10-bit decle stored as a big-endian
// word, with SDBD changing how the next immediate reads. Then the spec's
// decode, status effects and timing of every word, with and without SDBD.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    let lines = probe!(isa198x_disasm::disassemble_cp1610(code, origin));
    check::tiles(code, &lines, origin.into(), check::Step::Decle16, false);
    check::listing(
        &probe!(isa198x_disasm::listing_cp1610(code, origin)),
        &lines,
    );

    for word in check::words(code, true) {
        // A word above 0x3FF is "outside the decle space": decode, status
        // and timing all document None for it.
        let decle = word <= 0x3FF;
        let insn = cp1610::decode(word);
        assert!(
            decle || insn.is_none(),
            "{word:#06X} decodes outside the decle space"
        );
        if let Some(insn) = insn {
            probe!((insn.mnemonic, insn.base, insn.class, insn.class.name()));
        }
        if let Some(family) = cp1610::mem_family_by_base(word & 0x3C0) {
            probe!(family.mnemonic);
        }
        let status = probe!(cp1610::status::status_effects(word));
        assert!(
            decle || status.is_none(),
            "{word:#06X} has status outside the decle space"
        );
        if let Some(status) = status {
            probe!((status.written(), status.preserved()));
            check::disjoint(
                "CP1610 status",
                &[
                    status.calculated.into(),
                    status.cleared.into(),
                    status.set.into(),
                ],
            );
        }
        for sdbd in [false, true] {
            let timing = probe!(cp1610::timing::timing(word, sdbd));
            assert!(
                decle || timing.is_none(),
                "{word:#06X} has timing outside the decle space"
            );
            if let Some(timing) = timing {
                let (least, greatest) = probe!(timing.bounds());
                assert!(
                    least.total(0) <= greatest.total(0),
                    "{word:#06X}: least {least:?} costs more than greatest {greatest:?}"
                );
                for waits in check::WAITS {
                    probe!((least.total(waits), greatest.total(waits)));
                }
            }
        }
    }
});
