//! Writes deterministic, synthetic seed inputs for the fuzz targets into
//! `fuzz/seeds/<target>/`. Every seed is built from the spec itself, never
//! copied from a real program: one seed per instruction form, holding that
//! form's exemplar, plus seeds that run many forms together, seeds cut short
//! inside an instruction, and sweeps over the operand fields a form's single
//! exemplar leaves at one value.
//!
//! Each seed starts with the control bytes its target reads (`check.rs`): an
//! origin selector, and for `ca65` a CPU selector before it. The origins
//! rotate through zero, the last two addresses before the wrap, and an
//! explicit one, so seeds start against the top of the address space too.
//!
//! Every single-form seed is checked against the disassembler: its first line
//! must be code, not a data directive, so a seed that stopped exercising its
//! form fails the run.

mod bytes;
mod words;

use std::fs;
use std::path::PathBuf;

/// Collects seeds for one target at a time and writes them out.
pub struct Seeds {
    root: PathBuf,
    pub total: usize,
    pub count: usize,
}

impl Seeds {
    /// Write `items` under `target`.
    pub fn target(&mut self, target: &str, items: &[(String, Vec<u8>)]) {
        let dir = self.root.join(target);
        fs::create_dir_all(&dir).expect("create seed dir");
        assert!(!items.is_empty(), "{target}: no seeds");
        for (name, bytes) in items {
            assert!(
                bytes.len() <= MAX_LEN,
                "{target}/{name}: {} bytes is over the fuzzer's -max_len",
                bytes.len()
            );
            let path = dir.join(name);
            assert!(!path.exists(), "{target}/{name}: two seeds share a name");
            fs::write(path, bytes).expect("write seed");
            self.total += bytes.len();
            self.count += 1;
        }
    }
}

/// The largest input the fuzzer makes (`-max_len` in `fuzz.yml`). A longer
/// seed would be cut short when it is read.
pub const MAX_LEN: usize = 65_536;

/// Origin selectors for a 16-bit target, rotated across its seeds: origin 0,
/// 0xFFFF, 0xFFFE, and an explicit 0x1234.
const ORIGINS16: [&[u8]; 4] = [&[0x00], &[0x01], &[0x02], &[0x80, 0x12, 0x34]];

/// Origin selectors for the 68000: 0, the top of the 24-bit bus, the top of
/// 32 bits, and an explicit 0x00012340.
const ORIGINS32: [&[u8]; 4] = [&[0x00], &[0x01], &[0x04], &[0x80, 0x00, 0x01, 0x23, 0x40]];

/// The `n`th 16-bit origin selector.
pub fn origin16(n: usize) -> &'static [u8] {
    ORIGINS16[n % ORIGINS16.len()]
}

/// The `n`th 68000 origin selector.
pub fn origin32(n: usize) -> &'static [u8] {
    ORIGINS32[n % ORIGINS32.len()]
}

/// A seed: control bytes, then code.
pub fn seed(name: String, control: &[u8], code: &[u8]) -> (String, Vec<u8>) {
    let mut bytes = control.to_vec();
    bytes.extend_from_slice(code);
    (name, bytes)
}

/// A file-name-safe form of a mnemonic and mode label.
pub fn slug(parts: &[&str]) -> String {
    let mut out = String::new();
    for part in parts {
        if !out.is_empty() {
            out.push('-');
        }
        for c in part.chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c.to_ascii_lowercase());
            } else if !out.ends_with('_') {
                out.push('_');
            }
        }
    }
    out
}

/// Whether a disassembled line is a data directive rather than code: every
/// disassembler's spelling for a byte or word it could not decode.
pub fn is_data(text: &str) -> bool {
    [
        "DEFB ", "!byte ", "dc.w ", "dc.b ", "fcb ", ".byte ", "db ", "byte ", "word ",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
}

/// One instruction a seed exemplifies: a name and its bytes.
pub type Exemplar = (String, Vec<u8>);

/// The seeds for one target: each exemplar alone after `lead` (bytes that set
/// the decoder's state first, such as the 65816's `REP`), the same cut one byte
/// short, and every exemplar run together at two origins, split to fit
/// [`MAX_LEN`]. `tag` prefixes every name, `control` is the target's bytes
/// before the origin selector, and `origin` picks the `n`th selector. `check`
/// is given each seed's name, code and exemplar, and panics if the seed does
/// not reach its form; it is `None` where an exemplar list holds sweeps that
/// are not all documented forms.
pub fn emit(
    seeds: &mut Seeds,
    target: &str,
    tag: &str,
    control: &[u8],
    origin: fn(usize) -> &'static [u8],
    list: &[(Exemplar, Vec<u8>)],
    check: Option<&dyn Fn(&str, &[u8], &[u8])>,
) {
    let mut items = Vec::new();
    let with = |origin: &[u8]| [control, origin].concat();
    for (n, ((name, exemplar), lead)) in list.iter().enumerate() {
        let code = [lead.as_slice(), exemplar].concat();
        let name = format!("{tag}{n:04}-{name}");
        if let Some(check) = check {
            check(&name, &code, exemplar);
        }
        items.push(seed(name.clone(), &with(origin(n)), &code));
        if code.len() > 1 {
            items.push(seed(
                format!("{name}-cut"),
                &with(origin(n + 1)),
                &code[..code.len() - 1],
            ));
        }
    }
    let all: Vec<u8> = list
        .iter()
        .flat_map(|((_, exemplar), lead)| lead.iter().chain(exemplar).copied())
        .collect();
    for (i, chunk) in all.chunks(MAX_LEN - 8).enumerate() {
        // At origin 0, then just below the top of the address space, so the
        // run wraps.
        items.push(seed(format!("{tag}all-{i}"), &with(origin(0)), chunk));
        items.push(seed(format!("{tag}all-{i}-wrap"), &with(origin(2)), chunk));
    }
    seeds.target(target, &items);
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../seeds");
    let _ = fs::remove_dir_all(&root);
    let mut seeds = Seeds {
        root,
        total: 0,
        count: 0,
    };
    bytes::all(&mut seeds);
    words::all(&mut seeds);
    println!("{} seeds, {} bytes", seeds.count, seeds.total);
}
