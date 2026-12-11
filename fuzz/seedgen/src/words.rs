//! Seeds for the word CPUs, whose specs give each instruction's first word
//! (or, for the 68000, its whole encoding): one seed per form, followed by
//! extension words for the forms that read them, plus sweeps over the
//! addressing-mode fields an exemplar holds at one value.

use isa198x_disasm::{self as disasm, Line};

use crate::{Exemplar, Seeds, emit, is_data, origin16, origin32, slug};

/// Require the seed's first line, disassembled at origin 0, to be code.
fn first_is_code<'a>(
    target: &'a str,
    disassemble: &'a dyn Fn(&[u8]) -> Vec<Line>,
) -> impl Fn(&str, &[u8], &[u8]) + 'a {
    move |name, code, _| {
        let lines = disassemble(code);
        let first = lines.first().map_or("", |line| line.text.as_str());
        assert!(
            !first.is_empty() && !is_data(first),
            "{target}/{name}: the exemplar disassembles as data: {lines:?}"
        );
    }
}

/// Words as bytes, big- or little-endian.
fn bytes(words: &[u16], big: bool) -> Vec<u8> {
    words
        .iter()
        .flat_map(|w| {
            if big {
                w.to_be_bytes()
            } else {
                w.to_le_bytes()
            }
        })
        .collect()
}

fn plain(list: Vec<Exemplar>) -> Vec<(Exemplar, Vec<u8>)> {
    list.into_iter().map(|e| (e, Vec::new())).collect()
}

pub fn all(seeds: &mut Seeds) {
    m68k(seeds);
    pdp11(seeds);
    tms9900(seeds);
    cp1610(seeds);
    z8000(seeds);
}

/// The 68000's `exemplars()`: every operand shape of every form, with its
/// extension words.
fn m68k(seeds: &mut Seeds) {
    let list: Vec<Exemplar> = isa::m68k::exemplars()
        .into_iter()
        .map(|e| (slug(&[e.row.mnemonic, &e.row.mode]), e.bytes))
        .collect();
    let disassemble = |code: &[u8]| disasm::disassemble_68000(code, 0);
    let check = first_is_code("m68k", &disassemble);
    emit(seeds, "m68k", "", &[], origin32, &plain(list), Some(&check));
}

/// Extension words that follow a word CPU's exemplar: an address or index
/// displacement, then an immediate.
const EXTENSION: [u16; 2] = [0x1234, 0x0056];

/// The PDP-11's instructions, each followed by two extension words, then
/// `MOV` with every source and every destination mode and register, which
/// the exemplars hold at one value.
fn pdp11(seeds: &mut Seeds) {
    let mut list = Vec::new();
    for insn in isa::pdp11::INSTRUCTIONS {
        let words = [insn.exemplar(), EXTENSION[0], EXTENSION[1]];
        list.push((
            slug(&[insn.mnemonic, insn.class.name()]),
            bytes(&words, false),
        ));
    }
    for field in 0..0o100u16 {
        let source = [0o010000 | field << 6, EXTENSION[0], EXTENSION[1]];
        list.push((format!("mov-src-{field:02o}"), bytes(&source, false)));
        let destination = [0o010000 | field, EXTENSION[0], EXTENSION[1]];
        list.push((format!("mov-dst-{field:02o}"), bytes(&destination, false)));
    }
    let disassemble = |code: &[u8]| disasm::disassemble_pdp11(code, 0);
    let check = first_is_code("pdp11", &disassemble);
    emit(
        seeds,
        "pdp11",
        "",
        &[],
        origin16,
        &plain(list),
        Some(&check),
    );
}

/// The TMS9900's instructions, each followed by two extension words, then
/// `MOV` with every pair of source and destination addressing modes.
fn tms9900(seeds: &mut Seeds) {
    let mut list = Vec::new();
    for insn in isa::tms9900::INSTRUCTIONS {
        let words = [insn.exemplar(), EXTENSION[0], EXTENSION[1]];
        list.push((
            slug(&[insn.mnemonic, insn.class.name()]),
            bytes(&words, true),
        ));
    }
    for ts in 0..4u16 {
        for td in 0..4u16 {
            // Register 1 in each field: indexed mode with R0 is symbolic.
            let word = 0xC000 | td << 10 | 1 << 6 | ts << 4 | 1;
            let words = [word, EXTENSION[0], EXTENSION[1]];
            list.push((format!("mov-ts{ts}-td{td}"), bytes(&words, true)));
        }
    }
    let disassemble = |code: &[u8]| disasm::disassemble_tms9900(code, 0);
    let check = first_is_code("tms9900", &disassemble);
    emit(
        seeds,
        "tms9900",
        "",
        &[],
        origin16,
        &plain(list),
        Some(&check),
    );
}

/// The CP1610's instructions, the memory families in all eight modes, the
/// branch page, `SDBD` before an immediate, and one seed holding every decle
/// in turn, each followed by a zero word. The decle space is only 1,024
/// words, so the sweep reaches every first word the decoder can see.
fn cp1610(seeds: &mut Seeds) {
    use isa::cp1610;
    let mut list = Vec::new();
    for insn in cp1610::INSTRUCTIONS {
        let words = [insn.exemplar(), 0x0012];
        list.push((
            slug(&[insn.mnemonic, insn.class.name()]),
            bytes(&words, true),
        ));
    }
    for family in cp1610::MEM_FAMILIES {
        // `MVO` has no immediate form, so its mode 7 is not an instruction.
        let modes = if family.store { 0..7u16 } else { 0..8u16 };
        for mode in modes {
            let words = [family.base | mode << 3 | 1, 0x0012, 0x0034];
            list.push((
                slug(&[family.mnemonic, &format!("mode{mode}")]),
                bytes(&words, true),
            ));
        }
    }
    for cond in 0..0x40u16 {
        // A zero magnitude: only `NOPP` (0x208) decodes with any other.
        let words = [0x200 | cond, 0x0000];
        list.push((format!("branch-{cond:02x}"), bytes(&words, true)));
    }
    let checked = list.len();
    // `SDBD`, then `MVII` reading a two-decle immediate.
    list.push((
        "sdbd-mvii".into(),
        bytes(&[0x0001, 0x02B9, 0x0034, 0x0012], true),
    ));
    let every: Vec<u16> = (0..0x400u16).flat_map(|w| [w, 0]).collect();
    list.push(("every-decle".into(), bytes(&every, true)));
    let disassemble = |code: &[u8]| disasm::disassemble_cp1610(code, 0);
    let first = first_is_code("cp1610", &disassemble);
    // Branch conditions other than NOPP's with a zero magnitude decode; the
    // others in the branch page are data by design, so are not checked.
    let check = |name: &str, code: &[u8], exemplar: &[u8]| {
        let index: usize = name[..4].parse().expect("a numbered seed");
        let nopp = name.ends_with("branch-08") || !name.contains("-branch-");
        if index < checked && nopp {
            first(name, code, exemplar);
        }
    };
    emit(
        seeds,
        "cp1610",
        "",
        &[],
        origin16,
        &plain(list),
        Some(&check),
    );
}

/// Every Z8000 family table's exemplars, in each mode the spec's rows give
/// the entry and in both models, followed by the extension words that model
/// reads: a long segmented address on the Z8001, a short one on the Z8002,
/// then byte immediates.
fn z8000(seeds: &mut Seeds) {
    use isa::z8000::{self as z, rows};
    let rows: Vec<_> = rows().collect();
    let modes_of = |mnemonic: &str| -> Vec<String> {
        rows.iter()
            .filter(|row| row.mnemonic == mnemonic)
            .map(|row| row.mode.to_string())
            .collect()
    };
    // (name, seg, words): `seg` is the model a moded exemplar was built for,
    // or `None` for one that is the same in both.
    let mut found: Vec<(String, Option<bool>, Vec<u16>)> = Vec::new();
    let moded = |found: &mut Vec<_>, mnemonic: &str, f: &dyn Fn(&str, bool) -> Option<Vec<u16>>| {
        for mode in modes_of(mnemonic) {
            for seg in [false, true] {
                if let Some(words) = f(&mode, seg) {
                    found.push((
                        slug(&[mnemonic, &mode, if seg { "z8001" } else { "z8002" }]),
                        Some(seg),
                        words,
                    ));
                }
            }
        }
    };
    for i in z::INSTRUCTIONS {
        // Finding (#82): `Insn::exemplar` documents "`None` for a mode this entry
        // does not allow", but it never reads the entry's `modes`, so it
        // returns a word for any mode label it knows (the store `LDL`'s
        // "register" gives 0x9D22, which disassembles as data). The modes are
        // filtered here instead, by the entry's own mask and store flag.
        let allowed = |mode: &str| {
            let label = mode.strip_suffix(", store").unwrap_or(mode);
            let bit = match label {
                "immediate" => z::IM,
                "indirect register" => z::IR,
                "direct address" => z::DA,
                "indexed" => z::X,
                "register" => z::R,
                _ => 0,
            };
            i.modes & bit != 0 && mode.ends_with(", store") == i.store
        };
        moded(&mut found, i.mnemonic, &|mode, seg| {
            allowed(mode)
                .then(|| i.exemplar(mode, seg))
                .flatten()
                .map(|w| vec![w])
        });
    }
    for i in z::CONTROL {
        moded(&mut found, i.mnemonic, &|mode, seg| {
            i.exemplar(mode, seg).map(|w| vec![w])
        });
    }
    for i in z::BASED {
        moded(&mut found, i.mnemonic, &|mode, seg| {
            i.exemplar(mode, seg).map(|(a, b)| vec![a, b])
        });
    }
    for i in z::MEMORY_IMMEDIATE {
        moded(&mut found, i.mnemonic, &|mode, seg| {
            i.exemplar(mode, seg).map(|w| vec![w])
        });
    }
    for i in z::MULTIPLE {
        moded(&mut found, i.mnemonic, &|mode, seg| {
            i.exemplar(mode, seg).map(|(a, b)| vec![a, b])
        });
    }
    let mut fixed = |mnemonic: &str, family: &str, words: Vec<u16>| {
        found.push((slug(&[mnemonic, family]), None, words));
    };
    for i in z::MONO {
        fixed(i.mnemonic, "monadic", vec![i.exemplar()]);
    }
    for i in z::STACK {
        fixed(i.mnemonic, "stack", vec![i.exemplar()]);
    }
    for i in z::SHIFTS {
        let (word, count) = i.exemplar();
        fixed(
            i.mnemonic,
            i.kind.name(),
            [word].into_iter().chain(count).collect(),
        );
    }
    for i in z::DYNAMIC_SHIFTS {
        let (a, b) = i.exemplar();
        fixed(i.mnemonic, "dynamic shift", vec![a, b]);
    }
    for i in z::EXTENDS {
        fixed(i.mnemonic, "extend", vec![i.exemplar()]);
    }
    for i in z::BITS {
        fixed(i.mnemonic, "bit", vec![i.exemplar()]);
    }
    for i in z::MULDIV {
        fixed(i.mnemonic, "multiply divide", vec![i.exemplar()]);
    }
    for i in z::BLOCK {
        let (a, b) = i.exemplar();
        fixed(i.mnemonic, i.shape.name(), vec![a, b]);
    }
    for i in z::SIMPLE_IO {
        let (a, b) = i.exemplar();
        fixed(i.mnemonic, "port", vec![a, b]);
    }
    for i in z::BLOCK_IO {
        let (a, b) = i.exemplar();
        fixed(i.mnemonic, "block port", vec![a, b]);
    }
    for i in z::CONTROLS {
        fixed(i.mnemonic, i.kind.name(), vec![i.exemplar()]);
    }
    for i in z::MISC {
        let (word, more) = i.exemplar();
        fixed(
            i.mnemonic,
            i.kind.name(),
            [word].into_iter().chain(more).collect(),
        );
    }
    for i in z::ADJUSTS {
        fixed(i.mnemonic, "decimal adjust", vec![i.exemplar()]);
    }

    // Extension words to try after an exemplar, first to last, per model: an
    // address (long and segmented on the Z8001) then byte immediates, which
    // the Z8000 replicates into both halves of a word; byte immediates
    // throughout; and a 16-bit immediate.
    let tails = |model: bool| -> [&'static [u16]; 3] {
        if model {
            [
                &[0x8100, 0x1234, 0x0505, 0x0505],
                &[0x0505, 0x0505, 0x0505, 0x0505],
                &[0x1234, 0x5678, 0x0505, 0x0505],
            ]
        } else {
            [
                &[0x1234, 0x0505, 0x0505],
                &[0x0505, 0x0505, 0x0505],
                &[0x1234, 0x5678, 0x0505],
            ]
        }
    };
    let disassemble = |code: &[u8], model: bool| {
        if model {
            disasm::disassemble_z8001(code, 0)
        } else {
            disasm::disassemble_z8000(code, 0)
        }
    };
    let mut list = Vec::new();
    for (name, seg, words) in found {
        for model in seg.map_or(vec![false, true], |seg| vec![seg]) {
            let name = if seg.is_some() {
                name.clone()
            } else {
                format!("{name}-{}", if model { "z8001" } else { "z8002" })
            };
            // The first tail after which the exemplar decodes as code.
            let code = tails(model)
                .into_iter()
                .map(|tail| bytes(&[words.as_slice(), tail].concat(), true))
                .find(|code| {
                    let lines = disassemble(code, model);
                    lines.first().is_some_and(|line| !is_data(&line.text))
                });
            let Some(code) = code else {
                panic!(
                    "z8000/{name}: the exemplar {words:04X?} disassembles as data after every tail"
                );
            };
            list.push(((name, code), Vec::new()));
        }
    }
    // Every first word, as the crate's own `z8000_reach` test sweeps them:
    // one seed per top byte, each second byte in turn followed by two
    // replicated-byte words, which serve as a short address, a byte
    // immediate or a count. The exemplars hold each family's fields at one
    // value; this reaches the rest, such as `PUSH @Rn,#imm` and the
    // condition codes `JP` and `RET` print without.
    for top in 0..=0xFFu8 {
        let code: Vec<u8> = (0..=0xFFu8)
            .flat_map(|low| [top, low, 0x05, 0x05, 0x05, 0x05])
            .collect();
        list.push(((format!("first-word-{top:02x}"), code), Vec::new()));
    }
    emit(seeds, "z8000", "", &[], origin16, &list, None);
}
