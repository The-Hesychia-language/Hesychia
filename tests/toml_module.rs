//! The standard module `toml` against the `toml` crate: both read the same texts, valid and
//! not, and give the same values, written one per line, or both refuse the text.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const HSY: &str = env!("CARGO_BIN_EXE_hsy");

/// Prints every value of a TOML file, one per line, by its path, keys in order; or `error`.
const READER: &str = r#"import toml
import os
import fs
from io import print

manual fn main():
    const words: vector[str] = os.args()
    try:
        const bytes: vector[u8] = check fs.read_bytes(&words[1])
        const text: Optional[str] = str.from_bytes(&bytes)
        if text is None:
            print("error")
            return
        const value: toml.Value = check toml.parse(&text)
        mut lines: vector[str] = []
        show(&mut lines, "", &value)
        for line in &lines:
            print(line)
    except toml.TomlError as e:
        print("error")
    except fs.IoError as e:
        print("error")

manual fn show(lines: &mut vector[str], path: &str, value: &toml.Value):
    match value:
        case toml.Value.Text(text):
            lines.push(f"{path} = text {text.quoted()}")
        case toml.Value.Int(number):
            lines.push(f"{path} = int {number}")
        case toml.Value.Float(number):
            if number != number:
                lines.push(f"{path} = float nan")
            else:
                lines.push(f"{path} = float {number}")
        case toml.Value.Bool(flag):
            lines.push(f"{path} = bool {flag}")
        case toml.Value.Date(text):
            lines.push(f"{path} = date {text}")
        case toml.Value.List(items):
            lines.push(f"{path} = list {len(items)}")
            for i in range(len(items)):
                const at: str = f"{path}[{i}]"
                show(lines, &at, &items[i])
        case toml.Value.Table(fields):
            if byte_len(path) > 0:
                lines.push(f"{path} = table {len(fields)}")
            mut keys: vector[str] = fields.keys()
            keys.sort()
            for key in &keys:
                const at: str = f"{path}.{key.quoted()}"
                show(lines, &at, &fields[key])
"#;

fn scratch() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("toml_module");
    fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn build_reader() -> PathBuf {
    let dir = scratch();
    let source = dir.join("reader.hsy");
    fs::write(&source, READER).expect("reader written");
    let binary = dir.join("reader");
    let output =
        Command::new(HSY).arg("build").arg(&source).arg("-o").arg(&binary).output().expect("hsy runs");
    assert!(
        output.status.success(),
        "the reader does not build:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    binary
}

/// What the `toml` crate gives, in the reader's format. The crate refuses a float too large
/// for 64 bits, `1e999`, but reads `-1e999` as `-inf`: `toml` refuses both, as the first.
fn expected(text: &str) -> String {
    let Ok(table) = text.parse::<toml::Table>() else { return "error\n".into() };
    if !text.contains("inf") && table.values().any(infinite) {
        return "error\n".into();
    }
    let mut lines = Vec::new();
    show_table(&mut lines, "", &table);
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn infinite(value: &toml::Value) -> bool {
    match value {
        toml::Value::Float(f) => f.is_infinite(),
        toml::Value::Array(items) => items.iter().any(infinite),
        toml::Value::Table(table) => table.values().any(infinite),
        _ => false,
    }
}

fn show_table(lines: &mut Vec<String>, path: &str, table: &toml::Table) {
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    for key in keys {
        show(lines, &format!("{path}.{}", quoted(key)), &table[key]);
    }
}

fn show(lines: &mut Vec<String>, path: &str, value: &toml::Value) {
    match value {
        toml::Value::String(text) => lines.push(format!("{path} = text {}", quoted(text))),
        toml::Value::Integer(n) => lines.push(format!("{path} = int {n}")),
        toml::Value::Float(f) if f.is_nan() => lines.push(format!("{path} = float nan")),
        toml::Value::Float(f) => lines.push(format!("{path} = float {f:?}")),
        toml::Value::Boolean(b) => lines.push(format!("{path} = bool {}", if *b { "True" } else { "False" })),
        toml::Value::Datetime(d) => lines.push(format!("{path} = date {d}")),
        toml::Value::Array(items) => {
            lines.push(format!("{path} = list {}", items.len()));
            for (i, item) in items.iter().enumerate() {
                show(lines, &format!("{path}[{i}]"), item);
            }
        }
        toml::Value::Table(table) => {
            lines.push(format!("{path} = table {}", table.len()));
            show_table(lines, path, table);
        }
    }
}

/// `str.quoted()` of the prelude.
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

/// The reader's floats as Rust writes them: Hesychia writes `1e+300` where Rust writes `1e300`.
fn normalize(output: &str) -> String {
    let mut out = String::new();
    for line in output.lines() {
        match line.split_once(" = float ") {
            Some((path, text)) if text != "nan" => match text.parse::<f64>() {
                Ok(f) => out += &format!("{path} = float {f:?}"),
                Err(_) => out += line,
            },
            _ => out += line,
        }
        out.push('\n');
    }
    out
}

const VALID: &[&str] = &[
    "",
    "# only a comment\n",
    "a = 1\nb = \"two\"\nc = 3.5\nd = true\ne = false\n",
    "bare_key = 1\nbare-key = 2\n1234 = 3\n\"quoted key\" = 4\n'literal key' = 5\n\"\" = 6\n",
    "a.b.c = 1\na.b.d = 2\na . e = 3\n\"x.y\".z = 4\n",
    "int1 = +99\nint2 = 42\nint3 = 0\nint4 = -17\nint5 = 1_000\nint6 = 5_349_221\nint7 = 1_2_3_4_5\n",
    "hex1 = 0xDEADBEEF\nhex2 = 0xdeadbeef\nhex3 = 0xdead_beef\noct1 = 0o01234567\noct2 = 0o755\nbin1 = 0b11010110\n",
    "max = 9223372036854775807\nmin = -9223372036854775808\n",
    "flt1 = +1.0\nflt2 = 3.1415\nflt3 = -0.01\nflt4 = 5e+22\nflt5 = 1e06\nflt6 = -2E-2\nflt7 = 6.626e-34\nflt8 = 224_617.445_991_228\n",
    "sf1 = inf\nsf2 = +inf\nsf3 = -inf\nsf4 = nan\nsf5 = +nan\nsf6 = -nan\nz = -0.0\nw = +0.0\n",
    "str = \"I'm a string. \\\"You can quote me\\\". Name\\tJos\\u00E9\\nLocation\\tSF.\"\n",
    "e = \"\\b\\t\\n\\f\\r\\\"\\\\ \\u0041 \\U0001F600\"\n",
    "str1 = \"\"\"\nRoses are red\nViolets are blue\"\"\"\n",
    "str2 = \"\"\"\nThe quick brown \\\n\n\n  fox jumps over \\\n    the lazy dog.\"\"\"\n",
    "str4 = \"\"\"Here are two quotation marks: \"\". Simple enough.\"\"\"\nstr5 = \"\"\"Here are three quotation marks: \"\"\\\".\"\"\"\nstr7 = \"\"\"\"This,\" she said, \"is just a pointless statement.\"\"\"\"\n",
    "winpath = 'C:\\Users\\nodejs\\templates'\nquoted = 'Tom \"Dubs\" Preston-Werner'\nregex = '<\\i\\c*\\s*>'\n",
    "regex2 = '''I [dw]on't need \\d{2} apples'''\nlines = '''\nThe first newline is\ntrimmed in raw strings.\n   All other whitespace\n   is preserved.\n'''\n",
    "quot15 = '''Here are fifteen quotation marks: \"\"\"\"\"\"\"\"\"\"\"\"\"\"\"'''\napos15 = \"Here are fifteen apostrophes: '''''''''''''''\"\nstr = ''''That,' she said, 'is still pointless.''''\n",
    "odt1 = 1979-05-27T07:32:00Z\nodt2 = 1979-05-27T00:32:00-07:00\nodt3 = 1979-05-27T00:32:00.999999-07:00\nodt4 = 1979-05-27 07:32:00Z\n",
    "ldt1 = 1979-05-27T07:32:00\nldt2 = 1979-05-27T00:32:00.999999\nld1 = 1979-05-27\nlt1 = 07:32:00\nlt2 = 00:32:00.999999\nlt3 = 00:32:00.500\nz = 1979-05-27t07:32:00z\n",
    "integers = [ 1, 2, 3 ]\ncolors = [ \"red\", \"yellow\", \"green\" ]\nnested_arrays_of_ints = [ [ 1, 2 ], [3, 4, 5] ]\nnested_mixed_array = [ [ 1, 2 ], [\"a\", \"b\", \"c\"] ]\nnumbers = [ 0.1, 0.2, 0.5, 1, 2, 5 ]\n",
    "integers2 = [\n  1, 2, 3\n]\nintegers3 = [\n  1,\n  2, # this is ok\n]\nempty = []\nempty2 = [ # c\n]\n",
    "contributors = [\n  \"Foo Bar <foo@example.com>\",\n  { name = \"Baz Qux\", email = \"bazqux@example.com\", url = \"https://example.com/bazqux\" }\n]\n",
    "[table-1]\nkey1 = \"some string\"\nkey2 = 123\n\n[table-2]\nkey1 = \"another string\"\nkey2 = 456\n",
    "[dog.\"tater.man\"]\ntype.name = \"pug\"\n",
    "[a.b.c]\n[ d.e.f ]\n[ g .  h  . i ]\n[ j . \"ʞ\" . 'l' ]\n",
    "[x.y.z.w]\n[x]\n",
    "[fruit]\napple.color = \"red\"\napple.taste.sweet = true\n[fruit.apple.texture]\nsmooth = true\n",
    "name = { first = \"Tom\", last = \"Preston-Werner\" }\npoint = { x = 1, y = 2 }\nanimal = { type.name = \"pug\" }\nempty = {}\n",
    "[[products]]\nname = \"Hammer\"\nsku = 738594937\n\n[[products]]  # empty table within the array\n\n[[products]]\nname = \"Nail\"\nsku = 284758393\ncolor = \"gray\"\n",
    "[[fruits]]\nname = \"apple\"\n\n[fruits.physical]\ncolor = \"red\"\nshape = \"round\"\n\n[[fruits.varieties]]\nname = \"red delicious\"\n\n[[fruits.varieties]]\nname = \"granny smith\"\n\n[[fruits]]\nname = \"banana\"\n\n[[fruits.varieties]]\nname = \"plantain\"\n",
    "points = [ { x = 1, y = 2, z = 3 },\n           { x = 7, y = 8, z = 9 },\n           { x = 2, y = 4, z = 8 } ]\n",
    "a = 1\r\nb = 2\r\n[t]\r\nc = '''x\r\ny'''\r\n",
    "[project]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmath = { path = \"../math\" }\ntext = { git = \"https://example.com/text.git\", tag = \"v1.0\" }\n\n[settings]\nlinks = [\"curl\"]\ntargets = [\"x86_64-linux-gnu\", \"x86_64-windows-gnu\"]\n\n[[bin]]\nname = \"Colleen\"\npath = \"Colleen.hsy\"\n\n[[bin]]\nname = \"Grace\"\npath = \"Grace.hsy\"\n",
    "k = \"value\"   # comment\n  indented = 1\n\t[\ttabbed ]\n\tx = 2\n",
    "unicode = \"日本語 ʎ ✓\"\n\"ünïcödé\" = 1\n",
    "a = 1 # c\n# c\n\n\nb = [1,2,] # c\n",
];

const INVALID: &[&str] = &[
    "a = \n",
    "= 1\n",
    "a = 1 b = 2\n",
    "a = 1\na = 2\n",
    "a = {x = 1}\na.y = 2\n",
    "[a]\n[a]\n",
    "a.b = 1\n[a]\n",
    "[a]\nb = 1\n[a.b]\n",
    "[fruit]\napple.color = \"red\"\n[fruit.apple]\n",
    "a = [1, 2]\n[[a]]\n",
    "[[a]]\n[a]\n",
    "[a]\n[[a]]\n",
    "a = 01\n",
    "a = 1__0\n",
    "a = _1\n",
    "a = 1_\n",
    "a = 0x\n",
    "a = +0x10\n",
    "a = 0xG\n",
    "a = 9223372036854775808\n",
    "a = 1.\n",
    "a = .5\n",
    "a = 1e\n",
    "a = 1.e5\n",
    "a = \"open\n",
    "a = \"a\\qb\"\n",
    "a = \"\\u12\"\n",
    "a = \"\\uD800\"\n",
    "a = 'open\n",
    "a = \"\"\"open\n",
    "a = tru\n",
    "a = TRUE\n",
    "a = [1, 2\n",
    "a = [1,,2]\n",
    "a = {x = 1,}\n",
    "a = {x = 1\n, y = 2}\n",
    "a = {x = 1, x = 2}\n",
    "[a\n",
    "[[a]\n",
    "[]\n",
    "a b = 1\n",
    "a. = 1\n",
    "a = 1979-13-27\n",
    "a = 1979-05-27T25:32:00\n",
    "a = 1979-05-27T07:32\n",
    "a = 07:32\n",
    "a = 1\r\n\rb = 2\n",
    "a = \"tab\tok but bell\u{7}\"\n",
    "# bell \u{7}\n",
    "a = 1 # c \u{7}\n",
    "\"a\nb\" = 1\n",
    "a = [{b = 1}]\n[a.c]\n",
    "a.b.c = 1\na.b = 2\n",
    "a = \"\"\"x\"\"\"\"\"\"\n",
];

/// xorshift64, as the other fuzzing tests have it.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

const PIECES: &[&str] =
    &["=", ".", "[", "]", "{", "}", ",", "\"", "'", "\n", "#", " ", "_", "0", "-", "+", "e", ":"];

fn mutate(text: &str, rng: &mut Rng) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..2 {
        let at = rng.below(chars.len() + 1);
        if rng.below(2) == 0 && at < chars.len() {
            chars.remove(at);
        } else {
            chars.splice(at..at, PIECES[rng.below(PIECES.len())].chars());
        }
    }
    chars.into_iter().collect()
}

#[test]
fn toml_matches_the_toml_crate() {
    let reader = build_reader();
    let dir = scratch();
    let mut texts: Vec<String> = VALID.iter().chain(INVALID).map(|t| t.to_string()).collect();
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for text in VALID {
        for _ in 0..20 {
            texts.push(mutate(text, &mut rng));
        }
    }
    let mut failures = Vec::new();
    for (i, text) in texts.iter().enumerate() {
        let path = dir.join(format!("case{i}.toml"));
        fs::write(&path, text).expect("case written");
        let output = Command::new(&reader).arg(&path).output().expect("the reader runs");
        let actual = normalize(&String::from_utf8_lossy(&output.stdout));
        let want = expected(text);
        if !output.status.success() {
            failures
                .push(format!("{text:?}: the reader stopped\n{}", String::from_utf8_lossy(&output.stderr)));
        } else if actual != want {
            failures.push(format!("{text:?}\n--- toml crate\n{want}--- hesychia\n{actual}"));
        }
    }
    for (i, text) in VALID.iter().enumerate() {
        assert_ne!(expected(text), "error\n", "valid sample {i} is refused by the toml crate: {text:?}");
    }
    for (i, text) in INVALID.iter().enumerate() {
        assert_eq!(expected(text), "error\n", "invalid sample {i} is read by the toml crate: {text:?}");
    }
    assert!(
        failures.is_empty(),
        "{} of {} texts differ:\n\n{}",
        failures.len(),
        texts.len(),
        failures.join("\n\n")
    );
}
