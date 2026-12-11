//! ca65's 6502-family CPUs that share `disassemble_ca65`: the name ca65
//! gives each, its base set and its extension, paired as the crate's own
//! tests and Lang198x's ca65 front end pair them. Shared by the `ca65`
//! target, whose first input byte picks one, and by `seedgen`.

use isa::InstructionSet;

/// One ca65 CPU: its `.setcpu` name, base set and extension.
pub type Ca65Cpu = (
    &'static str,
    &'static InstructionSet,
    Option<&'static InstructionSet>,
);

pub const CA65_CPUS: [Ca65Cpu; 10] = [
    (
        "6502x",
        &isa::mos6502::SET,
        Some(&isa::nmos6502_undocumented::SET),
    ),
    ("6502dtv", &isa::mos6502::SET, Some(&isa::c64dtv2::CA65_SET)),
    ("65sc02", &isa::mos6502::SET, Some(&isa::mos65c02::SET)),
    (
        "65c02",
        &isa::mos6502::SET,
        Some(&isa::mos65c02::ROCKWELL_SET),
    ),
    ("w65c02", &isa::mos6502::SET, Some(&isa::mos65c02::WDC_SET)),
    ("65ce02", &isa::mos6502::SET, Some(&isa::csg65ce02::SET)),
    (
        "4510",
        &isa::mos6502::SET,
        Some(&isa::csg65ce02::CSG4502_SET),
    ),
    ("45gs02", &isa::mos6502::SET, Some(&isa::mega45gs02::SET)),
    ("m740", &isa::mos6502::SET, Some(&isa::m740::SET)),
    ("sweet16", &isa::sweet16::SET, None),
];
