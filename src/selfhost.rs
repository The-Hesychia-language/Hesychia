//! Differential test of the compiler written in Hesychia (`selfhost/`): each stage it has must
//! give, for every `.hsy` file of the repository and a set of edge cases, what this compiler
//! gives. Both sides print their result in the same text format, compared line by line.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::driver::{self, Build, BuildOptions};
use crate::lexer::{self, FormatPart, Tok, Token};
use crate::platform::Platform;

mod load_dump;
mod parse_dump;
mod project_dump;
mod projects;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Builds the selfhost binary `bin` once for all the tests: one build at a time, so that no test
/// runs a binary another is writing.
fn build_selfhost(bin: &str) -> PathBuf {
    static BUILT: std::sync::Mutex<Vec<(String, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    let mut built = BUILT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, path)) = built.iter().find(|(name, _)| name == bin) {
        return path.clone();
    }
    let path = build(bin);
    built.push((bin.to_string(), path.clone()));
    path
}

/// Builds one binary of `selfhost/` and returns its path.
fn build(bin: &str) -> PathBuf {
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

/// Sources that reach the corners of the parser: every construct, and its errors.
const PARSER_EDGE_CASES: &[&str] = &[
    "",
    "import a.b as c\nfrom x.y import p, q as r\n",
    "from a import *\n",
    "manual fn f[T: A + B, U = i32](owned a: &mut T, b: (i32, f64) = (1, 2.5)) -> fn(i32,) -> u8 raises E | F:\n    pass\n",
    "manual fn f(a: i32, ...):\n    pass\n",
    "extern fn printf(fmt: ptr[u8], ...) -> i32\n@symbol(\"puts\")\nextern fn say(s: ptr[u8])\n",
    "extern fn bad(...)\n",
    "@symbol(1)\nextern fn f()\n",
    "@inline\ncomptime N: i32 = 1\n",
    "priv comptime if a:\n    extern fn f()\n",
    "comptime N: size = 4\ncomptime M = N * 2\ncomptime if target.os == \"linux\":\n    extern fn f() -> i32\nelif b:\n    extern fn g()\nelse:\n    extern fn h()\ncomptime assert(N > 1, \"small\")\ncomptime fn twice(n: i64) -> i64:\n    return n * 2\n",
    "const stdout: File = open(1)\n",
    "# A point.\n@derive(Equal, Show)\nmanual struct Point[T](Equal, Hash,):\n    # x doc\n    x: T = 1\n    priv y: T\n    @short(\"v\")\n    verbose: bool\n    priv method m(&self, a: i32) -> i32:\n        return a\n    method n(owned self):\n        pass\n    method o(&mut self, b: &str):\n        pass\n    method p():\n        pass\n",
    "managed struct S(T):\n    x: i32\n",
    "manual struct S:\n    @short(\"h\")\n    x: bool\n",
    "manual struct S:\n    @short(\"a\")\n    x: bool\n    @short(\"a\")\n    y: bool\n",
    "manual struct S:\n    @long(\"a\")\n    x: bool\n",
    "manual struct S:\n    @short(1)\n    x: bool\n",
    "manual struct S:\n    @short(\"a\")\n    method m(&self):\n        pass\n",
    "# Shapes.\nmanual enum Shape[T](Show):\n    # round\n    Circle(r: f64, c: T = 2)\n    Empty\n    method area(&self) -> f64:\n        return 0.0\nmanaged enum C:\n    Red\n",
    "managed enum E(Show):\n    A\n",
    "trait Shape:\n    method area(&self) -> f64\n    method describe(&self) -> str:\n        return \"x\"\n",
    "extend vector[T: Order]:\n    method first(&self) -> T:\n        return self[0]\n",
    "manual fn main():\n    mut x: i32 = 1 + 2 * 3 - -4 ** 2 // 5 % 6\n    x += 1\n    x <<= 2\n    x **= 2\n    const (a, _): (i32, i32) = pair()\n    b, _, c = t\n    _ = f()\n    _ = g()\n    y = a and not b or c is not None and d in e and f not in g\n    z = a | b ^ c & d << e >> f\n    w = &mut a.b[1].c(x, name=2)[1:][:2][:][3:4]\n    v = [x * 2 for x in xs if x > 0]\n    u = [a + b for a, b in pairs]\n    t = {\"a\": 1, \"b\": 2,}\n    s = {1, 2}\n    r = {}\n    p = (a, b)\n    o = d[a, b]\n    n = size_of[T]()\n    m = a[i]\n    l = csv.load[dict](f)\n    k = check f(x)\n    j = lambda [&a, &mut b](x: i32) -> i32: x + a\n    i = f\"{a} b {c:>8.2f} {{ {d:x<+010,.3%}\"\n    h = 'c'\n    g = True\n    e = None\n    d = self\n    c = -1.5e3\n    return\n",
    "manual fn f():\n    if a:\n        pass\n    elif b:\n        break\n    else:\n        continue\n    while x < 3: x += 1\n    for i in range(3):\n        pass\n    for k, v in d.items():\n        pass\n    parallel for x in xs:\n        pass\n    parallel = 1\n    select = 2\n    with m as n:\n        raise E(1)\n    manual fn inner[&a](b: i32):\n        return b\n",
    "manual fn f():\n    parallel for a, b in xs:\n        pass\n",
    "manual fn f():\n    match x:\n        case 1 | -2 | 3.5 | 'c' | True | False:\n            pass\n        case None:\n            pass\n        case _ if y > 1:\n            pass\n        case Shape.Circle(r, s,):\n            pass\n        case Shape.Empty:\n            pass\n        case name:\n            pass\n        case IoError as e:\n            pass\n        case a.b.C():\n            pass\n",
    "manual fn f():\n    match x:\n        case \"s\":\n            pass\n",
    "manual fn f():\n    match x:\n        case -True:\n            pass\n",
    "manual fn f():\n    try:\n        pass\n    except E as e:\n        pass\n    except E.V(a, b):\n        pass\n    except E.W:\n        pass\n    except e:\n        pass\n",
    "manual fn f():\n    try:\n        pass\n",
    "manual fn f():\n    select:\n        case m = rx.receive():\n            pass\n        case time.sleep(2):\n            pass\n        else:\n            pass\n",
    "manual fn f():\n    select:\n        else:\n            pass\n        case a():\n            pass\n",
    "manual fn f():\n    select:\n        case a.b = c():\n            pass\n",
    "manual fn f():\n    select:\n        pass\n",
    "manual fn f():\n    asm(in(\"eax\") x, out(\"edx\") y, inout(\"ecx\") z, clobber(\"ebx\")):\n        \"mov eax, 1\"\n        \"nop\"\n",
    "manual fn f():\n    asm(foo(\"eax\") x):\n        \"nop\"\n",
    "manual fn f():\n    asm(in(eax) x):\n        \"nop\"\n",
    "manual fn f():\n    asm():\n        nop\n",
    "manual fn f():\n    comptime N: i32 = 1\n    comptime if a:\n        pass\n    else:\n        pass\n    comptime for f in fields(T):\n        pass\n    comptime assert(a)\n",
    "manual fn f():\n    b = 1 < 2 < 3\n",
    "manual fn f():\n    q = (1,)\n",
    "manual fn f():\n    x = f(1,\n    y = 2\n",
    "manual fn f():\n    x = [1,\n        2\n",
    "manual fn f():\n    x = )\n",
    "manual fn f():\n    x = f\"{a b}\"\n",
    "manual fn f():\n    x = f\"{a:?}\"\n",
    "manual fn f():\n    x = f\"{a:99999}\"\n",
    "manual fn f():\n    x = f\"{a:.}\"\n",
    "manual fn f():\n    x = f\"{_}{_}\"\n",
    "manual fn f():\n    x = 340282366920938463463374607431768211455\n",
    "manual fn f(a: array[u8, 340282366920938463463374607431768211455]):\n    pass\n",
    "manual fn f():\n    lambda (x: i32, ...): x\n",
    "manual fn f():\n    x = lambda [a](y: i32): y\n",
    "manual fn f() -> i32: return 1\n",
    "manual x\n",
    "x = 1\n",
    "manual fn f():\n    x.\n",
    "manual fn f(a, b):\n    pass\n",
    "manual fn f():\n    case = 1\n",
    "manual fn f():\n    mut (a, b) = t\n",
];

/// Files of small programs for the loader, written together: each is also loaded as a main file.
const LOADER_FIXTURES: &[(&str, &str)] = &[
    (
        "app/main.hsy",
        "import lib.util\nimport io as stream\nfrom helpers import twice as double, half\nimport offsec.payload\n\nmanaged fn main():\n    pass\n\n@test\nmanaged fn checks():\n    pass\n",
    ),
    ("app/lib/util.hsy", "import helpers\nimport cycle_a\n\nmanual fn one() -> i32:\n    return 1\n"),
    (
        "app/helpers.hsy",
        "manual fn twice(x: i32) -> i32:\n    return x * 2\nmanual fn half(x: i32) -> i32:\n    return x // 2\n",
    ),
    ("app/cycle_a.hsy", "import cycle_b\nmanual struct A:\n    x: i32\n"),
    ("app/cycle_b.hsy", "import cycle_a\nmanual enum B:\n    One\n"),
    ("app/bad_test.hsy", "@test\nmanaged fn takes(x: i32):\n    pass\n"),
    ("app/bad_test_ret.hsy", "@test\nmanaged fn gives() -> i32:\n    return 1\n"),
    ("app/bad_test_two.hsy", "@test\n@inline\nmanaged fn twice():\n    pass\n"),
    ("app/missing.hsy", "import nothing.here\n"),
    ("app/missing_name.hsy", "from absent import x\n"),
    ("app/prelude.hsy", "import prelude\n"),
    ("app/io.hsy", "manual fn local() -> i32:\n    return 1\n"),
    ("app/conflict.hsy", "import io\n"),
    ("app/star.hsy", "from io import *\n"),
    ("app/lib/broken.hsy", "manual fn f(:\n"),
    ("app/uses_broken.hsy", "import lib.broken\n"),
    (
        "app/everything.hsy",
        "import io\nimport fs\nimport net\nimport http\nimport json\nimport csv\nimport args\nimport re\nimport elf\nimport offsec.quine\nimport offsec.tube\nimport offsec.rop\n",
    ),
    ("app/deep/inner.hsy", "import helpers\n"),
    ("app/uses_deep.hsy", "import deep.inner\n"),
    // `@derive`, and what it refuses.
    (
        "app/derived.hsy",
        "import shapes\n\n@derive(Equal, Order, Hash, Show)\nmanual struct Point:\n    x: i32\n    y: i32\n\n@derive(Show)\n@align(16)\nmanual struct Empty:\n    pass\n\n@derive(Equal, Order, Hash, Show)\nmanual enum Shape:\n    Dot\n    Circle(radius: f64)\n    Rect(w: f64, h: f64)\n\n@derive(Equal)\n@derive(Hash)\nmanual enum Flag:\n    On\n    Off\n",
    ),
    (
        "app/shapes.hsy",
        "@derive(Equal)\nmanual struct Size:\n    w: i32\n\nmanual struct Plain:\n    w: i32\n",
    ),
    ("app/derive_managed.hsy", "@derive(Equal)\nmanaged struct P:\n    x: i32\n"),
    ("app/derive_generic.hsy", "@derive(Show)\nmanual struct Box[T]:\n    x: T\n"),
    ("app/derive_twice.hsy", "@derive(Equal, Equal)\nmanual struct P:\n    x: i32\n"),
    ("app/derive_unknown.hsy", "@derive(Copy)\nmanual struct P:\n    x: i32\n"),
    ("app/derive_call.hsy", "@derive(Equal())\nmanual struct P:\n    x: i32\n"),
    ("app/derive_empty_enum.hsy", "@derive(Show)\nmanual enum Never:\n    pass\n"),
    ("app/derive_in_import.hsy", "import derive_unknown\n"),
    // Files read with `embed`: inside the folder, outside it, missing.
    (
        "app/embeds.hsy",
        "manual fn main():\n    const a: str = embed(\"data/a.txt\")\n    const b: vector[u8] = embed_bytes(\"./data/../data/b.bin\")\n    const c: str = embed(\"../outside.txt\")\n    const d: str = embed(\"missing.txt\")\n    const e: str = embed(\"data/a.txt\")\n    const f: str = embed(path)\n",
    ),
    ("app/data/a.txt", "some text\n"),
    ("app/data/b.bin", "\u{0}\u{1}\u{2}"),
    ("outside.txt", "not copied\n"),
];

/// Damaged copies of each corpus file, to reach the error paths with real code around them.
const MUTANTS: usize = 3;

/// Pieces that matter to the lexer, put in at random places.
const LEXER_PIECES: &[&str] =
    &["\"", "'", "{", "}", "\\", "\t", "\n", "#", "0", "x", ".", "_", "e", "é", " ", "(", ")", "f", "r"];

/// Pieces that matter to the parser: punctuation, keywords, and line breaks that change blocks.
const PARSER_PIECES: &[&str] = &[
    ":", ",", "=", "(", ")", "[", "]", "|", ".", "&", "\n", "\n    ", " if ", " case ", " as ", " in ",
    " not ", "-", "*", "@", " _ ", " mut ", " owned ",
];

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

/// The source with two characters taken out or two pieces put in.
fn mutate(source: &str, pieces: &[&str], rng: &mut Rng) -> String {
    let mut chars: Vec<char> = source.chars().collect();
    for _ in 0..2 {
        let at = rng.below(chars.len() + 1);
        if rng.below(2) == 0 && at < chars.len() {
            chars.remove(at);
        } else {
            let piece = pieces[rng.below(pieces.len())];
            chars.splice(at..at, piece.chars());
        }
    }
    chars.into_iter().collect()
}

#[test]
fn lexer_matches_rust() {
    differential("lex", &numbered(EDGE_CASES), LEXER_PIECES, |path| text_dump(path, rust_dump));
}

#[test]
fn parser_matches_rust() {
    differential("parse", &numbered(PARSER_EDGE_CASES), PARSER_PIECES, |path| {
        text_dump(path, rust_parse_dump)
    });
}

#[test]
fn loader_matches_rust() {
    let fixtures = LOADER_FIXTURES.iter().map(|(path, text)| (path.to_string(), *text)).collect::<Vec<_>>();
    differential("load", &fixtures, PARSER_PIECES, load_dump::dump);
}

/// Edge cases with no file name of their own: `edge0.hsy`, `edge1.hsy`...
fn numbered<'a>(sources: &[&'a str]) -> Vec<(String, &'a str)> {
    sources.iter().enumerate().map(|(i, source)| (format!("edge{i}.hsy"), *source)).collect()
}

/// What `rust` gives for the text of the file at `path`.
fn text_dump(path: &Path, rust: fn(&str) -> String) -> String {
    match fs::read_to_string(path) {
        Ok(source) => rust(&source),
        Err(_) => "error the file is not UTF-8 text\n".into(),
    }
}

/// Runs the selfhost binary `bin` and `rust` on the same files and compares what they print.
/// The edge cases are written to a scratch folder, each at its path: a file may import another.
fn differential(bin: &str, edge_cases: &[(String, &str)], pieces: &[&str], rust: fn(&Path) -> String) {
    let binary = build_selfhost(bin);
    let scratch = std::env::temp_dir().join(format!("hsy-selfhost-{bin}-{}", std::process::id()));
    fs::create_dir_all(&scratch).expect("scratch folder");
    let mut cases: Vec<(String, PathBuf)> = Vec::new();
    for (name, source) in edge_cases {
        let path = scratch.join(name);
        fs::create_dir_all(path.parent().expect("a folder")).expect("edge case folder");
        fs::write(&path, source).expect("edge case written");
        cases.push((format!("edge case {name}: {source:?}"), path));
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for path in corpus() {
        let name = path.strip_prefix(root()).unwrap_or(&path).display().to_string();
        if let Ok(source) = fs::read_to_string(&path) {
            for m in 0..MUTANTS {
                let mutant = scratch.join(format!("mutant{}-{m}.hsy", cases.len()));
                fs::write(&mutant, mutate(&source, pieces, &mut rng)).expect("mutant written");
                cases.push((format!("{name} (mutant {m})"), mutant));
            }
        }
        cases.push((name, path));
    }
    let mut failures = Vec::new();
    let mut compared = 0;
    for (name, path) in &cases {
        if fs::read_to_string(path).is_err() {
            continue;
        }
        compared += 1;
        let expected = rust(path);
        let output = Command::new(&binary).arg(path).output().expect("selfhost binary runs");
        let actual = normalize(&String::from_utf8_lossy(&output.stdout));
        if !output.status.success() {
            failures
                .push(format!("{name}: selfhost {bin} stopped\n{}", String::from_utf8_lossy(&output.stderr)));
        } else if let Some(diff) = first_difference(&expected, &actual) {
            failures.push(format!("{name}: {diff}"));
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    assert!(compared > edge_cases.len(), "the corpus is empty");
    assert!(
        failures.is_empty(),
        "{} of {compared} files differ for `{bin}`:\n\n{}",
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

/// The Hesychia compiler keeps a float as its written digits; the value is compared here, on
/// lines whose first word, after the indentation, is `float` (`float L:C text`, an expression),
/// or whose second is (`L:C float text`, a token).
fn normalize(dump: &str) -> String {
    let mut out = String::new();
    for line in dump.lines() {
        let indent = &line[..line.len() - line.trim_start().len()];
        let words: Vec<&str> = line.trim_start().splitn(3, ' ').collect();
        match words.as_slice() {
            ["float", at, text] if text.parse::<f64>().is_ok() => {
                out += &format!("{indent}float {at} {:?}", text.parse::<f64>().unwrap_or_default());
            }
            [at, "float", text] if text.parse::<f64>().is_ok() => {
                out += &format!("{indent}{at} float {:?}", text.parse::<f64>().unwrap_or_default());
            }
            _ => out += line,
        }
        out.push('\n');
    }
    out
}

/// The parser's result, in the format of `selfhost/src/parse.hsy`.
fn rust_parse_dump(source: &str) -> String {
    match lexer::lex(source, 0).and_then(crate::parser::parse) {
        Ok(file) => parse_dump::dump(&file),
        Err(diag) => error_lines(&diag),
    }
}

fn error_lines(diag: &crate::diag::Diagnostic) -> String {
    let mut out = format!("error {}:{} {}\n", diag.span.line, diag.span.col, diag.message);
    if let Some(hint) = &diag.hint {
        out += &format!("hint {hint}\n");
    }
    out
}

/// This lexer's result, in the format of `selfhost/src/lex.hsy`.
fn rust_dump(source: &str) -> String {
    match lexer::lex(source, 0) {
        Ok(tokens) => tokens.iter().map(token_lines).collect(),
        Err(diag) => error_lines(&diag),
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
pub(super) fn quoted(text: &str) -> String {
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

/// `selfhost/src/stdlib.hsy` embeds the standard modules `src/stdlib.rs` takes in: the same
/// names, in the same order, each from its file.
#[test]
fn selfhost_stdlib_is_the_same() {
    let text = fs::read_to_string(root().join("selfhost/src/stdlib.hsy")).expect("stdlib.hsy");
    let mut found = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.trim().strip_prefix("if name == \"").and_then(|l| l.strip_suffix("\":")) {
            found.push(name.to_string());
        }
        if let Some(path) =
            line.trim().strip_prefix("return embed(\"../../stdlib/").and_then(|l| l.strip_suffix(".hsy\")"))
        {
            let name = found.last().expect("a name before its file");
            assert_eq!(&path.replace('/', "."), name, "stdlib.hsy embeds another file for `{name}`");
        }
    }
    assert_eq!(
        found,
        crate::stdlib::names(),
        "selfhost/src/stdlib.hsy lists other modules than src/stdlib.rs"
    );
}
