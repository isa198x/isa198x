#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

use isa::mos6809::{self, timing::ConditionCodeEffects, timing::InterruptConditionCodes};

/// Mode labels the 6809's timing methods take, and one they do not.
const MODES: [&str; 10] = [
    "inherent",
    "immediate",
    "direct",
    "indexed",
    "extended",
    "relative",
    "relative long",
    "register pair",
    "register set",
    "bogus",
];

// The 6809 through both entry points, then its timing and condition-code
// tables, each asked about an instruction and an operand byte (a postbyte,
// register mask or condition-code mask) taken from the input. 5 bytes is the
// longest instruction.
fuzz_target!(|data: &[u8]| {
    let (origin, code) = check::origin16(data);
    let (lines, offsets) = check::byte_cpu(
        code,
        origin,
        isa198x_disasm::disassemble_6809,
        isa198x_disasm::listing_6809,
    );
    check::decode_one_agrees(code, origin, &lines, &offsets, 5, |addr, read| {
        isa198x_disasm::decode_one_6809(addr, read)
    });

    for pair in code.chunks(2).take(64) {
        let insn = &mos6809::SET[usize::from(pair[0]) % mos6809::SET.len()];
        let byte = pair.get(1).copied().unwrap_or(0);
        probe!(insn.mnemonic);
        probe!(mos6809::timing::indexed_cost(byte));
        probe!(mos6809::index_reg_name(byte));
        probe!(mos6809::transfer_reg_name(byte));
        probe!(insn.stack_effects(byte));
        probe!(insn.transfer_effects(byte));
        if let Some(fixed) = probe!(insn.immediate_cc_effects(byte)) {
            effects(&fixed.condition_codes);
        }
        if let Some(fixed) = probe!(insn.fixed_inherent_effects()) {
            effects(&fixed.condition_codes);
        }
        for mode in MODES {
            probe!(insn.branch_effects(mode));
            for postbyte in [Some(byte), None] {
                if let Some(memory) = probe!(insn.memory_effects(mode, postbyte)) {
                    effects(&memory.condition_codes);
                }
            }
        }
        for mask in [Some(byte), None] {
            let Some(interrupt) = probe!(insn.interrupt_effects(mask)) else {
                continue;
            };
            let (minimum, ceiling) = probe!(interrupt.timing.bounds());
            // "A wait's minimum is never its ceiling": an unbounded wait has
            // none, and a bounded one is no lower than its minimum.
            if let Some(ceiling) = ceiling {
                assert!(minimum <= ceiling, "{interrupt:?}: minimum above ceiling");
            }
            probe!(interrupt.timing.rti_cycles(byte));
            match interrupt.condition_codes {
                InterruptConditionCodes::AtHandlerEntry(cc)
                | InterruptConditionCodes::BeforeWait(cc) => effects(&cc),
                _ => {}
            }
            if let Some(cc) = interrupt.stacked_condition_codes {
                effects(&cc);
            }
        }
    }
});

fn effects(cc: &ConditionCodeEffects) {
    probe!((cc.written(), cc.preserved()));
    check::disjoint(
        "6809 condition codes",
        &[
            cc.calculated.into(),
            cc.cleared.into(),
            cc.set.into(),
            cc.undefined.into(),
        ],
    );
}
