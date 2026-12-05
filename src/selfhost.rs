//! Differential test of the compiler written in Hesychia (`selfhost/`): each stage it has must
//! give, for every `.hsy` file of the repository and a set of edge cases, what this compiler
//! gives. Both sides print their result in the same text format, compared line by line.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::driver::{self, Build, BuildOptions};
use crate::lexer::{self, FormatPart, Tok, Token};
use crate::platform::Platform;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Builds one binary of `selfhost/` and returns its path.
fn build_selfhost(bin: &str) -> PathBuf {
    let mut input = driver::Input::project(&root().join("selfhost")).expect("selfhost/hesychia.toml");
    let chosen = input.binaries(Some(bin)).expect("selfhost binary").remove(0);
    input.select(chosen);
    let options = BuildOptions {
        release: false,
        output: None,
        emit_c: false,
        warn_copies: false,
        test: None,
        quiet: true,
    };
    let platform = Platform::host();
    driver::build(&input, &options, &Build { platform: &platform, only: true })
        .unwrap_or_else(|e| panic!("selfhost `{bin}` does not build:\n{e}"))
}

/// Every `.hsy` file of the repository that is UTF-8 text, in a stable order.
fn corpus() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in ["tests", "stdlib", "examples", "selfhost/src"] {
        collect(&root().join(dir), &mut files);
    }
    files.sort();
    files
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "hsy") {
            out.push(path);
        }
    }
}

/// Sources that reach the corners of the lexer, errors included, which the corpus may miss.
const EDGE_CASES: &[&str] = &[
    "",
    "x",
    "if x:\n    y\nz\n",
    "if a:\n    b\nif c:\n\td\n",
    "if a:\n    b\n  c\n",
    "f(a,\n  b)\n",
    "0xFF 1_000 2.5e3 1e-9 7E+2 0b101 0o17 1.x\n",
    "0x 0b2\n",
    "1e\n",
    "12ab\n",
    "340282366920938463463374607431768211455\n",
    "340282366920938463463374607431768211456\n",
    "0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF\n",
    "\"a\\n\\t\\r\\0\\\\\\\"\\'\\x41\\u{1F600}\\u{1_F6_00}\"\n",
    "\"\\q\"\n",
    "\"\\x4\"\n",
    "\"\\u{D800}\"\n",
    "\"\\u{}\"\n",
    "\"\\u41\"\n",
    "\"open\n",
    "r\"\\d+\\\"x\"\n",
    "r\"tail\\\n",
    "b\"x\"\n",
    "'a' '\\n' '\\u{e9}' 'é'\n",
    "''\n",
    "'ab'\n",
    "f\"{a} and {b:>4} {{x}} {f(\"}\")} {d[0]:.2f}\"\n",
    "f\"{a)}\"\n",
    "f\"}\"\n",
    "f\"{open\n",
    "f\"{x:spec\n",
    "x = 1 # trailing\n# alone\n\n# doc one\n#   doc two  \n## three\ny = 2\n",
    "a //= b **= c <<= d >>= e ... f -> g != h\n",
    "a $ b\n",
    "héllo\n",
    "x² = 1\n",
    "café = 1\n",
    "\tif a:\n\t\tb\n",
    "a\r\nb\r\n",
    "(\n  # inside\n)\n",
];

/// Damaged copies of each corpus file, to reach the error paths with real code around them.
const MUTANTS: usize = 3;

/// Characters that matter to the lexer, put in at random places.
const PIECES: &[char] =
    &['"', '\'', '{', '}', '\\', '\t', '\n', '#', '0', 'x', '.', '_', 'e', 'é', ' ', '(', ')', 'f', 'r'];

/// xorshift64: the same seed gives the same mutants, so a failure can be replayed.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// The source with two characters taken out or put in.
fn mutate(source: &str, rng: &mut Rng) -> String {
    let mut chars: Vec<char> = source.chars().collect();
    for _ in 0..2 {
        let at = rng.below(chars.len() + 1);
        if rng.below(2) == 0 && at < chars.len() {
            chars.remove(at);
        } else {
            chars.insert(at, PIECES[rng.below(PIECES.len())]);
        }
    }
    chars.into_iter().collect()
}

#[test]
fn lexer_matches_rust() {
    let binary = build_selfhost("lex");
    let scratch = std::env::temp_dir().join(format!("hsy-selfhost-{}", std::process::id()));
    fs::create_dir_all(&scratch).expect("scratch folder");
    let mut cases: Vec<(String, PathBuf)> = Vec::new();
    for (i, source) in EDGE_CASES.iter().enumerate() {
        let path = scratch.join(format!("edge{i}.hsy"));
        fs::write(&path, source).expect("edge case written");
        cases.push((format!("edge case {i}: {source:?}"), path));
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for path in corpus() {
        let name = path.strip_prefix(root()).unwrap_or(&path).display().to_string();
        if let Ok(source) = fs::read_to_string(&path) {
            for m in 0..MUTANTS {
                let mutant = scratch.join(format!("mutant{}-{m}.hsy", cases.len()));
                fs::write(&mutant, mutate(&source, &mut rng)).expect("mutant written");
                cases.push((format!("{name} (mutant {m})"), mutant));
            }
        }
        cases.push((name, path));
    }
    let mut failures = Vec::new();
    let mut compared = 0;
    for (name, path) in &cases {
        let Ok(source) = fs::read_to_string(path) else { continue };
        compared += 1;
        let expected = rust_dump(&source);
        let output = Command::new(&binary).arg(path).output().expect("selfhost lex runs");
        let actual = normalize(&String::from_utf8_lossy(&output.stdout));
        if !output.status.success() {
            failures
                .push(format!("{name}: selfhost lex stopped\n{}", String::from_utf8_lossy(&output.stderr)));
        } else if let Some(diff) = first_difference(&expected, &actual) {
            failures.push(format!("{name}: {diff}"));
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    assert!(compared > EDGE_CASES.len(), "the corpus is empty");
    assert!(
        failures.is_empty(),
        "{} of {compared} files lex differently:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

fn first_difference(expected: &str, actual: &str) -> Option<String> {
    let (want, got): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    for i in 0..want.len().max(got.len()) {
        let (w, g) = (want.get(i).copied(), got.get(i).copied());
        if w != g {
            return Some(format!(
                "line {}\n  rust:     {}\n  selfhost: {}",
                i + 1,
                w.unwrap_or("<end>"),
                g.unwrap_or("<end>")
            ));
        }
    }
    None
}

/// The Hesychia lexer keeps a float as its written digits; the value is compared here.
fn normalize(dump: &str) -> String {
    let mut out = String::new();
    for line in dump.lines() {
        match line.split_once(" float ") {
            Some((at, text)) if !line.starts_with(' ') => match text.parse::<f64>() {
                Ok(value) => out += &format!("{at} float {value:?}"),
                Err(_) => out += line,
            },
            _ => out += line,
        }
        out.push('\n');
    }
    out
}

/// This lexer's result, in the format of `selfhost/src/lex.hsy`.
fn rust_dump(source: &str) -> String {
    match lexer::lex(source, 0) {
        Ok(tokens) => tokens.iter().map(token_lines).collect(),
        Err(diag) => {
            let mut out = format!("error {}:{} {}\n", diag.span.line, diag.span.col, diag.message);
            if let Some(hint) = &diag.hint {
                out += &format!("hint {hint}\n");
            }
            out
        }
    }
}

fn token_lines(token: &Token) -> String {
    let mut out = format!("{}:{} {}\n", token.span.line, token.span.col, kind(&token.tok));
    if let Tok::Format(parts) = &token.tok {
        for part in parts {
            out += &match part {
                FormatPart::Text(text) => format!("  text {}\n", quoted(text)),
                FormatPart::Expr(source, at, spec) => {
                    let spec = spec.as_ref().map(|s| format!(" spec {}", quoted(s))).unwrap_or_default();
                    format!("  expr {}:{} {}{spec}\n", at.line, at.col, quoted(source))
                }
            };
        }
    }
    if let Some(doc) = &token.doc {
        out += &format!("  doc {}\n", quoted(doc));
    }
    out
}

fn kind(tok: &Tok) -> String {
    match tok {
        Tok::Ident(name) => format!("ident {name}"),
        Tok::Int(value) => format!("int {value}"),
        Tok::Float(value) => format!("float {value:?}"),
        Tok::Str(text) => format!("str {}", quoted(text)),
        Tok::Char(c) => format!("char {}", *c as u32),
        Tok::Format(_) => "format".into(),
        Tok::Kw(kw) => format!("kw {}", kw.text()),
        Tok::Sym(sym) => format!("sym {}", sym.text()),
        Tok::Newline => "newline".into(),
        Tok::Indent => "indent".into(),
        Tok::Dedent => "dedent".into(),
        Tok::Eof => "eof".into(),
    }
}

/// `str.quoted()` of the prelude: `\` and `"` escaped, line breaks, tabs and NUL by their
/// letter, other control bytes as `\x..`, the rest kept.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            '\r' => out += "\\r",
            '\0' => out += "\\0",
            c if (c as u32) < 32 || c as u32 == 127 => out += &format!("\\x{:02x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
