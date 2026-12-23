//! Hostile input: every reader of a file or a download must answer with an error, never panic,
//! overflow its stack or hang. `ISLET_FUZZ=N` sets the number of mutations of each seed.

use crate::{lock, manifest, registry, sign, tlog, yaml};

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

const PIECES: &[&str] = &[
    "\n",
    "  ",
    "- ",
    ": ",
    ":",
    "\"",
    "'",
    "#",
    "{}",
    "[]",
    "[",
    "\\",
    "\\u",
    "\\x",
    "@",
    "/",
    "..",
    "-1",
    "0",
    "18446744073709551616",
    "é",
    "€",
    "\u{feff}",
    "\t",
    "\r",
    "\0",
    "key:",
    "format: 1",
    "true",
    "v2",
    "path",
    "version",
    " ",
    "=",
    "+",
    "ed25519:",
];

fn mutate(r: &mut Rng, seed: &[u8]) -> Vec<u8> {
    let mut b = seed.to_vec();
    for _ in 0..1 + r.below(8) {
        let at = r.below(b.len() + 1);
        let end = (at + 1 + r.below(40)).min(b.len());
        match r.below(5) {
            0 => {
                b.drain(at.min(end)..end);
            }
            1 => {
                let piece = PIECES[r.below(PIECES.len())].bytes();
                b.splice(at..at, piece);
            }
            2 => {
                let copy = b[at.min(end)..end].to_vec();
                let to = r.below(b.len() + 1);
                b.splice(to..to, copy);
            }
            3 if at < b.len() => b[at] = r.below(256) as u8,
            _ => b.truncate(at),
        }
    }
    b
}

fn read_all(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let _ = yaml::parse(&text);
    let _ = manifest::parse_manifest("f", &text);
    let _ = manifest::parse_monorepo("f", &text);
    let _ = lock::parse_lock("f", &text);
    let _ = sign::Sig::parse("f", &text);
    let _ = sign::Rotation::parse("f", &text);
    let _ = tlog::SignedHead::parse("f", &text);
    let _ = registry::Trust::parse("f", &text);
    let _ = tlog::Entry::parse(bytes);
    let _ = tlog::parse_tile(bytes, bytes.len() as u64 / 32);
    let _ = tlog::parse_tile(bytes, u64::MAX);
}

#[test]
fn mutated_files_are_errors_not_crashes() {
    let rounds: u64 = std::env::var("ISLET_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let hex = "a".repeat(64);
    let signature = "b".repeat(128);
    let seeds = [
        include_str!("../examples/islet.yaml").to_string(),
        include_str!("../examples/monorepo.yaml").to_string(),
        include_str!("../examples/islet.lock").to_string(),
        format!("format: 1\nlog_key: \"ed25519:{hex}\"\nwitnesses:\n  - \"ed25519:{hex}\"\n"),
        format!("format: 1\norigin: a.test\nsize: 3\nroot: \"{hex}\"\ntime: 9\nsig: \"{signature}\"\n"),
        format!("format: 1\nsigner: \"ed25519:{hex}\"\npackage: json\nversion: \"1.0.0\"\ntree: \"{hex}\"\nsig: \"{signature}\"\n"),
    ];
    let mut r = Rng(0x2545_F491_4F6C_DD1D);
    for seed in &seeds {
        for _ in 0..rounds {
            let bytes = mutate(&mut r, seed.as_bytes());
            let ran = std::panic::catch_unwind(|| read_all(&bytes));
            assert!(ran.is_ok(), "{:?}", String::from_utf8_lossy(&bytes));
        }
    }
}

#[test]
fn very_deep_nesting_is_an_error() {
    let mut src = String::new();
    for depth in 0..20_000 {
        src.push_str(&" ".repeat(depth));
        src.push_str("a:\n");
    }
    assert!(yaml::parse(&src).is_err());
}
