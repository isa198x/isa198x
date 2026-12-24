# Where this code comes from

We checked `isa198x` and `isa198x-disasm` on 24 December 2026, before moving
them from GPL-2.0-or-later to MIT OR Apache-2.0.

**What we read:** all of the source and tests. We also compared the 6502-family
tables with the source of ACME, a GPL assembler that some comments name. The
table of 65CE02 additions listed its entries in ACME's order, so it has been
replaced, by a writer who worked only from Commodore's specification of the
4510. We found nothing else taken from a copyleft program.

**How we compared them:** the old and new 65CE02 tables have the same mnemonics,
addressing modes, opcodes and operands. The new one also has the specification's
cycle counts and flags, where the old one had placeholders.

**Where its facts come from:** the manufacturers' manuals listed in
`crates/isa/src/provenance.rs`. A few choices of mnemonic follow ACME, cc65 or
lwasm, so that source written for those assemblers still builds, and three 6809
opcodes were learnt by running lwasm. Those are facts, not code.

**Other people's work included:** test tables from MAME and Musashi, under their
own permissive licences.

That is a reader's judgement, not proof that the code is original, and we don't
claim a clean room: the code was written with the help of language models, which
may have seen other people's programs. Facts about hardware aren't code.

Versions published before the change keep the licence they came with.
