#![no_main]

#[macro_use]
#[path = "../common.rs"]
mod common;
#[path = "../check.rs"]
mod check;

use libfuzzer_sys::fuzz_target;

#[path = "../ca65_cpus.rs"]
mod ca65_cpus;

// The ten 6502-family CPUs `disassemble_ca65` serves. The first byte picks
// one from `CA65_CPUS`; the origin and the code follow.
fuzz_target!(|data: &[u8]| {
    let Some((&pick, data)) = data.split_first() else {
        return;
    };
    let (cpu, base, extension) =
        ca65_cpus::CA65_CPUS[usize::from(pick) % ca65_cpus::CA65_CPUS.len()];
    let (origin, code) = check::origin16(data);
    check::byte_cpu(
        code,
        origin,
        |code, origin| isa198x_disasm::disassemble_ca65(code, origin, base, extension),
        |code, origin| isa198x_disasm::listing_ca65(code, origin, cpu, base, extension),
    );
});
