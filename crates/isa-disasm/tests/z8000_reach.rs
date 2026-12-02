//! Every form in the Z8000 manual can come out of the disassembler.
//!
//! [`isa::z8000::timing::ROWS`] transcribes chapter 6 of Zilog's *Z8000 CPU
//! Technical Manual*: every instruction in every addressing mode, 420 forms.
//! The spec's encoding tables were built separately, one instruction group at a
//! time, and the opcode sweeps that check them cannot see a group that is
//! missing: it decodes to `word` data, and data is skipped. Three gaps got
//! through that way (asm198x#1123, #1131, #1142). This test measures
//! completeness against the manual's own list instead: it disassembles the
//! whole first-word space, in both models, and every manual form must be
//! produced at least once.

use isa::z8000::timing::{ROWS, Shape};
use std::collections::BTreeSet;

/// The shapes of a disassembled operand list, read the way `z8000_cycles`
/// reads them. Condition codes, flags and control registers have no shape.
fn shapes(first: u8, operands: &str) -> Vec<Shape> {
    let mut out = Vec::new();
    for op in operands.split(',').filter(|o| !o.is_empty()) {
        let shape = if op.starts_with('@') {
            Shape::Indirect
        } else if op.starts_with('#') {
            if first >> 4 == 0xC {
                Shape::ShortImmediate
            } else {
                Shape::Immediate
            }
        } else if let Some((base, index)) = op.split_once('(') {
            match (base.starts_with('r'), index.starts_with('#')) {
                (true, true) => Shape::BaseAddress,
                (true, false) => Shape::BaseIndexed,
                (false, _) => Shape::Indexed,
            }
        } else if op.starts_with(|c: char| c.is_ascii_digit() || c == '<') {
            Shape::Direct
        } else if op.strip_prefix('r').is_some_and(|r| {
            r.trim_start_matches(['h', 'l', 'r', 'q'])
                .parse::<u8>()
                .is_ok()
        }) {
            Shape::Register
        } else {
            continue;
        };
        out.push(shape);
    }
    out
}

/// The second words tried after each first word. Each is there for a family
/// whose second word has a fixed layout: a shift count (1, −1 as a word and as
/// a byte), `LDM`'s register and count, a dynamic shift's or base-indexed
/// form's register, a replicated byte immediate, a long segmented address, and
/// the block instructions' control nibbles.
const SECOND: [u16; 11] = [
    0x0001, 0xFFFF, 0x00FF, 0x0102, 0x0200, 0x0505, 0x8000, 0x0218, 0x0018, 0x0008, 0x021E,
];

/// What follows them: a segmented address then a byte immediate, or byte
/// immediates throughout.
const REST: [[u8; 6]; 2] = [
    [0x80, 0x00, 0x12, 0x34, 0x05, 0x05],
    [0x05, 0x05, 0x05, 0x05, 0x05, 0x05],
];

/// A form as one comparable string: `Shape` has no ordering of its own.
fn key(mnemonic: &str, shapes: &[Shape]) -> String {
    format!("{mnemonic} {shapes:?}")
}

#[test]
fn every_manual_form_disassembles() {
    let mut reached = BTreeSet::new();
    for seg in [false, true] {
        for first in 0..=0xFFFFu16 {
            for second in SECOND {
                for rest in REST {
                    let mut code = first.to_be_bytes().to_vec();
                    code.extend(second.to_be_bytes());
                    code.extend(rest);
                    let lines = if seg {
                        isa198x_disasm::disassemble_z8001(&code, 0x1000)
                    } else {
                        isa198x_disasm::disassemble_z8000(&code, 0x1000)
                    };
                    let text = &lines[0].text;
                    let (mnemonic, operands) = text.split_once(' ').unwrap_or((text, ""));
                    if mnemonic == "word" {
                        continue;
                    }
                    reached.insert(key(
                        &mnemonic.to_ascii_uppercase(),
                        &shapes(code[0], operands),
                    ));
                }
            }
        }
    }
    let unreached: Vec<String> = ROWS
        .iter()
        .filter(|r| !reached.contains(&key(r.mnemonic, r.operands)))
        .map(|r| format!("{} {:?} (manual page {})", r.mnemonic, r.operands, r.page))
        .collect();
    assert!(
        unreached.is_empty(),
        "{} of the manual's {} forms never disassemble:\n{}",
        unreached.len(),
        ROWS.len(),
        unreached.join("\n")
    );
}
