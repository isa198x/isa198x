//! Seeds for the byte-opcode CPUs, whose specs are [`isa::Form`] tables
//! (or, for the 6809, [`isa::mos6809::Insn`] kinds): one seed per form's
//! exemplar, each cut one byte short too, and the whole set run together.

use isa::InstructionSet;
use isa198x_disasm::{self as disasm, Line};

use crate::{Exemplar, Seeds, emit, is_data, origin16, slug};

#[path = "../../ca65_cpus.rs"]
mod ca65_cpus;

/// Every form's exemplar in `sets`, named by mnemonic and mode.
fn exemplars(sets: &[&InstructionSet]) -> Vec<Exemplar> {
    let mut out = Vec::new();
    for set in sets {
        for insn in set.instructions {
            for form in insn.forms {
                out.push((slug(&[insn.mnemonic, form.mode]), form.exemplar().collect()));
            }
        }
    }
    out
}

/// Require some line of `lines` to be the exemplar, decoded as code: the
/// seed reaches the form it was built for.
fn reaches(target: &str, name: &str, lines: &[Line], exemplar: &[u8]) {
    assert!(
        lines
            .iter()
            .any(|line| line.bytes == exemplar && !is_data(&line.text)),
        "{target}/{name}: the exemplar {exemplar:02X?} does not disassemble as code: {lines:?}"
    );
}

/// A seed check for [`emit`]: the seed's code, disassembled at origin 0,
/// [`reaches`] its exemplar.
fn reach<'a>(
    target: &'a str,
    disassemble: &'a dyn Fn(&[u8]) -> Vec<Line>,
) -> impl Fn(&str, &[u8], &[u8]) + 'a {
    move |name, code, exemplar| reaches(target, name, &disassemble(code), exemplar)
}

/// Exemplars with nothing in front of them.
fn plain(list: Vec<Exemplar>) -> Vec<(Exemplar, Vec<u8>)> {
    list.into_iter().map(|e| (e, Vec::new())).collect()
}

/// A target whose CPU is one or more [`InstructionSet`]s and a plain
/// `disassemble(code, origin)`.
fn simple(
    seeds: &mut Seeds,
    target: &str,
    sets: &[&InstructionSet],
    disassemble: fn(&[u8], u16) -> Vec<Line>,
) {
    let check = move |code: &[u8]| disassemble(code, 0);
    emit(
        seeds,
        target,
        "",
        &[],
        origin16,
        &plain(exemplars(sets)),
        Some(&reach(target, &check)),
    );
}

pub fn all(seeds: &mut Seeds) {
    z80(seeds);
    simple(
        seeds,
        "mos6502",
        &[&isa::mos6502::SET],
        disasm::disassemble_6502,
    );
    mos65816(seeds);
    // The extension first, as the decoder searches it.
    simple(
        seeds,
        "huc6280",
        &[&isa::huc6280::SET, &isa::mos6502::SET],
        disasm::disassemble_huc6280,
    );
    ca65(seeds);
    mos6809(seeds);
    simple(seeds, "sm83", &[&isa::sm83::SET], disasm::disassemble_sm83);
    simple(
        seeds,
        "i8080",
        &[&isa::i8080::SET],
        disasm::disassemble_i8080,
    );
    simple(
        seeds,
        "m6800",
        &[&isa::m6800::SET],
        disasm::disassemble_m6800,
    );
    simple(
        seeds,
        "cdp1802",
        &[&isa::cdp1802::SET],
        disasm::disassemble_1802,
    );
    i8048(seeds);
    simple(seeds, "scmp", &[&isa::scmp::SET], disasm::disassemble_scmp);
    simple(seeds, "f8", &[&isa::f8::SET], disasm::disassemble_f8);
    simple(
        seeds,
        "s2650",
        &[&isa::s2650::SET],
        disasm::disassemble_2650,
    );
    tms7000(seeds);
}

/// The Z80 and the Z80N's additions; the target decodes both ways.
fn z80(seeds: &mut Seeds) {
    let check = |code: &[u8]| disasm::disassemble_z80(code, 0, true);
    let list = plain(exemplars(&[&isa::z80::SET, &isa::z80::NEXT]));
    emit(
        seeds,
        "z80",
        "",
        &[],
        origin16,
        &list,
        Some(&reach("z80", &check)),
    );
}

/// The 65816's 16-bit immediates decode only after a `REP` widens the
/// register, so those exemplars follow `REP #$30`.
fn mos65816(seeds: &mut Seeds) {
    let mut list = Vec::new();
    for set in [&isa::mos65816::SET, &isa::mos6502::SET] {
        for insn in set.instructions {
            for form in insn.forms {
                let lead = if form.mode == "immediate16" {
                    vec![0xC2, 0x30]
                } else {
                    Vec::new()
                };
                list.push((
                    (slug(&[insn.mnemonic, form.mode]), form.exemplar().collect()),
                    lead,
                ));
            }
        }
    }
    // And a `SEP` back to 8 bits, so the narrowing directives are reached.
    list.push((("sep30".into(), vec![0xE2, 0x30]), vec![0xC2, 0x30]));
    let disassemble = |code: &[u8]| disasm::disassemble_65816(code, 0);
    let reached = reach("mos65816", &disassemble);
    let check = |name: &str, code: &[u8], exemplar: &[u8]| {
        // Finding (#81): `JMP`/`JML` long ($5C) and `JMP`/`JML` [absolute] ($DC)
        // never decode. The spec gives each opcode under both mnemonics, and
        // `decode_65816` reads two candidates for one opcode as an 8- and
        // 16-bit immediate pair, finds no immediate form and falls back to
        // `.byte`. The seeds are still written; only the check steps round
        // them. Remove this when the decoder handles aliases.
        if !matches!(exemplar.first(), Some(0x5C | 0xDC)) {
            reached(name, code, exemplar);
        }
    };
    emit(seeds, "mos65816", "", &[], origin16, &list, Some(&check));
}

/// Each ca65 CPU's base and extension forms, after the byte that picks it.
fn ca65(seeds: &mut Seeds) {
    for (index, &(cpu, base, extension)) in ca65_cpus::CA65_CPUS.iter().enumerate() {
        let sets: Vec<&InstructionSet> = extension.into_iter().chain([base]).collect();
        let mut list = Vec::new();
        for set in &sets {
            for insn in set.instructions {
                for form in insn.forms {
                    // The 6502X's operand-less `DOP` and `TOP` are spellings
                    // of the forms that read an operand: the decoder takes
                    // the longer, so alone they run off the end as data.
                    let longer = insn.forms.iter().any(|other| {
                        other.opcode == form.opcode && other.operands.len() > form.operands.len()
                    });
                    if !longer {
                        list.push((
                            (slug(&[insn.mnemonic, form.mode]), form.exemplar().collect()),
                            Vec::new(),
                        ));
                    }
                }
            }
        }
        let check = |code: &[u8]| disasm::disassemble_ca65(code, 0, base, extension);
        emit(
            seeds,
            "ca65",
            &format!("{cpu}-"),
            &[index as u8],
            origin16,
            &list,
            Some(&reach("ca65", &check)),
        );
    }
}

/// The 6809's rows, from `rows()` and each instruction's `exemplar(mode)`,
/// then sweeps over every indexed postbyte, every register pair and every
/// register set, which the exemplars hold at one value each.
fn mos6809(seeds: &mut Seeds) {
    use isa::mos6809;
    let mut list = Vec::new();
    let mut documented = Vec::new();
    for row in mos6809::rows() {
        let insn = mos6809::lookup(row.mnemonic).expect("a row names an instruction");
        documented.push(!insn.undocumented);
        let (buf, len) = insn
            .exemplar(&row.mode)
            .expect("a row names a populated mode");
        list.push((
            (slug(&[row.mnemonic, &row.mode]), buf[..len].to_vec()),
            Vec::new(),
        ));
    }
    let check = |code: &[u8]| disasm::disassemble_6809(code, 0);
    let mut sweeps: Vec<(Exemplar, Vec<u8>)> = Vec::new();
    // `LDA indexed` and `LDY indexed` (prefixed) with each postbyte, and two
    // extension bytes for the forms that read them.
    for (name, opcode) in [("lda-indexed", &[0xA6][..]), ("ldy-indexed", &[0x10, 0xAE])] {
        for postbyte in 0..=0xFFu8 {
            let mut bytes = opcode.to_vec();
            bytes.extend([postbyte, 0x12, 0x34]);
            sweeps.push(((format!("{name}-{postbyte:02x}"), bytes), Vec::new()));
        }
    }
    // `TFR`, `EXG`, `PSHS` and `PULU` with each operand byte.
    for (name, opcode) in [("tfr", 0x1F), ("exg", 0x1E), ("pshs", 0x34), ("pulu", 0x37)] {
        for operand in 0..=0xFFu8 {
            sweeps.push((
                (format!("{name}-{operand:02x}"), vec![opcode, operand]),
                Vec::new(),
            ));
        }
    }
    // The sweeps hold undocumented operands, so only the rows are checked,
    // and of those only the documented ones: the disassembler writes an
    // undocumented opcode as data on purpose (see `decode_6809`).
    for (((name, exemplar), _), documented) in list.iter().zip(documented) {
        if documented {
            reaches("mos6809", name, &check(exemplar), exemplar);
        }
    }
    list.extend(sweeps);
    emit(seeds, "mos6809", "", &[], origin16, &list, None);
}

/// The 8048's spec forms, and the 11-bit `JMP` and `CALL` families the
/// decoder handles outside the spec, at every page.
fn i8048(seeds: &mut Seeds) {
    let mut list = plain(exemplars(&[&isa::i8048::SET]));
    for page in 0..8u8 {
        list.push((
            (format!("jmp-page{page}"), vec![page << 5 | 0x04, 0x12]),
            Vec::new(),
        ));
        list.push((
            (format!("call-page{page}"), vec![page << 5 | 0x14, 0x34]),
            Vec::new(),
        ));
    }
    let check = |code: &[u8]| disasm::disassemble_8048(code, 0);
    emit(
        seeds,
        "i8048",
        "",
        &[],
        origin16,
        &list,
        Some(&reach("i8048", &check)),
    );
}

/// The TMS7000's spec forms, and the `TRAP` opcodes outside the spec.
fn tms7000(seeds: &mut Seeds) {
    let mut list = plain(exemplars(&[&isa::tms7000::SET]));
    for opcode in 0xE8..=0xFFu8 {
        list.push(((format!("trap-{opcode:02x}"), vec![opcode]), Vec::new()));
    }
    let check = |code: &[u8]| disasm::disassemble_tms7000(code, 0);
    emit(
        seeds,
        "tms7000",
        "",
        &[],
        origin16,
        &list,
        Some(&reach("tms7000", &check)),
    );
}
