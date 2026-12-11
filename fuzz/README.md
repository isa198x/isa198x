# Fuzzing

The disassemblers in `isa198x-disasm`, and the `isa198x` lookups that take an opcode word or operand byte, run under [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), looking for panics, hangs and runaway allocation on hostile input. A disassembler reads whatever bytes it is given: Emu198x's debugger points it at live memory, and a flat binary may hold data, junk or a truncated instruction. A crash is a bug in the decoder: it should render the bytes as data instead. The family-wide rule is the 198x family's decision *Fuzz every reader of untrusted input* (private).

There is one target per CPU family, so a coverage report reads per decoder. Each formats every result with `{:?}` (neither crate implements `Display` on what a decoder returns), so a panic in a `Debug` impl counts too, and each checks the invariants the documentation states. `check.rs` holds the input layout and those checks.

| Target | What it reads |
|---|---|
| `z80` | `disassemble_z80` and `listing_z80`, with and without the Z80N opcodes. |
| `mos6502` | `disassemble_6502`, `listing_6502`, and `decode_one_6502` over a memory-read closure. |
| `mos65816` | `disassemble_65816` and `listing_65816`, including the width directives `REP` and `SEP` emit. |
| `huc6280` | `disassemble_huc6280` and `listing_huc6280`. |
| `ca65` | `disassemble_ca65` and `listing_ca65` for the ten CPUs in `ca65_cpus.rs`. The first byte picks one. |
| `m68k` | `disassemble_68000` and `listing_68000` at a 32-bit origin; `m68k_timing` and `m68k_status` at every line start; `isa198x`'s `condition_reads` and `immediate_effects`. |
| `mos6809` | `disassemble_6809`, `listing_6809` and `decode_one_6809`; then the `mos6809::timing` methods, `indexed_cost` and the register-name lookups, each on an instruction and an operand byte from the input. |
| `sm83`, `i8080`, `m6800`, `cdp1802`, `i8048`, `scmp`, `f8`, `s2650`, `tms7000` | That CPU's `disassemble_*` and `listing_*`. |
| `pdp11` | `disassemble_pdp11`, `listing_pdp11`, and `pdp11::decode` on every word. |
| `tms9900` | `disassemble_tms9900`, `listing_tms9900`, and on every word `tms9900::decode`, `timing`, `access_split`, `shift_cost_from_r0` and `status_effects`. |
| `cp1610` | `disassemble_cp1610`, `listing_cp1610`, and on every word `cp1610::decode`, `status_effects` and `timing` with and without `SDBD`. |
| `z8000` | `disassemble_z8000`/`z8001` and their listings; `z8000_cycles` at every line start in both models; `z8000::status`; and every `z8000::*_decode` lookup, fed the fields of each word. |

An input is a control byte, sometimes an explicit origin, then the code. A control byte below `0x80` picks an origin from a table that includes the last few addresses before `0xFFFF` (for the 68000, the tops of its 24- and 32-bit address spaces), so half of all inputs wrap. Any other control byte reads the origin, big-endian, from the bytes after it. `ca65` has one more byte in front, which picks the CPU.

The checks, each from the crate's documentation:

- The lines tile the input: each line's bytes are the next slice of it, and its address is the origin plus its offset, wrapped (the CP1610 is word-addressed, so one address per two bytes). Only the 65816's width directives carry no bytes.
- A listing holds the lines' texts in order, one per line.
- `decode_one_6502` and `decode_one_6809` return the same text and length as the slice path at every line start with a whole instruction's bytes behind it.
- `m68k_timing`, `m68k_status` and `z8000_cycles` return `None` for a word the decoder leaves as data.
- Timing bounds are ordered, and every status result's output masks are disjoint.

A `Finding:` comment in a target or in `seedgen` marks input that the code gets wrong in a way that would stop the run from getting further. The code steps round that input so the run can go on. Remove the guard when the decoder is fixed: a `Finding (#N):` guard must be removed in the PR that fixes issue #N.

## Running a target

Use the pinned stable toolchain with no sanitizer. The crates forbid `unsafe`, so a sanitizer would add nothing.

```sh
cargo install cargo-fuzz
(cd fuzz && cargo run --locked -p isa198x-seedgen)   # writes fuzz/seeds/
cargo fuzz run --sanitizer none z80 fuzz/corpus/z80 fuzz/seeds/z80 -- -max_len=16384
```

`-max_len=16384` keeps the slowest target, the Z80, well inside the 10-second hang limit. Inputs need not fill an address space to wrap: the origin byte picks addresses near the top.

## Inputs

- `seeds/<target>/` is generated, not committed: `seedgen` builds every seed from the spec itself. Each instruction form gets one seed holding its exemplar (`Form::exemplar`, `mos6809::Insn::exemplar`, `m68k::exemplars`, and the word CPUs' and Z8000 families' `exemplar` methods), the same seed cut one byte short, and the forms all run together. Sweeps cover the fields a single exemplar holds at one value: every 6809 indexed postbyte and register mask, every PDP-11 and TMS9900 addressing mode, the CP1610's whole decle space, and every Z8000 first word. `seedgen` checks that each form's seed disassembles as code, not data. The seeds come to about 1.7 MB in about 18,200 files, which is why CI generates them on each run.
- `regressions/<target>/` holds minimised inputs that once crashed. Add the input with the fix, so CI replays it on every pull request.

Never use real ROMs or game code as seeds or regressions: they are usually copyrighted.

## CI

`.github/workflows/fuzz.yml` calls the family's shared `rust-fuzz.yml`. On a pull request it builds every target and replays the seeds and regressions once. A daily run fuzzes each target for a minute and opens an issue if anything crashes.

`fuzz/` is its own workspace with its own lockfile, which pins `isa198x` and `isa198x-disasm` by version. The release PR runs `cargo update` on both in that lockfile, so the seed generator's `--locked` run still resolves.

To see what a target reaches, `cargo fuzz coverage --sanitizer none <target> <corpus dirs>` writes coverage data that `llvm-cov` from the `llvm-tools-preview` component can report on.
