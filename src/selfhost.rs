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
    // The compiler recurses deeply on large files: a test thread's stack is too small for it.
    let name = bin.to_string();
    let path = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || build(&name))
        .expect("build thread")
        .join()
        .unwrap_or_else(|_| panic!("selfhost `{bin}` does not build"));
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

/// Programs for the resolver's first phases: `comptime` items, names and imports.
const NAMES_FIXTURES: &[(&str, &str)] = &[
    (
        "names/values.hsy",
        "from io import print\nimport names_lib\nfrom names_lib import Shade, open_one as opened\n\nmanual struct Pair:\n    a: i32\n    b: u64\n\n@packed\nmanual struct Packed:\n    a: u8\n    b: u32\n\n@align(32)\nmanual struct Wide:\n    a: u8\n\nmanual enum Mode:\n    Slow\n    Fast\n\nmanual enum Shape:\n    Dot\n    Circle(radius: f64)\n    Rect(w: f32, h: f32)\n\nmanual struct Box[T]:\n    item: T\n\nmanual enum Either[A, B]:\n    Left(a: A)\n    Right(b: B)\n\ntrait Named:\n    method name(&self) -> str\n\ncomptime A: i64 = 2 ** 10 + (7 // 2) - (-7 % 3) * 3\ncomptime B: i64 = (1 << 40) >> 3 | 5 & 12 ^ 3\ncomptime F: f64 = 1.5 * 2.0 - 0.25 / 4.0 + 2.0 ** 0.5\ncomptime G: f32 = 3\ncomptime OK: bool = A > 1000 and not (B == 0) or False\ncomptime C: char = 'x'\ncomptime NAME: str = \"hesy\" + \"chia\"\ncomptime SIZE: size = size_of[Mode]() + size_of[Optional[ptr[Pair]]]() + align_of[array[u16, 3]]() + size_of[(u8, u64)]() + size_of[Optional[i32]]() + size_of[Optional[ptr[u8]]]() + size_of[SIMD[f32, 4]]()\ncomptime MODE: Mode = Mode.Fast\ncomptime SAME: bool = Mode.Fast == MODE and Mode.Slow != MODE\ncomptime ORDERED: bool = 'a' < 'b' and \"abc\" < \"abd\" and \"b\" >= \"a\"\ncomptime TYPES: bool = vector[i32] == vector[i32] and vector[i32] != vector[u8] and vector[i32] == vector\ncomptime TABLE: array[i32, 3] = [1, A, 3]\ncomptime NESTED: array[array[i32, 2], 2] = [[1, 2], [3, 4]]\ncomptime OS: bool = target.os == \"linux\" or target.os != \"linux\"\ncomptime BITS: i64 = target.pointer_bits\ncomptime DEBUG: bool = target.debug\ncomptime ENDIAN: str = target.endian\n\ncomptime if target.os == \"windows\":\n    manual fn native() -> i32:\n        return 1\nelif target.os == \"macos\":\n    manual fn native() -> i32:\n        return 2\nelse:\n    manual fn native() -> i32:\n        return 3\n    comptime if DEBUG:\n        manual fn debug_only() -> i32:\n            return 4\n\ncomptime assert(SIZE > 0, \"the sizes add up\")\ncomptime assert(A == 1024 + 3 + 3)\n\ncomptime fn fact(n: i64) -> i64:\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\n\ncomptime fn fib(n: i64) -> i64:\n    mut a: i64 = 0\n    mut b: i64 = 1\n    for i in range(n):\n        const next: i64 = a + b\n        a = b\n        b = next\n    return a\n\ncomptime fn steps(n: i64) -> i64:\n    mut total: i64 = 0\n    mut i: i64 = 10\n    while True:\n        i -= 1\n        if i % 2 == 0:\n            continue\n        if i < 0:\n            break\n        total += i\n    for j in range(10, 0, -3):\n        total = total * 2 + j\n        if j == 4:\n            break\n    return total + n\n\ncomptime fn kind(t: type) -> &str:\n    if is_int(t):\n        return \"int\"\n    elif is_float(t):\n        return \"float\"\n    elif is_struct(t) or is_enum(t):\n        return \"user\"\n    elif is_optional(t):\n        return \"optional\"\n    return \"other\"\n\ncomptime fn holder(t: type) -> type:\n    return item(t)\n\ncomptime FACT: i64 = fact(10)\ncomptime FIB: i64 = fib(50)\ncomptime STEPS: i64 = steps(1)\ncomptime KIND: str = kind(i32) + kind(f64) + kind(Pair) + kind(Mode) + kind(Optional[u8]) + kind(str)\ncomptime HELD: bool = holder(vector[u16]) == u16 and holder(array[u8, 3]) == u8\n\nmanaged fn main():\n    print(f\"{A}\")\n",
    ),
    (
        "names/names_lib.hsy",
        "comptime LIMIT: i32 = 10\npriv comptime SECRET: i32 = 3\n\nmanual enum Shade:\n    Light\n    Dark\n\nmanual fn open_one() -> i32:\n    return LIMIT\n\npriv manual fn hidden() -> i32:\n    return SECRET\n",
    ),
    ("names/private_import.hsy", "from names_lib import hidden\n"),
    ("names/missing_import.hsy", "from names_lib import nothing\n"),
    ("names/twice_import.hsy", "from names_lib import open_one\nfrom names_lib import open_one\n"),
    ("names/clash_import.hsy", "import names_lib\nmanual fn names_lib() -> i32:\n    return 1\n"),
    (
        "names/alias_import.hsy",
        "import names_lib as lib\nfrom names_lib import open_one as one, Shade\ncomptime L: i32 = 1\n",
    ),
    ("names/twice.hsy", "manual fn f() -> i32:\n    return 1\nmanual fn f() -> i32:\n    return 2\n"),
    (
        "names/method_twice.hsy",
        "manual struct P:\n    x: i32\n\n    method a(&self) -> i32:\n        return 1\n\n    method a(&self) -> i32:\n        return 2\n",
    ),
    (
        "names/enum_method_twice.hsy",
        "manual enum E:\n    A\n\n    method a(&self) -> i32:\n        return 1\n\n    method a(&self) -> i32:\n        return 2\n",
    ),
    ("names/global.hsy", "const X: i32 = 1\n"),
    ("names/extend.hsy", "extend str:\n    method twice(&self) -> str:\n        return self\n"),
    ("names/managed_generic_fn.hsy", "managed fn f[T](x: T):\n    pass\n"),
    ("names/managed_generic_struct.hsy", "managed struct B[T]:\n    x: T\n"),
    (
        "names/managed_generic_method.hsy",
        "managed struct B:\n    x: i32\n\n    method m[T](self, y: T):\n        pass\n",
    ),
    ("names/managed_generic_enum.hsy", "managed enum E[T]:\n    A(x: T)\n"),
    ("names/managed_layout.hsy", "@packed\nmanaged struct P:\n    x: i32\n"),
    ("names/align_bad.hsy", "@align(12)\nmanual struct P:\n    x: i32\n"),
    ("names/align_text.hsy", "@align(\"16\")\nmanual struct P:\n    x: i32\n"),
    ("names/decorator_unknown.hsy", "@shiny\nmanual struct P:\n    x: i32\n"),
    ("names/no_type.hsy", "comptime X = 3\n"),
    ("names/not_scalar.hsy", "comptime X: vector[i32] = 3\n"),
    ("names/does_not_fit.hsy", "comptime X: u8 = 256\n"),
    ("names/negative_unsigned.hsy", "comptime X: u64 = -1\n"),
    ("names/float_in_int.hsy", "comptime X: i32 = 1.5\n"),
    ("names/variant_mismatch.hsy", "manual enum A:\n    X\nmanual enum B:\n    Y\ncomptime M: B = A.X\n"),
    ("names/variant_fields.hsy", "manual enum A:\n    X(v: i32)\ncomptime M: A = A.X\n"),
    ("names/variant_missing.hsy", "manual enum A:\n    X\ncomptime M: A = A.Z\n"),
    ("names/overflow_add.hsy", "comptime X: i128 = 170141183460469231731687303715884105727 + 1\n"),
    ("names/overflow_mul.hsy", "comptime X: i128 = 170141183460469231731687303715884105727 * 2\n"),
    ("names/overflow_pow.hsy", "comptime X: i64 = 3 ** 81\n"),
    ("names/overflow_shl.hsy", "comptime X: i64 = 1 << 127\n"),
    ("names/shl_far.hsy", "comptime X: i64 = 1 << 200\n"),
    ("names/shr_negative.hsy", "comptime X: i64 = 8 >> -1\n"),
    ("names/neg_pow.hsy", "comptime X: i64 = 2 ** -1\n"),
    ("names/divide_zero.hsy", "comptime X: i64 = 1 // 0\n"),
    ("names/mod_zero.hsy", "comptime X: i64 = 1 % 0\n"),
    ("names/mixed.hsy", "comptime X: i64 = 1 + 1.0\n"),
    ("names/text_minus.hsy", "comptime X: str = \"a\" - \"b\"\n"),
    ("names/bool_plus.hsy", "comptime X: bool = True + False\n"),
    ("names/not_int.hsy", "comptime X: i64 = not 3\n"),
    ("names/nan.hsy", "comptime X: bool = (0.0 / 0.0) < 1.0\n"),
    ("names/float_mod.hsy", "comptime X: f64 = 5.0 % 2.0\n"),
    ("names/text_not_text.hsy", "comptime X: str = 3\n"),
    ("names/unknown_name.hsy", "comptime X: i32 = Y\n"),
    ("names/unknown_target.hsy", "comptime X: bool = target.planet == \"mars\"\n"),
    ("names/method_call.hsy", "comptime X: i32 = \"abc\".len()\n"),
    ("names/list_untyped.hsy", "comptime X = [1, 2]\n"),
    ("names/list_bad_item.hsy", "comptime X: array[i32, 2] = [1, foo()]\n"),
    ("names/assert_fails.hsy", "comptime assert(1 > 2, \"one is not more than two\")\n"),
    ("names/assert_plain.hsy", "comptime assert(1 > 2)\n"),
    ("names/assert_not_bool.hsy", "comptime assert(3)\n"),
    ("names/if_not_bool.hsy", "comptime if 3:\n    manual fn f() -> i32:\n        return 1\n"),
    ("names/size_unsized.hsy", "comptime X: size = size_of[vector]()\n"),
    ("names/size_void.hsy", "comptime X: size = size_of[mutex[i32]]()\n"),
    ("names/size_unknown.hsy", "comptime X: size = size_of[Nope]()\n"),
    ("names/size_generic.hsy", "manual struct B[T]:\n    x: T\ncomptime X: size = size_of[B[i32]]()\n"),
    (
        "names/size_generic_count.hsy",
        "manual struct B[T]:\n    x: T\ncomptime X: size = size_of[B[i32, u8]]()\n",
    ),
    ("names/size_qualified.hsy", "comptime X: size = size_of[fs.Stat]()\n"),
    ("names/size_self.hsy", "comptime X: size = size_of[Self]()\n"),
    ("names/size_simd_bad.hsy", "comptime X: size = size_of[SIMD[str, 4]]()\n"),
    ("names/size_atomic_bad.hsy", "comptime X: size = size_of[atomic[f64]]()\n"),
    (
        "names/size_array_const.hsy",
        "comptime N: i64 = 4\ncomptime X: size = size_of[array[u8, N]]()\ncomptime Y: size = size_of[array[u8, M]]()\n",
    ),
    ("names/size_array_neg.hsy", "comptime N: i64 = -4\ncomptime X: size = size_of[array[u8, N]]()\n"),
    (
        "names/size_fn.hsy",
        "comptime X: size = size_of[fn(i32) -> i32]() + size_of[&str]() + size_of[thread]()\n",
    ),
    ("names/other_call.hsy", "comptime X: i64 = abs(3)\n"),
    ("names/item_value.hsy", "comptime X: bool = item(3) == i32\n"),
    ("names/item_none.hsy", "comptime X: bool = item(i32) == i32\n"),
    (
        "names/panic.hsy",
        "comptime fn stop(n: i64) -> i64:\n    if n > 2:\n        panic(\"too big\")\n    return n\ncomptime X: i64 = stop(1) + stop(5)\n",
    ),
    ("names/panic_direct.hsy", "comptime X: i64 = panic(\"right here\")\n"),
    (
        "names/deep.hsy",
        "comptime fn down(n: i64) -> i64:\n    return down(n + 1)\ncomptime X: i64 = down(0)\n",
    ),
    (
        "names/forever.hsy",
        "comptime fn spin() -> i64:\n    mut i: i64 = 0\n    while True:\n        i += 1\n    return i\ncomptime X: i64 = spin()\n",
    ),
    ("names/arity.hsy", "comptime fn one(n: i64) -> i64:\n    return n\ncomptime X: i64 = one(1, 2)\n"),
    (
        "names/no_return.hsy",
        "comptime fn none(n: i64) -> i64:\n    if n > 100:\n        return n\ncomptime X: i64 = none(1)\n",
    ),
    ("names/bad_param.hsy", "comptime fn one(n: u8) -> u8:\n    return n\ncomptime X: u8 = one(300)\n"),
    ("names/bad_return.hsy", "comptime fn one(n: i64) -> u8:\n    return n\ncomptime X: u8 = one(300)\n"),
    (
        "names/type_param_value.hsy",
        "comptime fn one(t: type) -> i64:\n    return 1\ncomptime X: i64 = one(3)\n",
    ),
    (
        "names/value_param_type.hsy",
        "comptime fn one(n: i64) -> i64:\n    return n\ncomptime X: i64 = one(i32)\n",
    ),
    (
        "names/cannot.hsy",
        "comptime fn one(n: i64) -> i64:\n    print(n)\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/cannot_match.hsy",
        "comptime fn one(n: i64) -> i64:\n    match n:\n        case _:\n            return 1\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/assign_field.hsy",
        "comptime fn one(n: i64) -> i64:\n    n.x = 1\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/assign_unknown.hsy",
        "comptime fn one(n: i64) -> i64:\n    y = 1\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/loop_other.hsy",
        "comptime fn one(n: i64) -> i64:\n    for x in [1, 2]:\n        n += x\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/loop_text.hsy",
        "comptime fn one(n: i64) -> i64:\n    for x in range(\"a\"):\n        n += 1\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/loop_step.hsy",
        "comptime fn one(n: i64) -> i64:\n    for x in range(0, 4, 0):\n        n += 1\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/condition.hsy",
        "comptime fn one(n: i64) -> i64:\n    if n:\n        return 1\n    return 0\ncomptime X: i64 = one(1)\n",
    ),
    ("names/return_nothing.hsy", "comptime fn one(n: i64) -> i64:\n    return\ncomptime X: i64 = one(1)\n"),
    (
        "names/tuple_var.hsy",
        "comptime fn one(n: i64) -> i64:\n    a, b = (1, 2)\n    return n\ncomptime X: i64 = one(1)\n",
    ),
    (
        "names/global_known.hsy",
        "comptime T: str = \"abc\"\ncomptime U: str = T + \"d\"\ncomptime V: bool = T == \"abc\"\n",
    ),
    ("names/size_struct.hsy", "manual struct P:\n    x: i32\ncomptime X: size = size_of[P]()\n"),
    (
        "names/size_struct_inside.hsy",
        "manual struct P:\n    x: i32\ncomptime X: size = align_of[(u8, array[Optional[P], 2])]()\n",
    ),
    ("names/size_enum_fields.hsy", "manual enum E:\n    A(x: i32)\n    B\ncomptime X: size = size_of[E]()\n"),
    (
        "names/size_in_comptime_fn.hsy",
        "manual struct P:\n    x: i32\ncomptime fn width(t: type) -> i64:\n    return size_of[t]()\ncomptime X: i64 = width(P)\n",
    ),
    (
        "sig/traits_lib.hsy",
        "trait Describe:\n    method describe(&self) -> str\n    method label(&self) -> str:\n        return \"thing\"\n\ntrait Measure:\n    method size(&self, scale: i32) -> i64\n",
    ),
    (
        "sig/good.hsy",
        "from io import print\nfrom traits_lib import Describe, Measure\n\nmanual struct Point(Describe, Equal, Show):\n    x: i32 = 1\n    y: i32 = -2\n    name: str\n\n    method describe(&self) -> str:\n        return \"point\"\n\n    method equal(&self, other: &Point) -> bool:\n        return self.x == other.x\n\n    method show(&self) -> str:\n        return \"p\"\n\nmanual enum Shape(Describe):\n    Dot\n    Circle(radius: f64 = 1.5)\n\n    method describe(&self) -> str:\n        return \"shape\"\n\nmanual struct Pair[A, B](Show):\n    first: A\n    second: B\n\n    method show(&self) -> str:\n        return \"pair\"\n\n    method swap(&self) -> Pair[B, A]:\n        return Pair[B, A](first=self.second, second=self.first)\n\n    method pick[C](&self, owned c: C) -> C:\n        return c\n\nmanual enum Either[L, R]:\n    Left(value: L)\n    Right(value: R)\n\nmanual struct Holder[T: Equal]:\n    item: T\n\nmanaged struct Node:\n    value: i64\n    next: Optional[Node]\n\nmanaged struct Tree:\n    left: Node\n    items: vector[i64]\n\n    method total(self, extra: Node, n: i64) -> i64:\n        return n\n\nmanual struct Wrapper:\n    inner: Pair[i32, str]\n    choice: Either[i32, bool]\n    held: Holder[u8]\n    cells: array[Pair[u8, u8], 2]\n\ncomptime fn row(t: type) -> type:\n    return vector[t]\n\nmanual fn rows[T](owned values: row(T)) -> row(T):\n    return values\n\nmanual fn fixed[N: size](values: &array[i32, N]) -> size:\n    return N\n\nmanual fn count(owned items: vector[i32], limit: i32 = 10, name: &str = \"x\", flag: bool = True) -> i32:\n    return limit\n\nmanaged fn keep(items: vector[i32], text: str, n: i64) -> vector[i32]:\n    return items\n\nimport extern_lib\nextern fn strlen(text: ptr[u8]) -> size\n\n@panic_handler\nmanual fn on_panic(message: &str):\n    pass\n\nmanual fn main() -> i32:\n    return 0\n",
    ),
    ("sig/extern_lib.hsy", "extern fn strlen(text: ptr[u8]) -> size\n"),
    (
        "sig/helper_lib.hsy",
        "manual struct Helper:\n    x: i32\n\ntrait Helped:\n    method help(&self, h: &Helper, n: u8 = 7) -> i32:\n        return 1\n",
    ),
    ("sig/default_elsewhere.hsy", "from helper_lib import Helped\nmanual struct P(Helped):\n    x: i32\n"),
    ("sig/default_seen.hsy", "from helper_lib import Helped, Helper\nmanual struct P(Helped):\n    x: i32\n"),
    ("sig/missing_method.hsy", "from traits_lib import Measure\nmanual struct P(Measure):\n    x: i32\n"),
    (
        "sig/mismatch.hsy",
        "from traits_lib import Measure\nmanual struct P(Measure):\n    x: i32\n\n    method size(&self, scale: i64) -> i64:\n        return 1\n",
    ),
    (
        "sig/mismatch_default.hsy",
        "from traits_lib import Describe\nmanual struct P(Describe):\n    x: i32\n\n    method describe(&self) -> str:\n        return \"p\"\n\n    method label(&self) -> i32:\n        return 1\n",
    ),
    ("sig/unknown_trait.hsy", "manual struct P(Nope):\n    x: i32\n"),
    (
        "sig/trait_twice.hsy",
        "manual struct P(Show, Show):\n    x: i32\n\n    method show(&self) -> str:\n        return \"p\"\n",
    ),
    ("sig/trait_plain.hsy", "trait T:\n    method m(self) -> i32\n"),
    ("sig/trait_unknown_type.hsy", "trait T:\n    method m(&self, x: Nope) -> i32\n"),
    (
        "sig/bound_unmet.hsy",
        "manual struct H[T: Order]:\n    x: T\nmanual struct P:\n    x: i32\nmanual fn f(h: &H[P]):\n    pass\n",
    ),
    ("sig/generic_count.hsy", "manual struct H[T]:\n    x: T\nmanual fn f(h: &H[i32, u8]):\n    pass\n"),
    (
        "sig/generic_default.hsy",
        "manual struct H[T]:\n    x: T\n\n    method m(&self, n: i32 = 3) -> i32:\n        return n\nmanual fn f(h: &H[i32]):\n    pass\n",
    ),
    ("sig/generic_ref_field.hsy", "manual struct H[T]:\n    x: &T\nmanual fn f(h: &H[i32]):\n    pass\n"),
    (
        "sig/generic_missing_impl.hsy",
        "manual struct H[T](Show):\n    x: T\nmanual fn f(h: &H[i32]):\n    pass\n",
    ),
    ("sig/extern_other.hsy", "import extern_lib\nextern fn strlen(text: ptr[u8]) -> i32\n"),
    ("sig/field_twice.hsy", "manual struct P:\n    x: i32\n    x: i64\n"),
    ("sig/field_ref.hsy", "manual struct P:\n    x: &i32\n"),
    ("sig/field_default_bad.hsy", "manual struct P:\n    x: u8 = 300\n"),
    ("sig/raises_int.hsy", "manual fn f() raises i32:\n    pass\n"),
    ("sig/raises_twice.hsy", "manual struct E:\n    code: i32\nmanual fn f() raises E | E:\n    pass\n"),
    ("sig/generic_twice.hsy", "manual fn f[T, T](x: T):\n    pass\n"),
    ("sig/bound_unknown.hsy", "manual fn f[T: Nope](x: T):\n    pass\n"),
    ("sig/value_not_int.hsy", "manual fn f[N: f64](x: i32):\n    pass\n"),
    (
        "sig/handler_twice.hsy",
        "@panic_handler\nmanual fn a(message: &str):\n    pass\n@panic_handler\nmanual fn b(message: &str):\n    pass\n",
    ),
    ("sig/handler_bad.hsy", "@panic_handler\nmanual fn a(message: &str) -> i32:\n    return 1\n"),
    ("sig/decorator_fn.hsy", "@inline\nmanual fn a():\n    pass\n"),
    ("sig/main_missing.hsy", "manual fn other():\n    pass\n"),
    ("sig/main_struct.hsy", "manual struct main:\n    x: i32\n"),
    ("sig/main_params.hsy", "manual fn main(x: i32):\n    pass\n"),
    ("sig/main_ret.hsy", "manual fn main() -> i64:\n    return 0\n"),
    ("sig/main_raises.hsy", "manual struct E:\n    code: i32\nmanual fn main() raises E:\n    pass\n"),
    (
        "sig/main_raises_managed.hsy",
        "manual struct E:\n    code: i32\nmanaged fn main() raises E:\n    pass\n",
    ),
    (
        "sig/contains_itself.hsy",
        "manual struct A:\n    b: Optional[B]\nmanual struct B:\n    a: array[A, 2]\n",
    ),
    ("sig/contains_enum.hsy", "manual enum E:\n    Some(a: A)\n    No\nmanual struct A:\n    e: E\n"),
    ("sig/managed_enum_data.hsy", "managed enum E:\n    A(x: i32)\n"),
    (
        "sig/manual_plain_self.hsy",
        "manual struct P:\n    x: i32\n\n    method m(self) -> i32:\n        return 1\n",
    ),
    ("sig/not_borrowed.hsy", "manual fn f(items: vector[i32]):\n    pass\n"),
    ("sig/ret_ref.hsy", "manual fn f(x: &i32) -> &i32:\n    return x\n"),
    ("sig/capture.hsy", "manual fn f[&x]():\n    pass\n"),
    ("sig/default_bad.hsy", "manual fn f(x: u8 = 300):\n    pass\n"),
    (
        "sig/computed_value.hsy",
        "comptime fn width(t: type) -> i64:\n    return 4\nmanual fn f(x: width(i32)):\n    pass\n",
    ),
    (
        "sig/generic_enum_bound.hsy",
        "manual enum E[T: Hash]:\n    A(x: T)\nmanual struct P:\n    x: i32\nmanual fn f(e: &E[P]):\n    pass\n",
    ),
    ("sig/qualified_generic.hsy", "import traits_lib\nmanual fn f(x: &traits_lib.Describe):\n    pass\n"),
    ("names/default_global.hsy", "import io\ncomptime X: bool = io.stdout == 1\n"),
];

/// Programs for the type checker, each aimed at one of its rules.
const CHECK_FIXTURES: &[(&str, &str)] = &[
    (
        "check/ok_basic.hsy",
        "manual fn add(a: i32, b: i32 = 2) -> i32:\n    return a + b\n\nmanual fn main():\n    const x: i32 = add(1)\n    mut y: i32 = add(b=3, a=x)\n    y += 1\n    y = y * 2 - x % 3\n    mut z: u8 = 255\n    z = z & 15 | 3 ^ 1\n    const neg: i8 = -128\n    const f: f64 = -1.5\n    const g: f32 = 2\n    const t: (i32, bool) = (y, True)\n    const (p, q): (i32, bool) = t\n    if p > 0 and q or not q:\n        pass\n    elif y == 3:\n        pass\n    else:\n        y <<= 2\n    while y < 100:\n        y += neg\n        if y > 50:\n            break\n        continue\n    for i in range(10):\n        _ = i\n    for j in range(u64(3), 10, 2):\n        _ = j\n    _ = f + 1.0\n    _ = g\n    _ = z\n    _ = ~y\n",
    ),
    (
        "check/unused.hsy",
        "manual fn main():\n    const b: i32 = 1\n    const a: i32 = 2\n    mut c: i32 = 3\n    c = 4\n    const _d: i32 = 5\n    if True:\n        const inner: bool = False\n",
    ),
    (
        "check/int_div.hsy",
        "manual fn main():\n    const a: i32 = 7\n    const b: i32 = a / 2\n    _ = b\n    const c: f64 = 7.0 / 2.0\n    _ = c\n",
    ),
    ("check/no_type.hsy", "manual fn main():\n    const x = 1\n"),
    ("check/no_type_tuple.hsy", "manual fn main():\n    mut (a, b) = (1, 2)\n"),
    ("check/mismatch.hsy", "manual fn main():\n    const x: i64 = 1\n    const y: i32 = x\n"),
    (
        "check/mismatch_pair.hsy",
        "manual fn main():\n    const x: i64 = 1\n    const y: i32 = 2\n    _ = x + y\n",
    ),
    ("check/overflow.hsy", "manual fn main():\n    const x: u8 = 256\n"),
    ("check/neg_overflow.hsy", "manual fn main():\n    const x: i8 = -129\n"),
    ("check/assign_twice.hsy", "manual fn main():\n    const x: i32 = 1\n    x = 2\n"),
    ("check/assign_const.hsy", "comptime LIMIT: i32 = 3\n\nmanual fn main():\n    LIMIT = 4\n"),
    ("check/assign_unknown.hsy", "manual fn main():\n    nothing = 4\n"),
    ("check/read_unknown.hsy", "manual fn main():\n    _ = nothing\n"),
    ("check/read_discard.hsy", "manual fn main():\n    _ = _\n"),
    ("check/read_type.hsy", "manual struct P:\n    a: i32\n\nmanual fn main():\n    _ = P\n"),
    (
        "check/const_use.hsy",
        "comptime LIMIT: i32 = 3\ncomptime ON: bool = True\n\nmanual fn main():\n    const x: i32 = LIMIT + 1\n    if ON:\n        _ = x\n",
    ),
    ("check/redefined.hsy", "manual fn main():\n    const x: i32 = 1\n    const x: i32 = 2\n"),
    (
        "check/shadow_inner.hsy",
        "manual fn main():\n    const x: i32 = 1\n    if True:\n        const x: i32 = 2\n        _ = x\n    _ = x\n",
    ),
    (
        "check/no_return.hsy",
        "manual fn f(a: i32) -> i32:\n    if a > 0:\n        return 1\n\nmanual fn main():\n    _ = f(1)\n",
    ),
    (
        "check/returns_all.hsy",
        "manual fn f(a: i32) -> i32:\n    if a > 0:\n        return 1\n    elif a < 0:\n        return 2\n    else:\n        return 3\n\nmanual fn g() -> i32:\n    while True:\n        return 1\n\nmanual fn h(a: i32) -> i32:\n    while True:\n        if a > 0:\n            return a\n\nmanual fn main():\n    _ = f(1) + g() + h(2)\n",
    ),
    ("check/return_void.hsy", "manual fn main():\n    return 1\n"),
    ("check/return_missing.hsy", "manual fn f() -> i32:\n    return\n\nmanual fn main():\n    _ = f()\n"),
    ("check/break_outside.hsy", "manual fn main():\n    break\n"),
    ("check/not_bool.hsy", "manual fn main():\n    if 1:\n        pass\n"),
    ("check/while_not_bool.hsy", "manual fn main():\n    while 2.0:\n        pass\n"),
    ("check/neg_unsigned.hsy", "manual fn main():\n    const x: u32 = 1\n    _ = -x\n"),
    ("check/not_int.hsy", "manual fn main():\n    _ = not 1\n"),
    ("check/bitnot_float.hsy", "manual fn main():\n    _ = ~1.5\n"),
    ("check/mod_float.hsy", "manual fn main():\n    _ = 1.5 % 2.0\n"),
    ("check/add_bool.hsy", "manual fn main():\n    _ = True + False\n"),
    ("check/str_concat.hsy", "manual fn main():\n    const a: str = \"x\" + \"y\"\n    _ = a\n"),
    ("check/compare_bool.hsy", "manual fn main():\n    _ = True < False\n"),
    ("check/shift_float.hsy", "manual fn main():\n    _ = 1.5 << 2\n"),
    ("check/shift_amount.hsy", "manual fn main():\n    _ = 1 << 2.0\n"),
    (
        "check/shift_ok.hsy",
        "manual fn main():\n    const a: u64 = 1\n    const b: u8 = 3\n    _ = a << b\n    mut c: i32 = 1\n    c >>= b\n    _ = c\n",
    ),
    (
        "check/is_none.hsy",
        "manual fn main():\n    const x: Optional[i32] = None\n    if x is not None:\n        _ = x + 1\n    if x is None or x > 2:\n        pass\n    if x is None:\n        return\n    _ = x * 2\n",
    ),
    (
        "check/narrow_lost.hsy",
        "manual fn main():\n    mut x: Optional[i32] = 3\n    if x is not None:\n        x = None\n        _ = x + 1\n",
    ),
    ("check/narrow_none_needed.hsy", "manual fn main():\n    const x: Optional[i32] = None\n    _ = x + 1\n"),
    ("check/is_not_optional.hsy", "manual fn main():\n    const x: i32 = 1\n    _ = x is None\n"),
    ("check/is_value.hsy", "manual fn main():\n    const x: Optional[i32] = 1\n    _ = x is 3\n"),
    ("check/none_bare.hsy", "manual fn main():\n    const x: i32 = None\n"),
    ("check/named_outside.hsy", "manual fn main():\n    _ = a=3\n"),
    (
        "check/wrap_optional.hsy",
        "manual fn f(a: Optional[i64]) -> Optional[i64]:\n    if a is None:\n        return 4\n    return a\n\nmanual fn main():\n    _ = f(3)\n    _ = f(None)\n",
    ),
    ("check/call_unknown.hsy", "manual fn main():\n    nothing()\n"),
    ("check/call_print.hsy", "manual fn main():\n    print(\"x\")\n"),
    ("check/call_not_fn.hsy", "comptime N: i32 = 3\n\nmanual fn main():\n    N()\n"),
    (
        "check/call_type_args.hsy",
        "manual fn f() -> i32:\n    return 1\n\nmanual fn main():\n    _ = f[i32]()\n",
    ),
    (
        "check/call_missing.hsy",
        "manual fn f(a: i32, b: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(1)\n",
    ),
    (
        "check/call_too_many.hsy",
        "manual fn f(a: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(1, 2)\n",
    ),
    (
        "check/call_named_twice.hsy",
        "manual fn f(a: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(1, a=2)\n",
    ),
    (
        "check/call_named_unknown.hsy",
        "manual fn f(a: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(c=2)\n",
    ),
    (
        "check/call_positional_after.hsy",
        "manual fn f(a: i32, b: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(a=1, 2)\n",
    ),
    (
        "check/call_wrong_type.hsy",
        "manual fn f(a: i32) -> i32:\n    return a\n\nmanual fn main():\n    _ = f(1.5)\n",
    ),
    (
        "check/call_raises.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    f()\n",
    ),
    ("check/range_outside.hsy", "manual fn main():\n    _ = range(3)\n"),
    ("check/range_float.hsy", "manual fn main():\n    for i in range(1.5):\n        _ = i\n"),
    ("check/range_zero_step.hsy", "manual fn main():\n    for i in range(0, 10, 0):\n        _ = i\n"),
    (
        "check/range_mixed.hsy",
        "manual fn main():\n    const n: u8 = 4\n    const m: i64 = 9\n    for i in range(n, m):\n        _ = i\n",
    ),
    ("check/range_empty.hsy", "manual fn main():\n    for i in range():\n        _ = i\n"),
    (
        "check/move_twice.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    _ = take(s)\n    _ = take(s)\n",
    ),
    (
        "check/move_in_loop.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    while True:\n        _ = take(s)\n",
    ),
    (
        "check/move_then_break.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    while True:\n        _ = take(s)\n        break\n",
    ),
    (
        "check/move_branch.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    if True:\n        _ = take(s)\n    _ = take(s)\n",
    ),
    (
        "check/move_branch_returns.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    if True:\n        _ = take(s)\n        return\n    _ = take(s)\n",
    ),
    (
        "check/move_refill.hsy",
        "manual fn step(owned s: str) -> str:\n    return s\n\nmanual fn main():\n    mut s: str = \"x\"\n    mut n: i32 = 0\n    while True:\n        s = step(s)\n        n += 1\n        if n > 3:\n            break\n",
    ),
    (
        "check/move_reassign.hsy",
        "manual fn take(owned s: str) -> i32:\n    return 1\n\nmanual fn main():\n    mut s: str = \"x\"\n    _ = take(s)\n    s = \"y\"\n    _ = take(s)\n",
    ),
    (
        "check/move_copyable.hsy",
        "manual fn take(a: i32) -> i32:\n    return a\n\nmanual fn main():\n    const a: i32 = 1\n    _ = take(a)\n    _ = take(a)\n",
    ),
    (
        "check/move_tuple.hsy",
        "manual fn main():\n    const s: str = \"x\"\n    const t: (str, i32) = (s, 1)\n    const u: str = s\n    _ = t\n    _ = u\n",
    ),
    (
        "check/move_return_loop.hsy",
        "manual fn f(owned s: str) -> str:\n    while True:\n        return s\n\nmanual fn main():\n    _ = f(\"x\")\n",
    ),
    (
        "check/method_body.hsy",
        "manual struct Counter:\n    n: i32\n\n    method twice(&self, k: i32) -> i32:\n        const unused: i32 = 2\n        return k * 2\n\nmanual enum Light:\n    On\n    Off\n\n    method code(self, x: i32) -> i32:\n        if x > 1:\n            return 1\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/compare_struct.hsy",
        "manual struct P:\n    a: i32\n\nmanual fn origin(owned p: P) -> bool:\n    return p < p\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/add_struct.hsy",
        "manual struct P:\n    a: i32\n\nmanual fn twice(owned p: P, owned q: P) -> bool:\n    _ = p + q\n    return True\n\nmanual fn main():\n    pass\n",
    ),
    ("check/tuple_arity.hsy", "manual fn main():\n    const (a, b): (i32, i32, i32) = (1, 2, 3)\n"),
    ("check/tuple_not.hsy", "manual fn main():\n    const (a, b): i32 = 1\n"),
    ("check/compound_mismatch.hsy", "manual fn main():\n    mut x: i32 = 1\n    x += 1.5\n"),
    ("check/compound_bool.hsy", "manual fn main():\n    mut x: bool = True\n    x += True\n"),
    ("check/ref_write.hsy", "manual fn bump(n: &i32):\n    n = 3\n\nmanual fn main():\n    pass\n"),
    (
        "check/ref_param_read.hsy",
        "manual fn get(n: &i32) -> i32:\n    return n + 1\n\nmanual fn set(n: &mut i32):\n    n = n * 2\n\nmanual fn main():\n    pass\n",
    ),
    ("check/float_literal_int.hsy", "manual fn main():\n    const x: i32 = 1.5\n"),
    ("check/optional_compare.hsy", "manual fn main():\n    const x: Optional[i32] = 1\n    _ = x + 1\n"),
    (
        "check/deep_narrowing.hsy",
        "manual fn main():\n    const x: Optional[i32] = 1\n    const y: Optional[i32] = None\n    if x is not None and y is not None and x > y:\n        pass\n    while x is None:\n        break\n",
    ),
    (
        "check/void_value.hsy",
        "manual fn nothing():\n    pass\n\nmanual fn main():\n    const x: i32 = nothing()\n",
    ),
    ("check/loop_shadow.hsy", "manual fn main():\n    for i in range(3):\n        const i: i32 = 2\n"),
    (
        "check/char_compare.hsy",
        "manual fn main():\n    const a: char = 'a'\n    const b: bool = a < 'z' and \"a\" <= \"b\"\n    _ = b\n",
    ),
    ("check/unused_loop.hsy", "manual fn main():\n    for i in range(3):\n        pass\n"),
    (
        "check/unused_param.hsy",
        "manual fn f(a: i32, _b: i32) -> i32:\n    return 1\n\nmanual fn main():\n    _ = f(1, 2)\n",
    ),
    (
        "check/unused_nested_order.hsy",
        "manual fn main():\n    const z: i32 = 1\n    if True:\n        const y: i32 = 1\n    const a: i32 = 1\n",
    ),
];

/// The type checker's second step: fields, methods, built-in calls, references and `match`.
const CHECK_FIXTURES_2: &[(&str, &str)] = &[
    (
        "check/lib.hsy",
        "manual struct Secret:\n    code: i32\n    priv hidden: i32\n\nmanual struct Sealed:\n    priv items: vector[i32]\n    priv name: str\n\ncomptime LIMIT: i32 = 7\n\nmanual fn twice(n: i32) -> i32:\n    return n * 2\n\nmanual fn make() -> Secret:\n    return Secret(code=1, hidden=2)\n",
    ),
    (
        "check/fields_ok.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    mut p: Point = Point(1, y=2)\n    p.x = p.y + 3\n    p.y += 1\n    const q: Point = Point(x=p.x, y=0)\n    _ = q.x\n",
    ),
    (
        "check/field_unknown.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    const p: Point = Point(1, 2)\n    _ = p.z\n",
    ),
    ("check/field_of_int.hsy", "manual fn main():\n    const n: i32 = 1\n    _ = n.x\n"),
    (
        "check/field_assign_const.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    const p: Point = Point(1, 2)\n    p.x = 3\n",
    ),
    (
        "check/field_assign_ref.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn move_it(p: &Point):\n    p.x = 3\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/field_assign_mut_ref.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn move_it(p: &mut Point):\n    p.x = 3\n\nmanual fn main():\n    mut p: Point = Point(1, 2)\n    move_it(&mut p)\n    _ = p.x\n",
    ),
    (
        "check/construct_missing.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    _ = Point(1)\n",
    ),
    (
        "check/construct_named_unknown.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    _ = Point(1, z=2)\n",
    ),
    (
        "check/construct_wrong.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual fn main():\n    _ = Point(1, 2.5)\n",
    ),
    (
        "check/construct_default.hsy",
        "manual struct Opt:\n    level: i32 = 3\n    name: Optional[str] = None\n\nmanual fn main():\n    const o: Opt = Opt()\n    _ = o.level\n",
    ),
    (
        "check/private_field.hsy",
        "import lib\n\nmanual fn main():\n    const s: lib.Secret = lib.make()\n    _ = s.code\n    _ = s.hidden\n",
    ),
    ("check/private_build.hsy", "import lib\n\nmanual fn main():\n    _ = lib.Secret(1, 2)\n"),
    (
        "check/private_empty.hsy",
        "import lib\n\nmanual fn main():\n    const s: lib.Sealed = lib.Sealed()\n    _ = s\n",
    ),
    (
        "check/module_const.hsy",
        "import lib\n\nmanual fn main():\n    const n: i32 = lib.LIMIT + lib.twice(2)\n    _ = n\n    _ = lib.nothing\n",
    ),
    ("check/module_not_const.hsy", "import lib\n\nmanual fn main():\n    _ = lib.twice\n"),
    ("check/module_call_args.hsy", "import lib\n\nmanual fn main():\n    _ = lib.twice(1, 2)\n"),
    ("check/module_type_args.hsy", "import lib\n\nmanual fn main():\n    _ = lib.twice[i32](1)\n"),
    ("check/module_not_callable.hsy", "import lib\n\nmanual fn main():\n    _ = lib.LIMIT()\n"),
    (
        "check/narrow_field.hsy",
        "manual struct Node:\n    next: Optional[i32]\n\nmanual fn main():\n    mut n: Node = Node(next=None)\n    if n.next is not None:\n        _ = n.next + 1\n    n.next = 3\n    if n.next is None:\n        return\n    _ = n.next * 2\n",
    ),
    (
        "check/narrow_field_lost.hsy",
        "manual struct Node:\n    next: Optional[i32]\n\nmanual fn main():\n    mut n: Node = Node(next=1)\n    if n.next is not None:\n        n.next = None\n        _ = n.next + 1\n",
    ),
    (
        "check/tuple_index.hsy",
        "manual fn main():\n    mut t: (i32, str) = (1, \"a\")\n    t[0] = t[0] + 1\n    _ = t[1]\n",
    ),
    (
        "check/tuple_index_bounds.hsy",
        "manual fn main():\n    const t: (i32, str) = (1, \"a\")\n    _ = t[2]\n",
    ),
    (
        "check/tuple_index_name.hsy",
        "manual fn main():\n    const t: (i32, str) = (1, \"a\")\n    const i: i32 = 0\n    _ = t[i]\n",
    ),
    (
        "check/tuple_move_part.hsy",
        "manual fn main():\n    const t: (i32, str) = (1, \"a\")\n    const s: str = t[1]\n    _ = s\n",
    ),
    (
        "check/array_ok.hsy",
        "manual fn main():\n    mut a: array[i32, 3] = [1, 2, 3]\n    a[1] = a[0] + a[2]\n    const v: vector[u8] = [1, 2]\n    _ = v[0]\n",
    ),
    ("check/array_bounds.hsy", "manual fn main():\n    const a: array[i32, 3] = [1, 2, 3]\n    _ = a[3]\n"),
    (
        "check/array_negative.hsy",
        "manual fn main():\n    const a: array[i32, 3] = [1, 2, 3]\n    _ = a[-1]\n",
    ),
    ("check/array_length.hsy", "manual fn main():\n    const a: array[i32, 3] = [1, 2]\n"),
    ("check/array_mixed.hsy", "manual fn main():\n    const a: array[i32, 2] = [1, 2.5]\n"),
    (
        "check/array_index_float.hsy",
        "manual fn main():\n    const a: array[i32, 2] = [1, 2]\n    _ = a[1.0]\n",
    ),
    (
        "check/list_inferred.hsy",
        "manual fn main():\n    const a: array[i64, 2] = [1, 2]\n    const v: vector[str] = [\"a\"]\n    _ = a\n    _ = v\n",
    ),
    ("check/not_indexable.hsy", "manual fn main():\n    const n: i32 = 1\n    _ = n[0]\n"),
    (
        "check/vector_move_item.hsy",
        "manual fn main():\n    const v: vector[str] = [\"a\"]\n    const s: str = v[0]\n",
    ),
    ("check/assign_call.hsy", "manual fn one() -> i32:\n    return 1\n\nmanual fn main():\n    one() = 2\n"),
    (
        "check/enum_ok.hsy",
        "manual enum Shape:\n    Dot\n    Circle(radius: f64)\n    Rect(w: f64, h: f64)\n\nmanual fn area(owned s: Shape) -> f64:\n    match s:\n        case Shape.Dot:\n            return 0.0\n        case Shape.Circle(r):\n            return r * r * 3.14\n        case Shape.Rect(w, h):\n            return w * h\n\nmanual fn main():\n    _ = area(Shape.Circle(1.0))\n    _ = area(Shape.Rect(w=1.0, h=2.0))\n    _ = area(Shape.Dot)\n",
    ),
    (
        "check/enum_unknown_variant.hsy",
        "manual enum Color:\n    Red\n    Green\n\nmanual fn main():\n    _ = Color.Blue\n",
    ),
    (
        "check/enum_variant_args.hsy",
        "manual enum Shape:\n    Circle(radius: f64)\n\nmanual fn main():\n    _ = Shape.Circle()\n",
    ),
    (
        "check/match_missing.hsy",
        "manual enum Color:\n    Red\n    Green\n    Blue\n\nmanual fn main():\n    const c: Color = Color.Red\n    match c:\n        case Color.Red:\n            pass\n",
    ),
    (
        "check/match_never.hsy",
        "manual fn main():\n    const n: i32 = 3\n    match n:\n        case 1:\n            pass\n        case x:\n            _ = x\n        case 2:\n            pass\n        case _:\n            pass\n",
    ),
    (
        "check/match_int_missing.hsy",
        "manual fn main():\n    const n: i32 = 3\n    match n:\n        case 1 | 2:\n            pass\n",
    ),
    (
        "check/match_bool.hsy",
        "manual fn main():\n    const b: bool = True\n    match b:\n        case True:\n            pass\n        case False:\n            pass\n    match b:\n        case True:\n            pass\n",
    ),
    (
        "check/match_optional.hsy",
        "manual fn main():\n    const o: Optional[i32] = 3\n    match o:\n        case None:\n            pass\n        case 3:\n            pass\n        case n:\n            _ = n\n    match o:\n        case 1:\n            pass\n",
    ),
    (
        "check/match_wrong_enum.hsy",
        "manual enum A:\n    X\n\nmanual enum B:\n    Y\n\nmanual fn main():\n    const a: A = A.X\n    match a:\n        case B.Y:\n            pass\n",
    ),
    (
        "check/match_fields_count.hsy",
        "manual enum S:\n    P(a: i32, b: i32)\n\nmanual fn main():\n    const s: S = S.P(1, 2)\n    match s:\n        case S.P(x):\n            pass\n",
    ),
    (
        "check/match_or_names.hsy",
        "manual enum S:\n    P(a: i32)\n    Q(b: i32)\n    R(c: str)\n\nmanual fn main():\n    const s: S = S.P(1)\n    match s:\n        case S.P(x) | S.Q(x):\n            _ = x\n        case S.R(y) | S.R(z):\n            pass\n",
    ),
    (
        "check/match_or_covers.hsy",
        "manual enum C:\n    A\n    B(n: i32)\n    D\n\nmanual fn main():\n    const c: C = C.A\n    match c:\n        case C.A | C.B(_):\n            pass\n        case C.D:\n            pass\n    const b: bool = True\n    match b:\n        case True | False:\n            pass\n",
    ),
    (
        "check/match_guard.hsy",
        "manual fn main():\n    const n: i32 = 3\n    match n:\n        case x if x > 2:\n            _ = x\n        case y:\n            pass\n",
    ),
    (
        "check/match_ref.hsy",
        "manual enum T:\n    Text(s: str)\n    Nothing\n\nmanual fn main():\n    mut t: T = T.Text(\"a\")\n    match &t:\n        case T.Text(s):\n            _ = s\n        case T.Nothing:\n            pass\n    match &mut t:\n        case T.Text(s):\n            pass\n        case _:\n            pass\n",
    ),
    (
        "check/match_ref_const.hsy",
        "manual enum T:\n    Text(s: str)\n\nmanual fn main():\n    const t: T = T.Text(\"a\")\n    match &mut t:\n        case T.Text(s):\n            _ = s\n",
    ),
    (
        "check/match_moves.hsy",
        "manual enum T:\n    Text(s: str)\n    Nothing\n\nmanual fn main():\n    const t: T = T.Text(\"a\")\n    match t:\n        case T.Text(s):\n            _ = s\n        case T.Nothing:\n            pass\n    match t:\n        case _:\n            pass\n",
    ),
    (
        "check/match_none_int.hsy",
        "manual fn main():\n    const n: i32 = 1\n    match n:\n        case None:\n            pass\n",
    ),
    (
        "check/match_literal_str.hsy",
        "manual fn main():\n    const s: str = \"a\"\n    match s:\n        case 1:\n            pass\n",
    ),
    (
        "check/match_dup_bind.hsy",
        "manual enum S:\n    P(a: i32, b: i32)\n\nmanual fn main():\n    const s: S = S.P(1, 2)\n    match s:\n        case S.P(x, x):\n            pass\n",
    ),
    (
        "check/match_returns.hsy",
        "manual enum C:\n    A\n    B\n\nmanual fn pick(c: C) -> i32:\n    match c:\n        case C.A:\n            return 1\n        case C.B:\n            return 2\n\nmanual fn main():\n    _ = pick(C.A)\n",
    ),
    (
        "check/methods_ok.hsy",
        "manual struct Point:\n    x: i32\n    y: i32\n\nmanual struct Counter:\n    n: i32\n\n    method get(&self) -> i32:\n        return self.n\n\n    method bump(&mut self, by: i32 = 1):\n        self.n += by\n\n    method into_n(owned self) -> i32:\n        return self.n\n\n    method zero() -> Counter:\n        return Counter(n=0)\n\nmanual fn main():\n    mut c: Counter = Counter.zero()\n    c.bump()\n    c.bump(by=2)\n    _ = c.get() + Counter(n=4).get()\n    _ = c.into_n()\n",
    ),
    (
        "check/method_unknown.hsy",
        "manual struct C:\n    n: i32\n\nmanual fn main():\n    const c: C = C(1)\n    c.nothing()\n",
    ),
    (
        "check/method_not_mut.hsy",
        "manual struct C:\n    n: i32\n\n    method bump(&mut self):\n        self.n += 1\n\nmanual fn main():\n    const c: C = C(1)\n    c.bump()\n",
    ),
    (
        "check/method_temp_mut.hsy",
        "manual struct C:\n    n: i32\n\n    method bump(&mut self):\n        self.n += 1\n\nmanual fn main():\n    C(1).bump()\n",
    ),
    (
        "check/method_static_self.hsy",
        "manual struct C:\n    n: i32\n\n    method get(&self) -> i32:\n        return self.n\n\nmanual fn main():\n    _ = C.get()\n",
    ),
    (
        "check/method_no_self.hsy",
        "manual struct C:\n    n: i32\n\n    method zero() -> C:\n        return C(0)\n\nmanual fn main():\n    const c: C = C(1)\n    _ = c.zero()\n",
    ),
    (
        "check/method_moved.hsy",
        "manual struct C:\n    s: str\n\n    method into_s(owned self) -> str:\n        return self.s\n\nmanual fn main():\n    const c: C = C(\"a\")\n    _ = c.into_s()\n    _ = c.into_s()\n",
    ),
    (
        "check/method_type_args.hsy",
        "manual struct C:\n    n: i32\n\n    method get(&self) -> i32:\n        return self.n\n\nmanual fn main():\n    const c: C = C(1)\n    _ = c.get[i32]()\n",
    ),
    (
        "check/enum_method.hsy",
        "manual enum Light:\n    On\n    Off\n\n    method flipped(owned self) -> Light:\n        match self:\n            case Light.On:\n                return Light.Off\n            case Light.Off:\n                return Light.On\n\nmanual fn main():\n    const l: Light = Light.On\n    _ = l.flipped().flipped()\n",
    ),
    (
        "check/copy_ok.hsy",
        "manual struct S:\n    t: str\n\nmanual fn take(owned s: S):\n    pass\n\nmanual fn main():\n    const s: S = S(\"a\")\n    take(s.copy())\n    take(s)\n",
    ),
    (
        "check/copy_drop.hsy",
        "manual struct F:\n    fd: i32\n\n    method drop(&mut self):\n        pass\n\nmanual fn main():\n    const f: F = F(1)\n    _ = f.copy()\n",
    ),
    (
        "check/drop_called.hsy",
        "manual struct F:\n    fd: i32\n\n    method drop(&mut self):\n        pass\n\nmanual fn main():\n    mut f: F = F(1)\n    f.drop()\n",
    ),
    (
        "check/refs_ok.hsy",
        "manual fn read(s: &str) -> i32:\n    return 1\n\nmanual fn grow(v: &mut vector[i32]):\n    v.push(1)\n\nmanual fn pass_on(v: &mut vector[i32]):\n    grow(v)\n\nmanual fn main():\n    mut v: vector[i32] = []\n    grow(&mut v)\n    pass_on(&mut v)\n    const s: str = \"x\"\n    _ = read(&s) + read(\"lit\") + read(f\"{s}!\")\n",
    ),
    (
        "check/ref_missing.hsy",
        "manual fn read(s: &str) -> i32:\n    return 1\n\nmanual fn main():\n    const s: str = \"x\"\n    _ = read(s)\n",
    ),
    (
        "check/ref_needs_mut.hsy",
        "manual fn grow(v: &mut vector[i32]):\n    v.push(1)\n\nmanual fn main():\n    mut v: vector[i32] = []\n    grow(&v)\n",
    ),
    (
        "check/ref_mut_const.hsy",
        "manual fn grow(v: &mut vector[i32]):\n    v.push(1)\n\nmanual fn main():\n    const v: vector[i32] = []\n    grow(&mut v)\n",
    ),
    (
        "check/ref_temp_mut.hsy",
        "manual fn grow(v: &mut vector[i32]):\n    v.push(1)\n\nmanual fn make() -> vector[i32]:\n    return []\n\nmanual fn main():\n    grow(&mut make())\n",
    ),
    (
        "check/ref_pass_on_weaker.hsy",
        "manual fn grow(v: &mut vector[i32]):\n    v.push(1)\n\nmanual fn look(v: &vector[i32]):\n    grow(v)\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/ref_wrong_type.hsy",
        "manual fn read(s: &str) -> i32:\n    return 1\n\nmanual fn main():\n    const n: i32 = 1\n    _ = read(&n)\n",
    ),
    (
        "check/conflict.hsy",
        "manual fn both(a: &mut vector[i32], b: &vector[i32]):\n    pass\n\nmanual fn main():\n    mut v: vector[i32] = []\n    both(&mut v, &v)\n",
    ),
    (
        "check/conflict_move.hsy",
        "manual fn both(a: &str, owned b: str):\n    pass\n\nmanual fn main():\n    const s: str = \"a\"\n    both(&s, s)\n",
    ),
    (
        "check/conflict_receiver.hsy",
        "manual struct C:\n    n: i32\n\n    method add(&mut self, other: &C):\n        self.n += other.n\n\nmanual fn main():\n    mut c: C = C(1)\n    c.add(&c)\n",
    ),
    (
        "check/vector_methods.hsy",
        "manual fn main():\n    mut v: vector[i32] = []\n    v.push(1)\n    v.insert(0, 2)\n    const last: Optional[i32] = v.pop()\n    _ = last\n    _ = v.remove(0)\n    v.swap(0, 0)\n    v.clear()\n    _ = len(v)\n    const w: vector[i32] = v.take()\n    _ = w\n",
    ),
    ("check/vector_method_const.hsy", "manual fn main():\n    const v: vector[i32] = []\n    v.push(1)\n"),
    ("check/vector_method_arity.hsy", "manual fn main():\n    mut v: vector[i32] = []\n    v.push()\n"),
    ("check/vector_method_type.hsy", "manual fn main():\n    mut v: vector[i32] = []\n    v.push(\"a\")\n"),
    ("check/vector_no_method.hsy", "manual fn main():\n    mut v: vector[i32] = []\n    v.fly()\n"),
    (
        "check/int_methods.hsy",
        "manual fn main():\n    const a: u32 = 1\n    const b: u32 = a.wrapping_add(2)\n    _ = b.hash()\n    _ = (a ^ 3).wrapping_mul(5)\n    _ = 'c'.hash()\n",
    ),
    (
        "check/str_methods.hsy",
        "manual fn main():\n    mut s: str = \"abc\"\n    _ = s.byte(0)\n    _ = \"x\".byte(0)\n    _ = \"x\".to_c()\n    const t: str = s.take()\n    _ = t\n",
    ),
    ("check/str_take_literal.hsy", "manual fn main():\n    _ = \"x\".take()\n"),
    ("check/extension.hsy", "manual fn main():\n    const s: str = \"a,b\"\n    _ = s.starts_with(\"a\")\n"),
    (
        "check/builtins_ok.hsy",
        "from io import print\n\nmanual fn main():\n    const s: str = \"abc\"\n    const v: vector[i32] = vector[i32]()\n    print(f\"{len(s)} {byte_len(s)} {len(v)}\")\n    print(s, end=\"\")\n    print(\"x\", end=f\"{s}\\n\")\n    const n: size = size_of[i64]() + align_of[u16]()\n    _ = n\n    if len(v) > 9:\n        panic(\"too many\")\n",
    ),
    ("check/print_two.hsy", "from io import print\n\nmanual fn main():\n    print(\"a\", \"b\")\n"),
    ("check/print_none.hsy", "from io import print\n\nmanual fn main():\n    print()\n"),
    ("check/print_named.hsy", "from io import print\n\nmanual fn main():\n    print(\"a\", sep=\" \")\n"),
    (
        "check/print_end_twice.hsy",
        "from io import print\n\nmanual fn main():\n    print(\"a\", end=\"\", end=\"\")\n",
    ),
    ("check/print_number.hsy", "from io import print\n\nmanual fn main():\n    print(3)\n"),
    ("check/io_print.hsy", "import io\n\nmanual fn main():\n    io.print(\"a\")\n"),
    ("check/len_number.hsy", "manual fn main():\n    _ = len(3)\n"),
    ("check/len_two.hsy", "manual fn main():\n    _ = len(\"a\", \"b\")\n"),
    (
        "check/len_temp.hsy",
        "manual fn make() -> vector[i32]:\n    return []\n\nmanual fn main():\n    _ = len(make())\n",
    ),
    ("check/panic_number.hsy", "manual fn main():\n    panic(1)\n"),
    (
        "check/panic_returns.hsy",
        "manual fn f(n: i32) -> i32:\n    if n > 0:\n        return n\n    panic(\"negative\")\n\nmanual fn main():\n    _ = f(1)\n",
    ),
    (
        "check/panic_shadowed.hsy",
        "manual fn panic(text: &str):\n    pass\n\nmanual fn f() -> i32:\n    panic(\"x\")\n\nmanual fn main():\n    _ = f()\n",
    ),
    ("check/size_of_vector.hsy", "manual fn main():\n    _ = size_of[vector[i32]]()\n"),
    (
        "check/format_bad.hsy",
        "manual struct H:\n    f: ptr[u8]\n\nmanual fn show(owned h: H) -> str:\n    return f\"{h}\"\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/conversions.hsy",
        "manual fn main():\n    const a: i64 = 300\n    const b: u8 = u8(a)\n    const c: f32 = f32(b)\n    const d: char = char(65)\n    const e: u32 = u32(d)\n    const g: i8 = i8(-3)\n    _ = c\n    _ = e\n    _ = g\n",
    ),
    ("check/convert_bool.hsy", "manual fn main():\n    _ = i32(True)\n"),
    ("check/convert_two.hsy", "manual fn main():\n    _ = i32(1, 2)\n"),
    ("check/convert_surrogate.hsy", "manual fn main():\n    _ = char(0xD800)\n"),
    ("check/convert_base.hsy", "manual fn main():\n    _ = i32(3, base=16)\n"),
    ("check/convert_literal.hsy", "manual fn main():\n    _ = u8(300)\n"),
    (
        "check/format_ok.hsy",
        "manual struct P:\n    x: i32\n\nmanual enum E:\n    A(n: i32)\n\nmanual fn show(owned p: P, owned e: E) -> str:\n    const t: (i32, bool) = (1, True)\n    const o: Optional[str] = None\n    return f\"{p} {e} {t} {o} {1.5}\"\n\nmanual fn main():\n    pass\n",
    ),
];

/// The type checker's third step: `managed` functions.
const CHECK_FIXTURES_3: &[(&str, &str)] = &[
    (
        "check/m_infer.hsy",
        "from io import print\n\nmanaged fn main():\n    x = 1\n    y = x + 2\n    name = \"a\"\n    items = [1, 2, 3]\n    print(f\"{x} {y} {name} {len(items)}\")\n",
    ),
    (
        "check/m_widen.hsy",
        "managed fn main():\n    total = 0\n    mut big: i64 = 5\n    total = total + big\n    total += 1\n    _ = total\n",
    ),
    ("check/m_widen_literal.hsy", "managed fn main():\n    n = 1\n    n = 10000000000\n    _ = n\n"),
    ("check/m_widen_float.hsy", "managed fn main():\n    n = 1\n    n = 2.5\n    _ = n\n"),
    ("check/m_widen_none.hsy", "managed fn main():\n    mut n: u64 = 1\n    m = 1\n    m = n\n    _ = m\n"),
    (
        "check/m_no_type_holds.hsy",
        "managed fn main():\n    mut a: u64 = 1\n    mut b: i64 = 2\n    _ = a + b\n",
    ),
    (
        "check/m_pair_widen.hsy",
        "managed fn main():\n    mut a: i32 = 1\n    mut b: i64 = 2\n    mut c: u8 = 3\n    d = a + b\n    e = c * a\n    f = a + 1.5\n    _ = d\n    _ = e\n    _ = f\n",
    ),
    (
        "check/m_coerce_warn.hsy",
        "managed fn half(n: i32) -> i32:\n    return n // 2\n\nmanaged fn main():\n    mut big: i64 = 7\n    _ = half(big)\n    mut small: u8 = 1\n    _ = half(small)\n",
    ),
    (
        "check/m_coerce_size.hsy",
        "managed fn take(n: i64) -> i64:\n    return n\n\nmanaged fn main():\n    v = [1, 2]\n    _ = take(len(v))\n",
    ),
    (
        "check/m_big_literal.hsy",
        "managed fn main():\n    n = 3000000000\n    m = -3000000000\n    _ = n\n    _ = m\n",
    ),
    (
        "check/m_list_vector.hsy",
        "managed fn main():\n    v = [1, 2]\n    v.push(3)\n    mut a: array[i32, 2] = [1, 2]\n    _ = a\n",
    ),
    (
        "check/m_copies.hsy",
        "managed fn keep(owned s: str) -> str:\n    return s\n\nmanaged fn main():\n    s = \"a\"\n    t = keep(s)\n    u = keep(s)\n    _ = t\n    _ = u\n",
    ),
    (
        "check/m_copy_sees.hsy",
        "managed struct Box:\n    items: vector[i32]\n\nmanaged fn main():\n    v = [1]\n    b = Box(v)\n    v.push(2)\n    _ = b\n",
    ),
    (
        "check/m_loop_copy.hsy",
        "managed fn keep(owned s: str) -> str:\n    return s\n\nmanaged fn main():\n    s = \"a\"\n    for i in range(3):\n        _ = keep(s)\n",
    ),
    (
        "check/m_part_copy.hsy",
        "managed struct P:\n    name: str\n\nmanaged fn keep(owned s: str) -> str:\n    return s\n\nmanaged fn main():\n    p = P(\"a\")\n    _ = keep(p.name)\n",
    ),
    (
        "check/m_drop_moved.hsy",
        "managed struct F:\n    fd: i32\n\n    method drop(self):\n        pass\n\nmanaged fn take(owned f: F):\n    pass\n\nmanaged fn main():\n    f = F(1)\n    take(f)\n    take(f)\n",
    ),
    (
        "check/m_modes.hsy",
        "from io import print\n\nmanaged fn show(v: vector[i32]) -> i32:\n    return len(v)\n\nmanaged fn grow(v: vector[i32]):\n    v.push(1)\n\nmanaged fn keep(v: vector[i32]) -> vector[i32]:\n    return v\n\nmanaged fn main():\n    v = [1]\n    grow(v)\n    n = show(v)\n    w = keep(v)\n    print(f\"{n} {len(w)}\")\n",
    ),
    (
        "check/m_kept.hsy",
        "managed struct Holder:\n    items: vector[i32]\n\nmanaged fn hold(v: vector[i32]) -> Holder:\n    return Holder(v)\n\nmanaged fn main():\n    v = [1]\n    h = hold(v)\n    v.push(2)\n    _ = h\n",
    ),
    (
        "check/m_chain_modes.hsy",
        "managed fn inner(v: vector[i32]):\n    v.push(1)\n\nmanaged fn outer(v: vector[i32]):\n    inner(v)\n\nmanaged fn main():\n    v = [1]\n    outer(v)\n",
    ),
    (
        "check/m_methods.hsy",
        "managed struct Counter:\n    n: i32\n\n    method get(self) -> i32:\n        return self.n\n\n    method bump(self):\n        self.n += 1\n\nmanaged fn main():\n    c = Counter(0)\n    c.bump()\n    _ = c.get()\n",
    ),
    (
        "check/m_conflict.hsy",
        "managed fn both(a: vector[i32], b: vector[i32]):\n    a.push(len(b))\n\nmanaged fn main():\n    v = [1]\n    both(v, v)\n",
    ),
    (
        "check/m_manual_calls_managed.hsy",
        "managed fn helper() -> i32:\n    return 1\n\nmanual fn main():\n    _ = helper()\n",
    ),
    ("check/m_sys.hsy", "from io import sys_read, stdin\n\nmanaged fn main():\n    _ = sys_read(stdin, 3)\n"),
    ("check/m_assign_const.hsy", "comptime LIMIT: i32 = 3\n\nmanaged fn main():\n    LIMIT = 4\n"),
    (
        "check/m_tuple.hsy",
        "managed fn pair() -> (i32, str):\n    return (1, \"a\")\n\nmanaged fn main():\n    a, b = pair()\n    _ = a\n    _ = b\n",
    ),
    ("check/m_tuple_decl.hsy", "managed fn main():\n    const (a, b) = (1, 2)\n    _ = a + b\n"),
    ("check/m_unused.hsy", "managed fn main():\n    x = 1\n    y = 2\n    _ = y\n"),
    (
        "check/m_param_mutable.hsy",
        "managed fn f(n: i32) -> i32:\n    n += 1\n    return n\n\nmanaged fn main():\n    _ = f(1)\n",
    ),
    ("check/m_const_typed.hsy", "managed fn main():\n    const n: i32 = 1\n    n = 2\n"),
    (
        "check/m_probe_error.hsy",
        "managed fn f(v: vector[i32]) -> i32:\n    v.push(1)\n    return v.nothing\n\nmanaged fn main():\n    _ = f([1])\n",
    ),
    ("check/m_redeclare_prelude.hsy", "managed fn main():\n    len = 3\n    _ = len\n"),
    (
        "check/m_string_ops.hsy",
        "from io import print\n\nmanaged fn greet(name: str) -> str:\n    return \"hi \" + name\n\nmanaged fn main():\n    n = \"bob\"\n    print(greet(n))\n    print(greet(\"x\"))\n",
    ),
    (
        "check/m_while_widen.hsy",
        "managed fn main():\n    i = 0\n    mut big: i64 = 3\n    while i < big:\n        i += 1\n",
    ),
    (
        "check/m_optional.hsy",
        "managed fn find(v: vector[i32]) -> Optional[i32]:\n    if len(v) > 0:\n        return v[0]\n    return None\n\nmanaged fn main():\n    r = find([1])\n    if r is not None:\n        _ = r + 1\n",
    ),
    (
        "check/m_enum.hsy",
        "managed enum Color:\n    Red\n    Green\n\nmanaged fn name(c: Color) -> str:\n    match c:\n        case Color.Red:\n            return \"red\"\n        case Color.Green:\n            return \"green\"\n\nmanaged fn main():\n    _ = name(Color.Red)\n",
    ),
    (
        "check/m_return_widen.hsy",
        "managed fn f() -> i64:\n    n = 1\n    return n\n\nmanaged fn main():\n    _ = f()\n",
    ),
];

/// The type checker's fourth step: errors and loops over vectors.
const CHECK_FIXTURES_4: &[(&str, &str)] = &[
    (
        "check/e_ok.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f(n: i32) -> i32 raises Oops:\n    if n < 0:\n        raise Oops(n)\n    return n\n\nmanual fn g(n: i32) -> i32 raises Oops | Bad:\n    if n == 0:\n        raise Bad.Empty\n    return check f(n)\n\nmanual fn main():\n    try:\n        _ = check g(1)\n    except Oops as e:\n        _ = e.code\n    except Bad.Empty:\n        pass\n    except Bad.Wrong(at):\n        _ = at\n",
    ),
    (
        "check/e_unchecked.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    f()\n",
    ),
    ("check/e_check_plain.hsy", "manual fn f():\n    pass\n\nmanual fn main():\n    check f()\n"),
    ("check/e_check_value.hsy", "manual fn main():\n    _ = check 3\n"),
    (
        "check/e_undeclared.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn g():\n    check f()\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/e_raise_undeclared.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn g():\n    raise Oops(1)\n\nmanual fn main():\n    pass\n",
    ),
    ("check/e_raise_int.hsy", "manual fn g():\n    raise 3\n\nmanual fn main():\n    pass\n"),
    ("check/e_try_nothing.hsy", "manual fn main():\n    try:\n        pass\n    except e:\n        pass\n"),
    (
        "check/e_uncaught.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops | Bad:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Oops as e:\n        pass\n",
    ),
    (
        "check/e_never_raised.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Bad as e:\n        pass\n",
    ),
    (
        "check/e_twice.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Oops as e:\n        pass\n    except Oops as d:\n        pass\n",
    ),
    (
        "check/e_all_one.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except e:\n        _ = e.code\n",
    ),
    (
        "check/e_all_several.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops | Bad:\n    pass\n\nmanual fn g() raises Oops | Bad:\n    try:\n        check f()\n    except e:\n        raise e\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/e_all_type_name.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Oops:\n        pass\n",
    ),
    (
        "check/e_all_caught.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Oops as e:\n        pass\n    except rest:\n        pass\n",
    ),
    (
        "check/e_variants_cover.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Bad:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Bad.Empty:\n        pass\n    except Bad.Wrong(at):\n        _ = at\n    except Bad as b:\n        pass\n",
    ),
    (
        "check/e_variant_partial.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Bad:\n    pass\n\nmanual fn main():\n    try:\n        check f()\n    except Bad.Empty:\n        pass\n",
    ),
    (
        "check/e_copy_errors.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops | Bad:\n    pass\n\nmanual fn g() raises Oops | Bad:\n    try:\n        check f()\n    except e:\n        const d: Oops = e.copy()\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/e_nested_check.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() -> i32 raises Oops:\n    return 1\n\nmanual fn g(n: i32) -> i32 raises Oops:\n    return n\n\nmanual fn h() -> i32 raises Oops:\n    return check g(check f())\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/e_try_moves.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f(owned s: str) raises Oops:\n    pass\n\nmanual fn main():\n    const s: str = \"a\"\n    try:\n        check f(s)\n    except Oops as e:\n        pass\n    _ = s\n",
    ),
    (
        "check/e_try_returns.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() -> i32 raises Oops:\n    return 1\n\nmanual fn g() -> i32:\n    try:\n        return check f()\n    except Oops as e:\n        return 0\n\nmanual fn main():\n    _ = g()\n",
    ),
    (
        "check/e_method_raises.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual struct P:\n    n: i32\n\n    method get(&self) -> i32 raises Oops:\n        return self.n\n\nmanual fn main():\n    const p: P = P(1)\n    _ = p.get()\n",
    ),
    (
        "check/m_implicit.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f(n: i32) -> i32 raises Oops:\n    return n\n\nmanaged fn g() -> i32:\n    return f(1)\n\nmanaged fn main():\n    try:\n        _ = g()\n    except Oops as e:\n        pass\n",
    ),
    (
        "check/m_implicit_uncaught.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f(n: i32) -> i32 raises Oops:\n    return n\n\nmanaged fn g() -> i32:\n    return f(1)\n\nmanual fn main():\n    _ = g()\n",
    ),
    (
        "check/m_raise_infer.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanaged fn g(n: i32):\n    if n > 1:\n        raise Oops(n)\n\nmanaged fn main():\n    g(1)\n",
    ),
    (
        "check/m_check_explicit.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual enum Bad:\n    Empty\n    Wrong(at: i32)\n\nmanual fn f() raises Oops:\n    pass\n\nmanaged fn main():\n    check f()\n",
    ),
    (
        "check/l_ref.hsy",
        "manual fn total(v: &vector[i32]) -> i32:\n    mut t: i32 = 0\n    for x in v:\n        t += x\n    for y in &v:\n        t += y\n    return t\n\nmanual fn main():\n    mut v: vector[i32] = [1, 2]\n    for x in &v:\n        _ = x\n    for x in &mut v:\n        x += 1\n    _ = total(&v)\n    for x in v:\n        _ = x\n",
    ),
    (
        "check/l_ref_mut_param.hsy",
        "manual fn bump(v: &mut vector[i32]):\n    for x in v:\n        x += 1\n\nmanual fn main():\n    mut v: vector[i32] = [1]\n    bump(&mut v)\n",
    ),
    (
        "check/e_handler_returns.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual fn f() raises Oops:\n    pass\n\nmanual fn take(owned s: str):\n    pass\n\nmanual fn main():\n    const s: str = \"a\"\n    try:\n        check f()\n    except Oops as e:\n        take(s)\n        return\n    take(s)\n",
    ),
    (
        "check/l_strings.hsy",
        "manual fn main():\n    const words: vector[str] = [\"a\", \"b\"]\n    for w in &words:\n        _ = w\n    for w in [\"c\", \"d\"]:\n        _ = w\n",
    ),
    (
        "check/l_change.hsy",
        "manual fn main():\n    mut v: vector[i32] = [1]\n    for x in &v:\n        v.push(x)\n",
    ),
    (
        "check/l_change_mut.hsy",
        "manual fn main():\n    mut v: vector[i32] = [1]\n    for x in &mut v:\n        v.clear()\n",
    ),
    (
        "check/l_mut_const.hsy",
        "manual fn main():\n    const v: vector[i32] = [1]\n    for x in &mut v:\n        x += 1\n",
    ),
    ("check/l_not_vector.hsy", "manual fn main():\n    const n: i32 = 3\n    for x in &n:\n        _ = x\n"),
    (
        "check/l_owned_not_vector.hsy",
        "manual fn main():\n    const s: str = \"ab\"\n    for x in s:\n        _ = x\n",
    ),
    (
        "check/l_moved.hsy",
        "manual fn main():\n    const v: vector[str] = [\"a\"]\n    for x in v:\n        _ = x\n    _ = v\n",
    ),
    (
        "check/l_temp.hsy",
        "manual fn make() -> vector[i32]:\n    return [1]\n\nmanual fn main():\n    for x in make():\n        _ = x\n    for y in &make():\n        _ = y\n",
    ),
    (
        "check/l_field.hsy",
        "manual struct Bag:\n    items: vector[i32]\n\nmanual fn main():\n    mut b: Bag = Bag([1])\n    for x in &b.items:\n        _ = x\n    for x in &mut b.items:\n        x = 0\n",
    ),
    (
        "check/m_loops.hsy",
        "from io import print\n\nmanaged fn main():\n    v = [1, 2, 3]\n    total = 0\n    for x in v:\n        total += x\n    for x in v:\n        x += 1\n    words = [\"a\"]\n    for w in words:\n        print(w)\n    print(f\"{total}\")\n",
    ),
    ("check/m_loop_change.hsy", "managed fn main():\n    v = [1, 2]\n    for x in v:\n        v.push(x)\n"),
    (
        "check/m_loop_change_mut.hsy",
        "managed fn main():\n    v = [1, 2]\n    for x in v:\n        x += 1\n        v.push(x)\n",
    ),
    (
        "check/m_loop_param.hsy",
        "managed fn bump(v: vector[i32]):\n    for x in v:\n        x += 1\n\nmanaged fn main():\n    v = [1]\n    bump(v)\n",
    ),
];

/// The type checker's fifth step: generic functions, structs and enums.
const CHECK_FIXTURES_5: &[(&str, &str)] = &[
    (
        "check/g_ok.hsy",
        "manual fn larger[T: Order](owned a: T, owned b: T) -> T:\n    if a > b:\n        return a\n    return b\n\nmanual fn total[T: Add](owned a: T, owned b: T) -> T:\n    return a + b\n\nmanual fn first[T](owned items: vector[T]) -> Optional[T]:\n    mut v: vector[T] = items\n    return v.pop()\n\nmanual fn main():\n    _ = larger(1, 2)\n    _ = larger[i64](3, 4)\n    _ = larger(\"a\", \"b\")\n    _ = total(1.5, 2.0)\n    const v: vector[i32] = [1, 2]\n    const n: Optional[i32] = first(v)\n    _ = n\n",
    ),
    (
        "check/g_list_probe.hsy",
        "manual fn first[T](owned items: vector[T]) -> Optional[T]:\n    mut v: vector[T] = items\n    return v.pop()\n\nmanual fn main():\n    _ = first([1, 2])\n",
    ),
    (
        "check/g_cannot_infer.hsy",
        "manual fn none[T]() -> Optional[T]:\n    return None\n\nmanual fn main():\n    _ = none()\n",
    ),
    (
        "check/g_default.hsy",
        "manual fn none[T = i32]() -> Optional[T]:\n    return None\n\nmanual fn main():\n    const x: Optional[i32] = none()\n    _ = x\n",
    ),
    (
        "check/g_bound_unmet.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn larger[T: Order](owned a: T, owned b: T) -> T:\n    if a > b:\n        return a\n    return b\n\nmanual fn main():\n    _ = larger(P(1), P(2))\n",
    ),
    (
        "check/g_type_arg_count.hsy",
        "manual fn id[T](owned x: T) -> T:\n    return x\n\nmanual fn main():\n    _ = id[i32, i64](1)\n",
    ),
    (
        "check/g_no_bound.hsy",
        "manual fn bigger[T](owned a: T, owned b: T) -> bool:\n    return a > b\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/g_no_bound_add.hsy",
        "manual fn sum[T](owned a: T, owned b: T) -> T:\n    return a + b\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/g_no_bound_shift.hsy",
        "manual fn shift[T: Order](owned a: T) -> T:\n    return a << 1\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/g_mismatch.hsy",
        "manual fn same[T](owned a: T, owned b: T) -> bool:\n    return True\n\nmanual fn main():\n    _ = same(1, \"a\")\n",
    ),
    (
        "check/g_trait_method.hsy",
        "trait Shape:\n    method area(&self) -> f64\n\nmanual struct Square(Shape):\n    side: f64\n\n    method area(&self) -> f64:\n        return self.side * self.side\n\nmanual fn twice[T: Shape](s: &T) -> f64:\n    return s.area() * 2.0\n\nmanual fn main():\n    const sq: Square = Square(2.0)\n    _ = twice(&sq)\n",
    ),
    (
        "check/g_trait_missing.hsy",
        "trait Shape:\n    method area(&self) -> f64\n\nmanual fn twice[T: Shape](s: &T) -> f64:\n    return s.perimeter()\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/g_trait_arity.hsy",
        "trait Shape:\n    method area(&self) -> f64\n\nmanual fn twice[T: Shape](s: &T) -> f64:\n    return s.area(1)\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/g_unused_once.hsy",
        "manual fn id[T](owned x: T) -> T:\n    const unused: i32 = 1\n    return x\n\nmanual fn main():\n    _ = id(1)\n    _ = id(\"a\")\n",
    ),
    (
        "check/g_struct.hsy",
        "manual struct Pair[T]:\n    a: T\n    b: T\n\n    method swapped(&self) -> Pair[T]:\n        return Pair(self.b.copy(), self.a.copy())\n\n    method make(owned x: T) -> Pair[T]:\n        return Pair(x.copy(), x)\n\nmanual fn main():\n    const p: Pair[i32] = Pair(1, 2)\n    const q: Pair[str] = Pair[str](\"a\", \"b\")\n    _ = p.swapped().a\n    _ = q.swapped()\n    const r: Pair[i64] = Pair.make(3)\n    const s: Pair[f64] = Pair.make(1.5)\n    _ = r\n    _ = s\n    const t: Pair[i32] = Pair(a=1, b=2)\n    _ = t.a + p.b\n",
    ),
    (
        "check/g_struct_infer_fail.hsy",
        "manual struct Box[T]:\n    v: Optional[T]\n\nmanual fn main():\n    _ = Box(None)\n",
    ),
    (
        "check/g_struct_type_count.hsy",
        "manual struct Box[T]:\n    v: T\n\nmanual fn main():\n    _ = Box[i32, str](1)\n",
    ),
    (
        "check/g_struct_mismatch.hsy",
        "manual struct Pair[T]:\n    a: T\n    b: T\n\nmanual fn main():\n    _ = Pair(1, \"a\")\n",
    ),
    (
        "check/g_struct_method_fails.hsy",
        "manual struct Box[T]:\n    v: T\n\n    method plus(&self) -> T:\n        return self.v + 1\n\nmanual fn main():\n    const b: Box[i32] = Box(1)\n    _ = b.plus()\n    const s: Box[str] = Box(\"a\")\n    _ = s.plus()\n",
    ),
    (
        "check/g_method_unused_local.hsy",
        "manual struct Box[T]:\n    v: T\n\n    method get(&self) -> i32:\n        const unused: i32 = 1\n        return 2 / 1\n\nmanual fn main():\n    const b: Box[i32] = Box(1)\n    _ = b.get()\n",
    ),
    (
        "check/g_probe_moves.hsy",
        "manual fn id[T](owned x: T) -> T:\n    return x\n\nmanual fn take(owned s: str) -> str:\n    return s\n\nmanual fn main():\n    const s: str = \"a\"\n    _ = id(take(s))\n",
    ),
    (
        "check/g_probe_borrow.hsy",
        "manual fn look[T](x: &T) -> bool:\n    return True\n\nmanual fn pick[T](x: &T, owned y: T) -> T:\n    return y\n\nmanual fn main():\n    const s: str = \"a\"\n    _ = look(&s)\n    _ = pick(&s, \"b\")\n    _ = pick(&s, 1)\n",
    ),
    (
        "check/g_struct_unused_method.hsy",
        "manual struct Box[T]:\n    v: T\n\n    method broken(&self) -> T:\n        return self.v + 1\n\nmanual fn main():\n    const s: Box[str] = Box(\"a\")\n    _ = s.v\n",
    ),
    (
        "check/g_static_infer_fail.hsy",
        "manual struct Box[T]:\n    v: Optional[T]\n\n    method empty() -> Box[T]:\n        return Box(None)\n\nmanual fn main():\n    _ = Box.empty()\n",
    ),
    (
        "check/g_static_hint.hsy",
        "manual struct Box[T]:\n    v: Optional[T]\n\n    method empty() -> Box[T]:\n        return Box(None)\n\nmanual fn main():\n    const b: Box[i32] = Box.empty()\n    _ = b\n",
    ),
    (
        "check/g_static_unknown.hsy",
        "manual struct Box[T]:\n    v: T\n\nmanual fn main():\n    _ = Box.nothing(1)\n",
    ),
    (
        "check/g_enum.hsy",
        "manual enum Either[L, R]:\n    Left(value: L)\n    Right(value: R)\n\nmanual fn describe(e: &Either[i32, str]) -> i32:\n    match e:\n        case Either.Left(n):\n            return n\n        case Either.Right(_):\n            return 0\n\nmanual fn main():\n    const a: Either[i32, str] = Either.Left(1)\n    const b: Either[i32, str] = Either.Right(\"x\")\n    _ = describe(&a) + describe(&b)\n",
    ),
    (
        "check/g_enum_infer_fail.hsy",
        "manual enum Maybe[T]:\n    Some(value: T)\n    Nothing\n\nmanual fn main():\n    _ = Maybe.Nothing\n",
    ),
    (
        "check/g_enum_infer.hsy",
        "manual enum Maybe[T]:\n    Some(value: T)\n    Nothing\n\nmanual fn main():\n    const m: Maybe[i32] = Maybe.Nothing\n    _ = m\n    _ = Maybe.Some(1.5)\n",
    ),
    (
        "check/g_enum_no_variant.hsy",
        "manual enum Maybe[T]:\n    Some(value: T)\n\nmanual fn main():\n    _ = Maybe.Other(1)\n",
    ),
    (
        "check/g_nested.hsy",
        "manual fn id[T](owned x: T) -> T:\n    return x\n\nmanual fn twice[T](owned x: T) -> (T, T):\n    return (id(x.copy()), id(x))\n\nmanual fn main():\n    _ = twice(1)\n    _ = twice(\"a\")\n",
    ),
    (
        "check/g_ref_param.hsy",
        "manual fn count[T](v: &vector[T]) -> size:\n    return len(v)\n\nmanual fn main():\n    const v: vector[str] = [\"a\"]\n    _ = count(&v)\n",
    ),
    (
        "check/g_managed.hsy",
        "managed fn larger[T: Order](owned a: T, owned b: T) -> T:\n    if a > b:\n        return a\n    return b\n\nmanaged fn main():\n    x = larger(1, 2)\n    y = larger(\"a\", \"b\")\n    _ = x\n    _ = y\n",
    ),
    (
        "check/g_instance_raise.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual fn fail() raises Oops:\n    pass\n\nmanual struct Box[T]:\n    v: T\n\n    method run(&self):\n        check fail()\n\nmanual fn main():\n    const b: Box[i32] = Box(1)\n    b.run()\n",
    ),
    (
        "check/g_struct_generic_fn.hsy",
        "manual struct Box[T]:\n    v: T\n\nmanual fn unbox[T](owned b: Box[T]) -> T:\n    return b.v.copy()\n\nmanual fn main():\n    _ = unbox(Box(1))\n    _ = unbox(Box(\"a\"))\n",
    ),
];

/// The type checker's sixth step: operators of structs, conversions, casts, formats, module
/// constants, pointers, variadic calls and generic methods.
const CHECK_FIXTURES_6: &[(&str, &str)] = &[
    (
        "check/o_ops.hsy",
        "manual struct Table(Index, IndexSet, Contains, Len, Slice):\n    keys: vector[str]\n    values: vector[i32]\n\n    method index(&self, key: &str) -> ptr[i32]:\n        return ptr(&self.values[0])\n\n    method set_index(&mut self, owned key: str, owned value: i32):\n        self.keys.push(key)\n        self.values.push(value)\n\n    method contains(&self, key: &str) -> bool:\n        return True\n\n    method len(&self) -> size:\n        return len(self.keys)\n\n    method slice(&self, start: size, end: size) -> Table:\n        return Table([], [])\n\nmanual fn main():\n    mut t: Table = Table([], [])\n    t[\"a\"] = 1\n    t[\"a\"] += 2\n    const k: str = \"a\"\n    _ = t[k] + t[\"a\"]\n    _ = len(t)\n    _ = \"a\" in t\n    _ = \"b\" not in t\n    const part: Table = t[1:]\n    _ = part\n    _ = t[:2]\n",
    ),
    (
        "check/o_set_const.hsy",
        "manual struct Table(Index, IndexSet, Contains, Len, Slice):\n    keys: vector[str]\n    values: vector[i32]\n\n    method index(&self, key: &str) -> ptr[i32]:\n        return ptr(&self.values[0])\n\n    method set_index(&mut self, owned key: str, owned value: i32):\n        self.keys.push(key)\n        self.values.push(value)\n\n    method contains(&self, key: &str) -> bool:\n        return True\n\n    method len(&self) -> size:\n        return len(self.keys)\n\n    method slice(&self, start: size, end: size) -> Table:\n        return Table([], [])\n\nmanual fn main():\n    const t: Table = Table([], [])\n    t[\"a\"] = 1\n",
    ),
    (
        "check/o_index_assign_const.hsy",
        "manual struct Table(Index, IndexSet, Contains, Len, Slice):\n    keys: vector[str]\n    values: vector[i32]\n\n    method index(&self, key: &str) -> ptr[i32]:\n        return ptr(&self.values[0])\n\n    method set_index(&mut self, owned key: str, owned value: i32):\n        self.keys.push(key)\n        self.values.push(value)\n\n    method contains(&self, key: &str) -> bool:\n        return True\n\n    method len(&self) -> size:\n        return len(self.keys)\n\n    method slice(&self, start: size, end: size) -> Table:\n        return Table([], [])\n\nmanual fn main():\n    const t: Table = Table([], [])\n    t[\"a\"] += 1\n",
    ),
    (
        "check/o_index_move.hsy",
        "manual struct Names(Index):\n    items: vector[str]\n\n    method index(&self, at: &size) -> ptr[str]:\n        return ptr(&self.items[0])\n\nmanual fn main():\n    const n: Names = Names([\"a\"])\n    const s: str = n[0]\n    _ = s\n",
    ),
    ("check/o_in_int.hsy", "manual fn main():\n    _ = 1 in 3\n"),
    (
        "check/o_in_str.hsy",
        "manual fn main():\n    const s: str = \"abc\"\n    _ = \"b\" in s\n    const v: vector[i32] = [1]\n    _ = 1 in v\n",
    ),
    ("check/o_slice_int.hsy", "manual fn main():\n    const n: i32 = 3\n    _ = n[1:2]\n"),
    (
        "check/o_slice_str.hsy",
        "manual fn main():\n    const s: str = \"abcdef\"\n    _ = s[1:3]\n    _ = s[:2]\n    _ = s[2:]\n",
    ),
    (
        "check/o_len_struct_missing.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    const p: P = P(1)\n    _ = len(p)\n",
    ),
    (
        "check/s_static.hsy",
        "manual fn main():\n    const v: vector[u8] = [104, 105]\n    const s: Optional[str] = str.from_bytes(&v)\n    _ = s\n    _ = str.from_any_bytes(&v)\n    _ = str.from_c(\"x\".to_c())\n",
    ),
    (
        "check/s_from_bytes_bad.hsy",
        "manual fn main():\n    const v: vector[i32] = [1]\n    _ = str.from_bytes(&v)\n",
    ),
    ("check/s_static_unknown.hsy", "manual fn main():\n    _ = str.make(1)\n"),
    ("check/s_any_bytes_arity.hsy", "manual fn main():\n    _ = str.from_any_bytes()\n"),
    (
        "check/s_to_str.hsy",
        "manual struct H:\n    p: ptr[u8]\n\nmanual fn main():\n    const n: i32 = 3\n    _ = str(n) + str(1.5) + str(True)\n",
    ),
    (
        "check/s_to_str_bad.hsy",
        "manual struct H:\n    p: ptr[u8]\n\nmanual fn show(owned h: H) -> str:\n    return str(h)\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/p_parse.hsy",
        "manual struct Oops:\n    code: i32\n\nmanual fn read(s: &str) -> i64 raises ParseError:\n    const a: i64 = check i64(s)\n    const b: u8 = check u8(s, base=16)\n    return a + i64(b)\n\nmanual fn main():\n    try:\n        _ = check read(\"12\")\n    except ParseError as e:\n        pass\n",
    ),
    ("check/p_parse_unchecked.hsy", "manual fn main():\n    const s: str = \"12\"\n    _ = i64(s)\n"),
    (
        "check/p_parse_managed.hsy",
        "from io import print\n\nmanaged fn main():\n    s = \"12\"\n    try:\n        n = i64(s)\n        print(f\"{n}\")\n    except ParseError as e:\n        print(\"bad\")\n",
    ),
    ("check/p_base_int.hsy", "manual fn main():\n    _ = i64(3, base=16)\n"),
    ("check/p_parse_char.hsy", "manual fn main():\n    const s: str = \"a\"\n    _ = char(s)\n"),
    (
        "check/c_casts.hsy",
        "manual fn main():\n    const a: i64 = 300\n    const b: Optional[u8] = u8.checked(a)\n    const c: u8 = u8.truncate(a)\n    const m: i64 = -1\n    const d: u64 = u64.reinterpret(m)\n    const e: Optional[char] = char.checked(65)\n    _ = b\n    _ = c\n    _ = d\n    _ = e\n",
    ),
    ("check/c_cast_unknown.hsy", "manual fn main():\n    _ = u8.saturate(3)\n"),
    ("check/c_cast_arity.hsy", "manual fn main():\n    _ = u8.checked(3, 4)\n"),
    ("check/c_cast_char.hsy", "manual fn main():\n    _ = char.truncate(65)\n"),
    ("check/c_cast_size.hsy", "manual fn main():\n    const a: u64 = 1\n    _ = u32.reinterpret(a)\n"),
    ("check/c_cast_bool.hsy", "manual fn main():\n    _ = u8.checked(True)\n"),
    (
        "check/c_cast_generic.hsy",
        "manual fn shrink[T](owned x: i64) -> Optional[T]:\n    return T.checked(x)\n\nmanual fn main():\n    _ = shrink[u8](3)\n",
    ),
    ("check/f_int_on_str.hsy", "manual fn main():\n    const s: str = \"hi\"\n    _ = f\"{s:d}\"\n"),
    ("check/f_float_on_bool.hsy", "manual fn main():\n    _ = f\"{True:f}\"\n"),
    ("check/f_precision_int.hsy", "manual fn main():\n    const n: i32 = 3\n    _ = f\"{n:.2}\"\n"),
    ("check/f_plus_str.hsy", "manual fn main():\n    const s: str = \"hi\"\n    _ = f\"{s:+}\"\n"),
    ("check/f_comma_hex.hsy", "manual fn main():\n    const n: i32 = 3\n    _ = f\"{n:,x}\"\n"),
    ("check/f_bad_value.hsy", "manual fn main():\n    _ = f\"{nothing:>3}\"\n"),
    (
        "check/t_print_to.hsy",
        "from io import print, stderr\nimport io\n\nmanual fn main():\n    print(\"a\", to=stderr)\n    print(\"b\", to=io.stdout, end=\"\")\n",
    ),
    ("check/t_print_to_int.hsy", "from io import print\n\nmanual fn main():\n    print(\"a\", to=3)\n"),
    (
        "check/v_variadic.hsy",
        "extern fn printf(fmt: ptr[u8], ...) -> i32\n\nmanual fn main():\n    _ = printf(\"%d %f %s\\n\".to_c(), 3, 1.5, \"x\".to_c())\n    _ = printf(\"%p\\n\".to_c(), None)\n",
    ),
    (
        "check/v_variadic_str.hsy",
        "extern fn printf(fmt: ptr[u8], ...) -> i32\n\nmanual fn main():\n    _ = printf(\"%s\".to_c(), \"x\")\n",
    ),
    (
        "check/m_generic_method.hsy",
        "manual struct Shelf:\n    count: i32\n\n    method twice[T](&self, owned x: T) -> (T, T):\n        return (x.copy(), x)\n\n    method biggest[T: Order](owned a: T, owned b: T) -> T:\n        if a > b:\n            return a\n        return b\n\nmanual fn main():\n    const s: Shelf = Shelf(1)\n    _ = s.twice(3)\n    _ = s.twice(\"a\")\n    _ = Shelf.biggest(1.5, 2.5)\n",
    ),
    (
        "check/m_generic_method_bound.hsy",
        "manual struct P:\n    x: i32\n\nmanual struct Shelf:\n    count: i32\n\n    method biggest[T: Order](owned a: T, owned b: T) -> T:\n        if a > b:\n            return a\n        return b\n\nmanual fn main():\n    _ = Shelf.biggest(P(1), P(2))\n",
    ),
    (
        "check/m_generic_method_body.hsy",
        "manual struct Shelf:\n    count: i32\n\n    method sum[T](&self, owned a: T, owned b: T) -> T:\n        return a + b\n\nmanual fn main():\n    pass\n",
    ),
    (
        "check/m_generic_method_of_template.hsy",
        "manual struct Box[T]:\n    v: T\n\n    method pair[U](&self, owned u: U) -> (T, U):\n        return (self.v.copy(), u)\n\nmanual fn main():\n    const b: Box[i32] = Box(1)\n    _ = b.pair(\"a\")\n",
    ),
    (
        "check/m_generic_method_infer.hsy",
        "manual struct Shelf:\n    count: i32\n\n    method none[T](&self) -> Optional[T]:\n        return None\n\nmanual fn main():\n    const s: Shelf = Shelf(1)\n    _ = s.none()\n",
    ),
    (
        "check/g_globals.hsy",
        "from io import print, stdout\nimport io\n\nmanual fn show(f: &io.File):\n    pass\n\nmanual fn main():\n    show(&stdout)\n    show(&io.stderr)\n",
    ),
    (
        "check/g_global_managed_own.hsy",
        "comptime GREETING: str = \"hello\"\n\nmanaged fn main():\n    s = GREETING\n    t = s + \"!\"\n    _ = t\n",
    ),
    (
        "check/g_global_move.hsy",
        "import io\n\nmanual fn keep(owned f: io.File):\n    pass\n\nmanual fn main():\n    keep(io.stdout)\n",
    ),
    (
        "check/g_global_managed_copy.hsy",
        "import io\n\nmanaged fn keep(f: io.File):\n    pass\n\nmanaged fn main():\n    keep(io.stdout)\n",
    ),
    (
        "check/g_global_assign.hsy",
        "from io import stdout, stderr\n\nmanual fn main():\n    stdout = stderr\n",
    ),
    (
        "check/g_global_comptime_const.hsy",
        "comptime GREETING: str = \"hello\"\n\nmanual fn keep(owned s: str):\n    pass\n\nmanual fn main():\n    keep(GREETING)\n",
    ),
    ("check/g_global_field.hsy", "import io\n\nmanual fn main():\n    io.stdout.fd = 3\n"),
    (
        "check/x_ptr.hsy",
        "manual fn main():\n    mut n: i32 = 3\n    const p: ptr[i32] = ptr(&mut n)\n    p[0] = 4\n    const q: ptr[u8] = ptr[u8](p)\n    _ = q[0]\n    const k: i32 = 1\n    _ = ptr(&mut k)\n",
    ),
    ("check/x_ptr_not_place.hsy", "manual fn main():\n    _ = ptr(3)\n"),
    ("check/x_ptr_managed.hsy", "managed fn main():\n    n = 3\n    _ = ptr(&n)\n"),
    ("check/x_ptr_cast_bad.hsy", "manual fn main():\n    _ = ptr[u8](3)\n"),
    (
        "check/x_ptr_read_managed.hsy",
        "manual fn address(x: &i32) -> ptr[i32]:\n    return ptr(x)\n\nmanaged fn main():\n    n = 3\n    p = address(n)\n    _ = p[0]\n",
    ),
];

/// The type checker's seventh step: `comptime` constants, `comptime if` and `comptime assert` in
/// bodies.
const CHECK_FIXTURES_7: &[(&str, &str)] = &[
    (
        "check/f_formats.hsy",
        "manual fn main():\n    const x: f64 = 3.14159\n    const n: i64 = 1234567\n    const s: str = \"hi\"\n    _ = f\"{x:>8.2f} {n:,} {n:08d} {n:x} {s:<5} {x:+.1e} {n:,d}\"\n",
    ),
    (
        "check/k_const.hsy",
        "manual fn main():\n    comptime LIMIT: i32 = 4\n    comptime ON: bool = LIMIT > 2\n    const n: i32 = LIMIT * 2\n    if ON:\n        _ = n\n",
    ),
    ("check/k_const_unused.hsy", "manual fn main():\n    comptime LIMIT: i32 = 4\n"),
    ("check/k_const_type.hsy", "manual fn main():\n    comptime LIMIT = 4\n"),
    ("check/k_const_fits.hsy", "manual fn main():\n    comptime SMALL: u8 = 300\n"),
    (
        "check/k_const_struct.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime ORIGIN: P = 1\n",
    ),
    (
        "check/k_const_enum.hsy",
        "manual enum Mode:\n    Fast\n    Safe\n\nmanual fn main():\n    comptime MODE: Mode = Mode.Safe\n    const m: Mode = MODE\n    _ = m\n",
    ),
    (
        "check/k_const_not_compile.hsy",
        "manual fn main():\n    const n: i32 = 3\n    comptime LIMIT: i32 = n + 1\n",
    ),
    (
        "check/k_const_lent.hsy",
        "manual enum Mode:\n    Fast\n    Safe\n\nmanual fn flip(m: &mut Mode):\n    m = Mode.Fast\n\nmanual fn main():\n    comptime MODE: Mode = Mode.Safe\n    flip(&mut MODE)\n",
    ),
    (
        "check/k_assert.hsy",
        "manual fn main():\n    comptime LIMIT: i32 = 4\n    comptime assert(LIMIT > 2, \"too small\")\n    comptime assert(LIMIT < 2, \"too big\")\n",
    ),
    ("check/k_assert_plain.hsy", "manual fn main():\n    comptime assert(1 > 2)\n"),
    ("check/k_assert_not_bool.hsy", "manual fn main():\n    comptime assert(3)\n"),
    (
        "check/k_if.hsy",
        "from io import print\n\nmanual fn main():\n    comptime if target.os == \"linux\":\n        print(\"linux\")\n    elif target.os == \"macos\":\n        print(\"mac\")\n    else:\n        print(\"other\")\n    comptime if False:\n        nothing_here()\n",
    ),
    (
        "check/k_if_returns.hsy",
        "manual fn f() -> i32:\n    comptime if True:\n        return 1\n    else:\n        return 2\n\nmanual fn g() -> i32:\n    comptime if False:\n        return 1\n\nmanual fn main():\n    _ = f()\n    _ = g()\n",
    ),
    ("check/k_if_not_bool.hsy", "manual fn main():\n    comptime if 3:\n        pass\n"),
    (
        "check/k_if_moves.hsy",
        "manual fn keep(owned s: str):\n    pass\n\nmanual fn main():\n    const s: str = \"a\"\n    comptime if True:\n        keep(s)\n    keep(s)\n",
    ),
    (
        "check/k_if_generic.hsy",
        "manual fn size_name[T]() -> str:\n    comptime if size_of[T]() == 8:\n        return \"eight\"\n    else:\n        return \"other\"\n\nmanual fn main():\n    _ = size_name[i64]()\n    _ = size_name[u8]()\n",
    ),
    (
        "check/k_if_loop.hsy",
        "manual fn main():\n    mut n: i32 = 0\n    while True:\n        comptime if True:\n            break\n        n += 1\n",
    ),
    (
        "check/k_shadow_const.hsy",
        "manual fn main():\n    comptime LIMIT: i32 = 4\n    if True:\n        const LIMIT: i32 = 1\n        comptime assert(LIMIT == 4)\n",
    ),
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

#[test]
fn names_match_rust() {
    let fixtures = NAMES_FIXTURES.iter().map(|(path, text)| (path.to_string(), *text)).collect::<Vec<_>>();
    differential("names", &fixtures, PARSER_PIECES, crate::typeck::names_dump::dump);
}

/// Batch 8: functions as values, lambdas, nested functions, comprehensions, `dict` and `set`
/// literals, `empty`.
const CHECK_FIXTURES_8: &[(&str, &str)] = &[
    (
        "check/d_dict.hsy",
        "from io import print\n\nmanaged fn main():\n    d = {\"a\": 1, \"b\": 2}\n    print(f\"{d[\"a\"]}\")\n",
    ),
    ("check/d_dict_mixed.hsy", "managed fn main():\n    d = {\"a\": 1, \"b\": \"x\"}\n"),
    ("check/d_dict_typed.hsy", "manual fn main():\n    const d: dict[str, i64] = {\"a\": 1}\n    _ = d\n"),
    ("check/d_empty.hsy", "managed fn main():\n    d = {}\n"),
    (
        "check/d_set.hsy",
        "from io import print\n\nmanaged fn main():\n    s = {1, 2, 3}\n    print(f\"{len(s)}\")\n",
    ),
    (
        "check/e_empty.hsy",
        "manual struct P:\n    x: i32\n    y: str\n\nmanual enum E:\n    A\n    B(n: i32)\n\nmanual fn main():\n    const n: i32 = empty[i32]()\n    const p: P = empty[P]()\n    const e: E = empty[E]()\n    const b: E = empty[E](\"B\")\n    _ = (n, p, e, b)\n",
    ),
    (
        "check/e_empty_generic.hsy",
        "manual fn start[T](owned x: T) -> T:\n    return empty[T]()\n\nmanual fn main():\n    _ = start(1)\n",
    ),
    (
        "check/e_empty_none.hsy",
        "manual enum E:\n    B(n: i32)\n\nmanual fn main():\n    const e: E = empty[E]()\n",
    ),
    ("check/e_empty_ptr.hsy", "manual fn main():\n    const p: ptr[i32] = empty[ptr[i32]]()\n"),
    (
        "check/l_borrow_pass.hsy",
        "from io import print\n\nmanual fn run(f: &fn()):\n    f()\n\nmanual fn outer(f: &fn()):\n    run(f)\n\nmanual fn hello():\n    print(\"hi\")\n\nmanual fn main():\n    outer(hello)\n",
    ),
    (
        "check/l_conflict_after.hsy",
        "from io import print\n\nmanual fn run(f: &fn(), v: &mut vector[i32]):\n    f()\n\nmanual fn main():\n    mut v: vector[i32] = []\n    run(lambda [&v] (): print(f\"{len(v)}\"), &mut v)\n",
    ),
    (
        "check/l_lambda.hsy",
        "manual fn main():\n    const f: fn(i32) -> i32 = lambda (x: i32) -> i32: x + 1\n    _ = f(2)\n",
    ),
    (
        "check/l_lambda_borrowed.hsy",
        "from io import print\n\nmanual fn each(v: &vector[i32], f: &fn(i32)):\n    for x in v:\n        f(x)\n\nmanual fn main():\n    mut total: vector[i32] = []\n    const v: vector[i32] = [1, 2]\n    each(&v, lambda [&mut total] (x: i32): total.push(x))\n    print(f\"{len(total)}\")\n",
    ),
    (
        "check/l_lambda_capture_mut.hsy",
        "manual fn each(v: &vector[i32], f: &fn(i32)):\n    for x in v:\n        f(x)\n\nmanual fn main():\n    const total: vector[i32] = []\n    const v: vector[i32] = [1, 2]\n    each(&v, lambda [&mut total] (x: i32): total.push(x))\n",
    ),
    (
        "check/l_lambda_capture_value.hsy",
        "from io import print\n\nmanual fn main():\n    const n: i32 = 1\n    const f: fn() = lambda [&n] (): print(f\"{n}\")\n",
    ),
    (
        "check/l_lambda_const.hsy",
        "manual fn main():\n    comptime N: i32 = 3\n    const f: fn() -> i32 = lambda () -> i32: N\n    _ = f()\n",
    ),
    (
        "check/l_lambda_default.hsy",
        "manual fn main():\n    const f: fn(i32) -> i32 = lambda (x: i32 = 1) -> i32: x\n",
    ),
    (
        "check/l_lambda_outside.hsy",
        "manual fn main():\n    const n: i32 = 1\n    const f: fn() -> i32 = lambda () -> i32: n\n",
    ),
    (
        "check/l_lambda_ref.hsy",
        "manual fn main():\n    const f: fn(&i32) -> &i32 = lambda (x: &i32) -> &i32: x\n",
    ),
    (
        "check/l_lambda_ret_type.hsy",
        "manual fn main():\n    const f: fn(i32) -> i32 = lambda (x: i32) -> i32: x > 1\n",
    ),
    (
        "check/l_lambda_twice.hsy",
        "from io import print\n\nmanual fn run(f: &fn()):\n    f()\n\nmanual fn main():\n    const n: i32 = 1\n    run(lambda [&n, &n] (): print(f\"{n)}\")\n",
    ),
    (
        "check/l_lambda_unknown.hsy",
        "from io import print\n\nmanual fn run(f: &fn()):\n    f()\n\nmanual fn main():\n    run(lambda [&nope] (): print(f\"{1)}\")\n",
    ),
    (
        "check/l_value.hsy",
        "manual fn twice(x: i32) -> i32:\n    return x * 2\n\nmanual fn apply(f: fn(i32) -> i32, x: i32) -> i32:\n    return f(x)\n\nmanual fn main():\n    const g: fn(i32) -> i32 = twice\n    _ = apply(g, 3)\n    _ = g(4)\n",
    ),
    (
        "check/l_value_args.hsy",
        "manual fn twice(x: i32) -> i32:\n    return x * 2\n\nmanual fn main():\n    const g: fn(i32) -> i32 = twice\n    _ = g(1, 2)\n",
    ),
    (
        "check/l_value_named.hsy",
        "manual fn twice(x: i32) -> i32:\n    return x * 2\n\nmanual fn main():\n    const g: fn(i32) -> i32 = twice\n    _ = g(x=1)\n",
    ),
    (
        "check/l_value_raises.hsy",
        "manual struct Bad:\n    code: i32\n\nmanual fn bad(x: i32) -> i32 raises Bad:\n    return x\n\nmanual fn main():\n    const g: fn(i32) -> i32 = bad\n    _ = g(1)\n",
    ),
    (
        "check/l_value_wrong.hsy",
        "manual fn twice(x: i32) -> i32:\n    return x * 2\n\nmanual fn main():\n    const g: fn(i32) -> bool = twice\n",
    ),
    (
        "check/n_nested.hsy",
        "manual fn main():\n    manual fn add(a: i32, b: i32) -> i32:\n        return a + b\n    _ = add(1, 2)\n",
    ),
    (
        "check/n_nested_capture.hsy",
        "from io import print\n\nmanual fn run(f: &fn()):\n    f()\n\nmanual fn main():\n    mut count: i32 = 0\n    manual fn bump[&mut count]():\n        count += 1\n    run(bump)\n    print(f\"{count}\")\n",
    ),
    ("check/n_nested_default.hsy", "manual fn main():\n    manual fn f(x: i32 = 1):\n        pass\n"),
    (
        "check/n_nested_noreturn.hsy",
        "manual fn main():\n    manual fn f(n: i32) -> i32:\n        if n > 1:\n            return 1\n    _ = f(1)\n",
    ),
    (
        "check/n_nested_outside.hsy",
        "manual fn main():\n    const n: i32 = 1\n    manual fn f() -> i32:\n        return n\n    _ = f()\n",
    ),
    (
        "check/n_nested_raises.hsy",
        "manual struct Bad:\n    code: i32\n\nmanual fn main():\n    manual fn f() raises Bad:\n        pass\n",
    ),
    (
        "check/n_nested_rec.hsy",
        "manual fn main():\n    manual fn fact(n: i32) -> i32:\n        if n <= 1:\n            return 1\n        return n * fact(n - 1)\n    _ = fact(5)\n",
    ),
    (
        "check/n_nested_unused.hsy",
        "manual fn main():\n    manual fn f() -> i32:\n        const x: i32 = 1\n        return 2\n    _ = f()\n",
    ),
    (
        "check/q_comp.hsy",
        "from io import print\n\nmanaged fn main():\n    v = [1, 2, 3]\n    w = [x * 2 for x in v if x > 1]\n    print(f\"{len(w)}\")\n",
    ),
    ("check/q_comp_bad.hsy", "managed fn main():\n    v = [1, 2]\n    w = [x + \"a\" for x in v]\n"),
    ("check/q_comp_filter.hsy", "managed fn main():\n    v = [1, 2]\n    w = [x for x in v if x]\n"),
    (
        "check/q_comp_manual.hsy",
        "manual fn main():\n    const v: vector[i32] = [1, 2, 3]\n    const w: vector[i32] = [x * 2 for x in v]\n",
    ),
    (
        "check/q_comp_tuple.hsy",
        "from io import print\n\nmanaged fn main():\n    v = [(1, \"a\"), (2, \"b\")]\n    w = [s for n, s in v if n > 1]\n    print(f\"{len(w)}\")\n",
    ),
];

/// Batch 9: heaps, `shared`, pointer arithmetic, volatile accesses, arenas.
const CHECK_FIXTURES_9: &[(&str, &str)] = &[
    (
        "check/a_arena.hsy",
        "import mem\n\nmanual struct P:\n    x: i32\n    name: str\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    const r: mem.Ref[P] = a.put(P(1, \"a\"))\n    a[r].x = 4\n    const words: mem.Ref[vector[str]] = a.put([\"a\"])\n    a[words].push(\"b\")\n    _ = (a[r].x, len(a[words]))\n",
    ),
    (
        "check/a_arena_const.hsy",
        "import mem\n\nmanual fn main():\n    const a: mem.Arena = mem.arena()\n    _ = a.put(1)\n",
    ),
    (
        "check/a_arena_index_type.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    _ = a[3]\n",
    ),
    (
        "check/a_arena_managed.hsy",
        "import mem\n\nmanaged fn main():\n    a = mem.arena()\n    r = a.put(1)\n",
    ),
    (
        "check/a_arena_moved.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    const s: str = \"x\"\n    _ = a.put(s)\n    _ = s\n",
    ),
    (
        "check/a_arena_position.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    const r: mem.Ref[i32] = a.put(1)\n    _ = a[r, \"x\"]\n",
    ),
    (
        "check/a_arena_put_args.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    _ = a.put()\n",
    ),
    (
        "check/a_arena_triple.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    const r: mem.Ref[i32] = a.put(1)\n    _ = a[r, 0, 1]\n",
    ),
    (
        "check/a_arena_write_const.hsy",
        "import mem\n\nmanual fn main():\n    mut a: mem.Arena = mem.arena()\n    const r: mem.Ref[i64] = a.put(i64(1))\n    const b: mem.Arena = a\n    b[r] = 2\n",
    ),
    (
        "check/h_alloc.hsy",
        "manual struct Node:\n    value: i32\n    next: Optional[heap[Node]]\n\nmanual fn main():\n    const box: heap[Node] = allocate(Node(1, None))\n    const n: i32 = box.value\n    const back: Node = deallocate(box)\n    _ = (n, back.value)\n",
    ),
    ("check/h_alloc_args.hsy", "manual fn main():\n    const b: heap[i32] = allocate(1, 2)\n"),
    (
        "check/h_alloc_used.hsy",
        "manual struct Node:\n    value: i32\n\nmanual fn main():\n    const box: heap[Node] = allocate(Node(1))\n    const back: Node = deallocate(box)\n    _ = box.value\n",
    ),
    ("check/h_alloc_wrong.hsy", "manual fn main():\n    const b: heap[i32] = allocate(\"a\")\n"),
    ("check/h_dealloc_value.hsy", "manual fn main():\n    const n: i32 = deallocate(3)\n"),
    (
        "check/h_heap_field_mut.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    mut box: heap[P] = allocate(P(1))\n    box.x = 3\n    _ = box.x\n",
    ),
    (
        "check/h_heap_field_write.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    const box: heap[P] = allocate(P(1))\n    box.x = 3\n",
    ),
    (
        "check/h_heap_lend.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn show(p: &P) -> i32:\n    return p.x\n\nmanual fn main():\n    const box: heap[P] = allocate(P(1))\n    _ = show(&box)\n",
    ),
    (
        "check/h_heap_move_part.hsy",
        "manual struct P:\n    name: str\n\nmanual fn main():\n    const box: heap[P] = allocate(P(\"a\"))\n    const s: str = box.name\n",
    ),
    (
        "check/h_heap_vector.hsy",
        "manual fn main():\n    mut box: heap[vector[i32]] = allocate([1, 2])\n    box.push(3)\n    _ = len(box)\n    _ = box[0]\n",
    ),
    (
        "check/h_managed_alloc_moved.hsy",
        "manual struct R(Drop):\n    n: i64\n\n    method drop(&mut self):\n        pass\n\nmanual struct Holder:\n    item: heap[R]\n\nmanaged fn main():\n    r = R(1)\n    h = Holder(r)\n    _ = r.n\n",
    ),
    (
        "check/h_managed_drop.hsy",
        "manual struct R(Drop):\n    n: i64\n\n    method drop(&mut self):\n        pass\n\nmanual struct Holder:\n    item: heap[R]\n\nmanaged fn take(r: R) -> i64:\n    return r.n\n\nmanaged fn main():\n    box = allocate(R(1))\n    _ = take(box)\n",
    ),
    (
        "check/h_managed_heap.hsy",
        "managed struct Node:\n    value: i64\n    next: Optional[heap[Node]]\n\nmanaged fn main():\n    tail = Node(2, None)\n    head = Node(1, tail)\n    nxt = head.next\n    if nxt is not None:\n        _ = nxt.value\n    head.next = Node(3, None)\n",
    ),
    (
        "check/h_managed_own.hsy",
        "manual struct R(Drop):\n    n: i64\n\n    method drop(&mut self):\n        pass\n\nmanaged fn keep(r: R) -> R:\n    return r\n\nmanaged fn main():\n    box = allocate(R(1))\n    kept = keep(box)\n",
    ),
    (
        "check/h_managed_read.hsy",
        "managed struct P:\n    x: i64\n\nmanaged struct Holder:\n    item: heap[P]\n\nmanaged fn take(p: P) -> i64:\n    return p.x\n\nmanaged fn main():\n    h = Holder(P(1))\n    _ = take(h.item)\n",
    ),
    (
        "check/h_probe.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn same[T](a: &T, owned b: T) -> bool:\n    return True\n\nmanual fn main():\n    const box: heap[P] = allocate(P(1))\n    _ = same(&box, P(2))\n",
    ),
    (
        "check/h_shared.hsy",
        "managed struct P:\n    x: i64\n\nmanaged fn bump(p: shared[P]):\n    p.x += 1\n\nmanaged fn main():\n    a = shared(P(1))\n    b = a\n    bump(a)\n    _ = b.x\n",
    ),
    (
        "check/h_shared_change.hsy",
        "managed struct P:\n    x: i64\n\nmanaged fn main():\n    a = shared(P(1))\n    b = a\n    a.x = 2\n    _ = b.x\n",
    ),
    ("check/h_shared_manual.hsy", "manual fn main():\n    const a: i32 = 1\n    _ = shared(a)\n"),
    (
        "check/p_arith.hsy",
        "manual fn main():\n    mut v: vector[i32] = [1, 2, 3]\n    const p: ptr[i32] = ptr(&mut v[0])\n    const q: ptr[i32] = p + 2\n    const d: offset = q - p\n    _ = (q - 1, d)\n",
    ),
    (
        "check/p_arith_bad.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    _ = p + 1.5\n",
    ),
    (
        "check/p_arith_mul.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    const q: ptr[i32] = ptr(&mut x)\n    _ = p + q\n",
    ),
    (
        "check/p_arith_scale.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    _ = p * 2\n",
    ),
    (
        "check/p_volatile.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    p.volatile_write(3)\n    const n: i32 = p.volatile_read()\n    _ = n\n",
    ),
    (
        "check/p_volatile_bad.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    p.volatile_write(\"a\")\n",
    ),
    (
        "check/p_volatile_other.hsy",
        "manual fn main():\n    mut x: i32 = 1\n    const p: ptr[i32] = ptr(&mut x)\n    _ = p.volatile_read(1)\n",
    ),
];

/// Batch 10: threads, channels, atomics, mutexes, scopes, `with`, `select`, `parallel for`.
const CHECK_FIXTURES_10: &[(&str, &str)] = &[
    (
        "check/q_parallel.hsy",
        "from thread import atomic\n\nmanual fn square_all(v: &mut vector[i32]):\n    parallel for x in &mut v:\n        x *= x\n\nmanaged fn main():\n    v = [1, 2, 3]\n    total = atomic(0)\n    parallel for x in v:\n        total.add(x)\n    hits = atomic(0)\n    parallel for i in range(0, 100, 3):\n        if i % 2 == 0:\n            continue\n        hits.add(1)\n    parallel for x in v:\n        x += 100\n    square_all(v)\n",
    ),
    ("check/q_parallel_break.hsy", "manual fn main():\n    parallel for i in range(3):\n        break\n"),
    (
        "check/q_parallel_inner_break.hsy",
        "manual fn main():\n    parallel for i in range(3):\n        for j in range(2):\n            break\n",
    ),
    (
        "check/q_parallel_lent.hsy",
        "manual fn main():\n    mut v: vector[i64] = [1]\n    parallel for x in &mut v:\n        v[0] = 2\n",
    ),
    (
        "check/q_parallel_push.hsy",
        "manual fn main():\n    mut v: vector[i64] = []\n    parallel for i in range(3):\n        v.push(1)\n",
    ),
    (
        "check/q_parallel_raise.hsy",
        "manual struct Bad:\n    n: i32\n\nmanual fn fail() raises Bad:\n    raise Bad(1)\n\nmanual fn main() raises Bad:\n    parallel for i in range(3):\n        check fail()\n",
    ),
    (
        "check/q_parallel_read.hsy",
        "manual fn main():\n    const scale: i64 = 3\n    const names: vector[str] = [\"a\"]\n    mut out: vector[i64] = [1, 2]\n    parallel for x in &mut out:\n        x *= scale + i64(len(names))\n",
    ),
    ("check/q_parallel_return.hsy", "manual fn main():\n    parallel for i in range(3):\n        return\n"),
    (
        "check/q_parallel_shared.hsy",
        "managed struct P:\n    x: i64\n\nmanaged fn main():\n    p = shared(P(1))\n    parallel for i in range(3):\n        _ = p.x\n",
    ),
    (
        "check/q_parallel_temp.hsy",
        "manual fn make() -> vector[i64]:\n    return [1]\n\nmanual fn main():\n    parallel for x in &make():\n        pass\n",
    ),
    (
        "check/q_parallel_value.hsy",
        "manual fn main():\n    const v: vector[i64] = [1]\n    parallel for x in v:\n        pass\n",
    ),
    (
        "check/q_parallel_write.hsy",
        "manual fn main():\n    mut total: i64 = 0\n    parallel for i in range(3):\n        total = 1\n",
    ),
    (
        "check/s_select.hsy",
        "import time\nfrom thread import channel\n\nmanaged fn main():\n    texts, words = channel[str]()\n    numbers, counts = channel[i64]()\n    select:\n        case w = words.receive():\n            _ = w\n        case n = counts.receive():\n            _ = n\n    select:\n        case words.receive():\n            pass\n        else:\n            pass\n    select:\n        case words.receive():\n            pass\n        case time.sleep(10, unit=time.Unit.Ms):\n            pass\n    _ = (texts, numbers)\n",
    ),
    (
        "check/s_select_moves.hsy",
        "from thread import channel\n\nmanual fn take(owned s: str):\n    pass\n\nmanual fn main():\n    const (tx, rx): (sender[str], receiver[str]) = channel[str]()\n    const s: str = \"a\"\n    select:\n        case rx.receive():\n            take(s)\n        else:\n            pass\n    take(s)\n",
    ),
    (
        "check/s_select_only_sleep.hsy",
        "import time\n\nmanaged fn main():\n    select:\n        case time.sleep(1):\n            pass\n",
    ),
    (
        "check/s_select_other.hsy",
        "managed fn main():\n    v = [1]\n    select:\n        case v.pop():\n            pass\n",
    ),
    (
        "check/s_select_returns.hsy",
        "from thread import channel\n\nmanual fn take(owned s: str):\n    pass\n\nmanual fn main():\n    const (tx, rx): (sender[str], receiver[str]) = channel[str]()\n    const s: str = \"a\"\n    select:\n        case rx.receive():\n            take(s)\n            return\n        else:\n            pass\n    take(s)\n    _ = tx\n",
    ),
    (
        "check/s_select_sleep_bad.hsy",
        "import time\nfrom thread import channel\n\nmanaged fn main():\n    tx, rx = channel[str]()\n    select:\n        case rx.receive():\n            pass\n        case time.sleep(1, 2, 3):\n            pass\n",
    ),
    (
        "check/s_select_sleep_else.hsy",
        "import time\nfrom thread import channel\n\nmanaged fn main():\n    tx, rx = channel[str]()\n    select:\n        case rx.receive():\n            pass\n        case time.sleep(1):\n            pass\n        else:\n            pass\n",
    ),
    (
        "check/s_select_sleep_name.hsy",
        "import time\nfrom thread import channel\n\nmanaged fn main():\n    tx, rx = channel[str]()\n    select:\n        case rx.receive():\n            pass\n        case t = time.sleep(1):\n            pass\n",
    ),
    (
        "check/s_select_struct.hsy",
        "manual struct Box:\n    n: i32\n\n    method receive(&self) -> Optional[i32]:\n        return None\n\nmanual fn main():\n    const b: Box = Box(1)\n    select:\n        case x = b.receive():\n            pass\n",
    ),
    (
        "check/s_select_two_sleeps.hsy",
        "import time\nfrom thread import channel\n\nmanaged fn main():\n    tx, rx = channel[str]()\n    select:\n        case rx.receive():\n            pass\n        case time.sleep(1):\n            pass\n        case time.sleep(2):\n            pass\n",
    ),
    (
        "check/t_atomic.hsy",
        "from thread import atomic\n\nmanual fn main():\n    const n: atomic[i64] = atomic(0)\n    n.add(2)\n    n.store(5)\n    _ = n.exchange(1)\n    _ = n.compare_exchange(1, 2)\n    _ = n.sub(1)\n    _ = n.load()\n",
    ),
    (
        "check/t_atomic_bool_add.hsy",
        "from thread import atomic\n\nmanual fn main():\n    const b: atomic[bool] = atomic(False)\n    b.add(True)\n",
    ),
    (
        "check/t_atomic_count.hsy",
        "from thread import atomic\n\nmanual fn main():\n    const n: atomic[i64] = atomic(0)\n    n.store()\n",
    ),
    ("check/t_atomic_str.hsy", "from thread import atomic\n\nmanual fn main():\n    _ = atomic(\"a\")\n"),
    ("check/t_atomic_temp.hsy", "from thread import atomic\n\nmanual fn main():\n    _ = atomic(0).load()\n"),
    (
        "check/t_channel.hsy",
        "from thread import channel\n\nmanual fn main():\n    const (tx, rx): (sender[str], receiver[str]) = channel[str]()\n    tx.send(\"a\")\n    const extra: sender[str] = tx.copy()\n    const got: Optional[str] = rx.receive()\n    _ = (extra, got)\n",
    ),
    (
        "check/t_channel_args.hsy",
        "from thread import channel\n\nmanual fn main():\n    const ends: (sender[i32], receiver[i32]) = channel[i32](3)\n",
    ),
    (
        "check/t_channel_bad.hsy",
        "from thread import channel\n\nmanual fn main():\n    const (tx, rx): (sender[str], receiver[str]) = channel[str]()\n    rx.send(\"a\")\n",
    ),
    (
        "check/t_channel_ref.hsy",
        "from thread import channel\n\nmanual fn main():\n    const ends: (sender[&i32], receiver[&i32]) = channel[&i32]()\n",
    ),
    (
        "check/t_channel_typed.hsy",
        "from thread import channel\n\nmanual fn main():\n    const ends: (sender[i32], receiver[i32]) = channel()\n    _ = ends\n",
    ),
    (
        "check/t_channel_untyped.hsy",
        "from thread import channel\n\nmanual fn main():\n    const ends = channel()\n",
    ),
    (
        "check/t_join_twice.hsy",
        "from thread import spawn\n\nmanual fn work() -> i64:\n    return 1\n\nmanual fn main():\n    const t: thread[i64] = spawn(work)\n    _ = t.join()\n    _ = t.join()\n",
    ),
    (
        "check/t_mutex.hsy",
        "from thread import mutex\n\nmanual fn main():\n    const m: mutex[vector[i32]] = mutex([1])\n    with m as v:\n        v.push(2)\n",
    ),
    (
        "check/t_mutex_args.hsy",
        "from thread import mutex\n\nmanual fn main():\n    const m: mutex[i32] = mutex()\n",
    ),
    (
        "check/t_mutex_temp.hsy",
        "from thread import mutex\n\nmanual fn main():\n    with mutex(1) as n:\n        n += 1\n",
    ),
    (
        "check/t_mutex_twice.hsy",
        "from thread import mutex\n\nmanual fn main():\n    const m: mutex[i32] = mutex(1)\n    with m as a:\n        with m as b:\n            b += 1\n",
    ),
    (
        "check/t_scope.hsy",
        "from thread import scope, atomic\n\nmanual fn add(values: &vector[i64], total: &atomic[i64]):\n    for v in values:\n        total.add(v)\n\nmanual fn main():\n    const values: vector[i64] = [1, 2, 3]\n    const total: atomic[i64] = atomic(0)\n    mut label: str = \"x\"\n    with scope() as s:\n        s.spawn(add, &values, &total)\n        s.spawn(add, &values, &total)\n        const t: thread[size] = s.spawn(lambda [&mut label] () -> size: len(label))\n        _ = t.join()\n",
    ),
    (
        "check/t_scope_args.hsy",
        "from thread import scope\n\nmanual fn main():\n    with scope(1) as s:\n        pass\n",
    ),
    (
        "check/t_scope_change_lent.hsy",
        "from thread import scope\n\nmanual fn read(v: &vector[i64]):\n    pass\n\nmanual fn main():\n    mut values: vector[i64] = []\n    with scope() as s:\n        s.spawn(read, &values)\n        values.push(3)\n",
    ),
    (
        "check/t_scope_inside.hsy",
        "from thread import scope\n\nmanual fn read(v: &vector[i64]):\n    pass\n\nmanual fn main():\n    with scope() as s:\n        const values: vector[i64] = []\n        s.spawn(read, &values)\n",
    ),
    (
        "check/t_scope_move_lent.hsy",
        "from thread import scope\n\nmanual fn read(v: &vector[i64]):\n    pass\n\nmanual fn main():\n    const values: vector[i64] = []\n    with scope() as s:\n        s.spawn(read, &values)\n        const taken: vector[i64] = values\n",
    ),
    (
        "check/t_scope_mut_twice.hsy",
        "from thread import scope\n\nmanual fn grow(v: &mut vector[i64]):\n    v.push(1)\n\nmanual fn main():\n    mut values: vector[i64] = []\n    with scope() as s:\n        s.spawn(grow, &mut values)\n        s.spawn(grow, &mut values)\n",
    ),
    (
        "check/t_scope_other.hsy",
        "from thread import scope\n\nmanual fn main():\n    with scope() as s:\n        s.run()\n",
    ),
    (
        "check/t_scope_outside.hsy",
        "from thread import scope\n\nmanual fn work():\n    pass\n\nmanual fn main():\n    scope().spawn(work)\n",
    ),
    (
        "check/t_scope_read_lent.hsy",
        "from thread import scope\n\nmanual fn grow(v: &mut vector[i64]):\n    v.push(1)\n\nmanual fn main():\n    mut values: vector[i64] = []\n    with scope() as s:\n        s.spawn(grow, &mut values)\n        _ = len(values)\n",
    ),
    (
        "check/t_scope_read_then_mut.hsy",
        "from thread import scope\n\nmanual fn read(v: &vector[i64]):\n    pass\n\nmanual fn grow(v: &mut vector[i64]):\n    v.push(1)\n\nmanual fn main():\n    mut values: vector[i64] = []\n    with scope() as s:\n        s.spawn(read, &values)\n        s.spawn(grow, &mut values)\n",
    ),
    (
        "check/t_send_wrong.hsy",
        "from thread import channel\n\nmanual fn main():\n    const (tx, rx): (sender[str], receiver[str]) = channel[str]()\n    tx.send(3)\n",
    ),
    (
        "check/t_spawn.hsy",
        "from thread import spawn\n\nmanual fn work(n: i64, owned s: str) -> i64:\n    return n + i64(len(s))\n\nmanual fn main():\n    const t: thread[i64] = spawn(work, 3, \"abc\")\n    const n: i64 = t.join()\n    _ = n\n",
    ),
    (
        "check/t_spawn_count.hsy",
        "from thread import spawn\n\nmanual fn work(n: i64) -> i64:\n    return n\n\nmanual fn main():\n    _ = spawn(work, 1, 2)\n",
    ),
    ("check/t_spawn_empty.hsy", "from thread import spawn\n\nmanual fn main():\n    _ = spawn()\n"),
    (
        "check/t_spawn_managed.hsy",
        "from thread import spawn\n\nmanaged fn work(v: vector[i32]) -> i64:\n    return len(v)\n\nmanaged fn main():\n    v = [1, 2]\n    t = spawn(work, v)\n    _ = t.join()\n",
    ),
    (
        "check/t_spawn_ref.hsy",
        "from thread import spawn\n\nmanual fn work(n: &i64) -> i64:\n    return n\n\nmanual fn main():\n    const x: i64 = 1\n    _ = spawn(work, &x)\n",
    ),
    (
        "check/t_spawn_shared.hsy",
        "from thread import spawn\n\nmanaged struct P:\n    x: i64\n\nmanaged fn work(p: shared[P]):\n    pass\n\nmanaged fn main():\n    p = shared(P(1))\n    _ = spawn(work, p)\n",
    ),
    ("check/t_spawn_value.hsy", "from thread import spawn\n\nmanual fn main():\n    _ = spawn(3)\n"),
    ("check/t_with_other.hsy", "manual fn main():\n    with 3 as n:\n        pass\n"),
];

/// Batch 11: `asm`, `SIMD` values, `target` properties, `doc`, caught errors matched.
const CHECK_FIXTURES_11: &[(&str, &str)] = &[
    (
        "check/a_asm.hsy",
        "manual fn main():\n    mut sum: u64 = 1\n    const b: u64 = 2\n    mut lo: u32 = 0\n    asm(inout(\"rax\") sum, in(\"rcx\") b, out(\"edx\") lo, clobber(\"rbx\")):\n        \"nop\"\n    _ = (sum, lo)\n",
    ),
    (
        "check/a_asm_const.hsy",
        "manual fn main():\n    const lo: u32 = 0\n    asm(out(\"eax\") lo):\n        \"rdtsc\"\n",
    ),
    ("check/a_asm_managed.hsy", "managed fn main():\n    x = 1\n    asm(in(\"rax\") x):\n        \"nop\"\n"),
    (
        "check/a_asm_narrow.hsy",
        "manual struct P:\n    n: Optional[u64]\n    x: u64\n\nmanual fn main():\n    mut p: P = P(3, 0)\n    if p.n is not None:\n        asm(out(\"rax\") p.x):\n            \"nop\"\n        _ = p.n + 1\n",
    ),
    (
        "check/a_asm_str.hsy",
        "manual fn main():\n    const s: str = \"a\"\n    asm(in(\"rax\") s):\n        \"nop\"\n",
    ),
    ("check/a_asm_temp.hsy", "manual fn main():\n    asm(out(\"eax\") 3):\n        \"nop\"\n"),
    (
        "check/d_doc.hsy",
        "# A point in the plane.\nmanual struct P:\n    x: i32\n\n# Which way.\nmanual enum Way:\n    Up\n    Down\n\nmanual fn main():\n    const a: str = doc(P)\n    const b: str = doc(Way)\n    const c: str = doc(i32)\n    _ = (a, b, c)\n",
    ),
    ("check/d_doc_unknown.hsy", "manual fn main():\n    _ = doc(Nope)\n"),
    ("check/d_doc_value.hsy", "manual fn main():\n    _ = doc(3)\n"),
    (
        "check/m_errors.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual struct Denied:\n    user: str\n\nmanual enum Disk:\n    Full\n    Gone\n\nmanual fn open(n: i32) -> i32 raises NotFound | Denied | Disk:\n    if n == 1:\n        raise NotFound(path=\"/etc\")\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case NotFound as f:\n                _ = f.path\n            case Denied | Disk:\n                pass\n",
    ),
    (
        "check/m_errors_after_all.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual fn open(n: i32) -> i32 raises NotFound:\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case _:\n                pass\n            case NotFound:\n                pass\n",
    ),
    (
        "check/m_errors_bind_or.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual struct Denied:\n    user: str\n\nmanual fn open(n: i32) -> i32 raises NotFound | Denied:\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case NotFound as f | Denied:\n                pass\n",
    ),
    (
        "check/m_errors_literal.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual struct Denied:\n    user: str\n\nmanual fn open(n: i32) -> i32 raises NotFound | Denied:\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case 3:\n                pass\n",
    ),
    (
        "check/m_errors_missing.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual struct Denied:\n    user: str\n\nmanual fn open(n: i32) -> i32 raises NotFound | Denied:\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case NotFound:\n                pass\n",
    ),
    (
        "check/m_errors_unknown.hsy",
        "manual struct NotFound:\n    path: str\n\nmanual struct Denied:\n    user: str\n\nmanual fn open(n: i32) -> i32 raises NotFound | Denied:\n    return n\n\nmanual fn main():\n    try:\n        _ = check open(1)\n    except e:\n        match e:\n            case Other:\n                pass\n            case _:\n                pass\n",
    ),
    (
        "check/t_target.hsy",
        "manual fn main():\n    const os: str = target.os\n    const debug: bool = target.debug\n    _ = (os, debug, target.arch)\n",
    ),
    ("check/t_target_type.hsy", "manual fn main():\n    const n: i32 = target.os\n"),
    ("check/t_target_unknown.hsy", "manual fn main():\n    _ = target.colour\n"),
    (
        "check/v_simd.hsy",
        "manual fn main():\n    const a: SIMD[f32, 4] = SIMD[f32, 4](1.0, 2.0, 3.0, 4.0)\n    const twos: SIMD[f32, 4] = SIMD[f32, 4](2.0)\n    mut sum: SIMD[f32, 4] = a + twos\n    sum[0] = 10.0\n    _ = sum[3]\n",
    ),
    ("check/v_simd_lanes.hsy", "manual fn main():\n    const a: SIMD[f32, 4] = SIMD[f32, 4](1.0, 2.0)\n"),
    (
        "check/v_simd_mod.hsy",
        "manual fn main():\n    const a: SIMD[f32, 2] = SIMD[f32, 2](1.0)\n    _ = a % a\n",
    ),
    ("check/v_simd_type.hsy", "manual fn main():\n    const a: SIMD[i32, 2] = SIMD[i32, 2](\"a\", \"b\")\n"),
];

/// Batch 12: `comptime for` over fields and cases.
const CHECK_FIXTURES_12: &[(&str, &str)] = &[
    (
        "check/r_body_error.hsy",
        "manual struct P:\n    x: i32\n    y: str\n\nmanual fn main():\n    const p: P = P(1, \"a\")\n    comptime for f in fields(P):\n        const n: i32 = field(p, f)\n",
    ),
    (
        "check/r_case_wrong.hsy",
        "manual enum E:\n    A(n: i32)\n\nmanual fn main():\n    comptime for f in fields(E, \"B\"):\n        pass\n",
    ),
    (
        "check/r_comptime_if.hsy",
        "manual struct P:\n    x: i32\n    y: str\n\nmanual fn main():\n    const p: P = P(1, \"a\")\n    comptime for f in fields(P):\n        comptime if f.name == \"x\":\n            const n: i32 = field(p, f)\n        else:\n            const s: str = field(p, f)\n",
    ),
    (
        "check/r_decorator_bad.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        _ = f.decorator(3)\n",
    ),
    (
        "check/r_decorator_text.hsy",
        "manual struct P:\n    @short(\"x\")\n    x: i32\n    y: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        comptime if f.decorator(\"short\") == \"x\":\n            const s: str = 3\n",
    ),
    (
        "check/r_empty_struct.hsy",
        "manual enum E:\n    A\n    B(n: i32)\n\nmanual fn none() -> str:\n    comptime for f in fields(E, \"A\"):\n        return f.name\n\nmanual fn main():\n    _ = none()\n",
    ),
    (
        "check/r_field_fields.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        comptime for g in fields(f):\n            pass\n",
    ),
    (
        "check/r_fields.hsy",
        "# A point.\nmanual struct P:\n    # Across\n    @short(\"x\")\n    x: i64 = 1\n    y: str\n\nmanual fn main():\n    mut out: str = \"\"\n    const p: P = P(y=\"a\")\n    comptime for f in fields(P):\n        out += f\"{f.name}:{f.doc}:{f.has_default}:{f.decorator(\"short\")}:{field(p, f)};\"\n    _ = out\n",
    ),
    (
        "check/r_not_enum.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime for v in variants(P):\n        pass\n",
    ),
    ("check/r_not_struct.hsy", "manual fn main():\n    comptime for f in fields(i32):\n        pass\n"),
    (
        "check/r_private.hsy",
        "from mem import Arena\n\nmanual fn main():\n    comptime for f in fields(Arena):\n        pass\n",
    ),
    (
        "check/r_returns.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn first() -> str:\n    comptime for f in fields(P):\n        return f.name\n\nmanual fn main():\n    _ = first()\n",
    ),
    (
        "check/r_two_misuses.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        _ = f.kind\n        _ = f.size\n",
    ),
    (
        "check/r_unknown_prop.hsy",
        "manual struct P:\n    x: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        _ = f.kind\n",
    ),
    (
        "check/r_unused_each.hsy",
        "manual struct P:\n    x: i32\n    y: i32\n\nmanual fn main():\n    comptime for f in fields(P):\n        const unused: i32 = 1\n",
    ),
    (
        "check/r_variant_default.hsy",
        "manual enum E:\n    A\n    B\n\nmanual fn main():\n    comptime for v in variants(E):\n        _ = v.has_default\n",
    ),
    (
        "check/r_variants.hsy",
        "manual enum Shape:\n    # Round\n    Circle(r: f64 = 1.0)\n    Square(side: f64)\n    Dot\n\nmanual fn pick(wanted: &str) -> Optional[Shape]:\n    comptime for v in variants(Shape):\n        if wanted == v.name:\n            mut made: Shape = empty[Shape](v)\n            comptime for f in fields(v):\n                _ = f\"{f.name} {f.has_default} {field(made, f)}\"\n            return made\n    return None\n\nmanual fn main():\n    _ = pick(\"Circle\")\n",
    ),
    ("check/r_wrong_source.hsy", "manual fn main():\n    comptime for f in range(3):\n        pass\n"),
];

/// Batch 13: files placed in the program: `embed`, `embed_bytes`, `source`, `file_name`, `line`.
const CHECK_FIXTURES_13: &[(&str, &str)] = &[
    (
        "check/e_bytes_type.hsy",
        "manual fn main():\n    const text: str = embed_bytes(\"e_bytes_type.hsy\")\n",
    ),
    ("check/e_line_args.hsy", "manual fn main():\n    const at: i64 = line(3)\n"),
    ("check/e_line_type.hsy", "manual fn main():\n    const at: str = line()\n"),
    ("check/e_missing.hsy", "manual fn main():\n    const text: str = embed(\"nowhere/none.txt\")\n"),
    ("check/e_no_path.hsy", "manual fn main():\n    const text: str = embed()\n"),
    (
        "check/e_not_literal.hsy",
        "manual fn main():\n    const path: str = \"e_self.hsy\"\n    const text: str = embed(path)\n",
    ),
    ("check/e_program_files.hsy", "manual fn main():\n    _ = program_files()\n"),
    ("check/e_program_source.hsy", "manual fn main():\n    const all: str = program_source()\n"),
    (
        "check/e_self.hsy",
        "manual fn main():\n    const text: str = embed(\"e_self.hsy\")\n    const bytes: vector[u8] = embed_bytes(\"e_self.hsy\")\n    const here: str = source()\n    const name: str = file_name()\n    const at: i64 = line()\n    _ = (text, bytes, here, name, at)\n",
    ),
    (
        "check/e_shadowed.hsy",
        "manual fn line() -> str:\n    return \"mine\"\n\nmanual fn main():\n    const s: str = line()\n",
    ),
];

/// Batch 14: `comptime fn` calls in code, types computed by a `comptime fn`, compile-time value parameters, type families as type arguments.
const CHECK_FIXTURES_14: &[(&str, &str)] = &[
    ("check/c_call.hsy", "comptime fn fact(n: i64) -> i64:\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\n\ncomptime fn greet(name: str) -> str:\n    return \"hi \" + name\n\nmanual fn main():\n    const n: i64 = fact(5)\n    const s: str = greet(\"a\")\n    _ = (n, s)\n"),
    ("check/c_call_fails.hsy", "comptime fn bad(n: i64) -> i64:\n    return n / 0\n\nmanual fn main():\n    const n: i64 = bad(1)\n"),
    ("check/c_call_mismatch.hsy", "comptime fn fact(n: i64) -> i64:\n    return n\n\nmanual fn main():\n    const s: str = fact(5)\n"),
    ("check/c_call_type.hsy", "comptime fn pick(T: type) -> type:\n    return T\n\nmanaged fn main():\n    x = pick(i32)\n"),
    ("check/c_call_values.hsy", "manual enum Side:\n    Left\n    Right\n\ncomptime fn pick(n: i64) -> Side:\n    if n > 1:\n        return Side.Right\n    return Side.Left\n\ncomptime fn big(n: i64) -> i64:\n    return n * 1000000000000\n\ncomptime fn nothing(n: i64) -> Optional[i64]:\n    return None\n\nmanual fn main():\n    const s: Side = pick(3)\n    const n: i64 = big(20)\n    const o: Optional[i64] = nothing(1)\n    _ = (s, n, o)\n"),
    ("check/c_call_variant_wrong.hsy", "manual enum Side:\n    Left\n    Right\n\ncomptime fn pick(n: i64) -> Side:\n    return Side.Left\n\nmanual fn main():\n    const s: i32 = pick(3)\n"),
    ("check/c_computed.hsy", "comptime fn wider(T: type) -> type:\n    if T == i8 or T == i16:\n        return i32\n    return i64\n\nmanual fn grow[T](owned x: T) -> wider(T):\n    comptime if wider(T) == i32:\n        return i32(x)\n    else:\n        return i64(x)\n\nmanual fn first[T](v: &vector[T]) -> Optional[item(vector[T])]:\n    if len(v) == 0:\n        return None\n    return v[0].copy()\n\nmanual fn main():\n    const a: i32 = grow(i8(3))\n    const b: i64 = grow(5)\n    const v: vector[str] = [\"x\"]\n    const f: Optional[str] = first(&v)\n    _ = (a, b, f)\n"),
    ("check/c_computed_body.hsy", "comptime fn same(T: type) -> type:\n    return T\n\nmanual fn keep[T](owned x: T) -> same(T):\n    const unused: i32 = 1\n    return x\n\nmanual fn main():\n    const a: i32 = keep(3)\n"),
    ("check/c_computed_wrong.hsy", "comptime fn wider(T: type) -> type:\n    return i64\n\nmanual fn grow[T](owned x: T) -> wider(T):\n    return i64(x)\n\nmanual fn main():\n    const a: i32 = grow(i8(3))\n"),
    ("check/f_family.hsy", "manual fn make[R]() -> i32:\n    comptime if R == dict:\n        const x: R = 1\n        return x\n    else:\n        return 0\n\nmanaged fn main():\n    n = make[dict]()\n"),
    ("check/f_family_ok.hsy", "manual fn make[R]() -> i32:\n    comptime if R == dict:\n        return 1\n    else:\n        return 0\n\nmanaged fn main():\n    n = make[vector]()\n    m = make[dict]()\n"),
    ("check/r_range_named.hsy", "manual fn main():\n    for i in range(stop=3):\n        pass\n"),
    ("check/v_param_assert.hsy", "manual fn small[N: size]() -> i32:\n    comptime assert(N < 3, \"too big\")\n    return 1\n\nmanual fn main():\n    _ = small[5]()\n"),
    ("check/v_param_comptime.hsy", "manual fn pick[N: size]() -> i32:\n    comptime if N > 2:\n        return 1\n    else:\n        return 2\n\nmanual fn main():\n    _ = (pick[1](), pick[5]())\n"),
    ("check/v_param_infer.hsy", "manual fn make[N: size]() -> i32:\n    return 1\n\nmanual fn main():\n    const x: i32 = make()\n"),
    ("check/v_param_items.hsy", "manual fn zeros[N: size]() -> array[i64, N]:\n    mut out: array[i64, N] = [0, 0]\n    return out\n\nmanual fn main():\n    const z: array[i64, 2] = zeros[2]()\n"),
    ("check/v_param_not_int.hsy", "comptime NAME: str = \"a\"\n\nmanual fn small[N: u8]() -> i32:\n    return 1\n\nmanual fn main():\n    const x: i32 = small[NAME]()\n"),
    ("check/v_param_range.hsy", "manual fn small[N: u8]() -> i32:\n    return 1\n\nmanual fn main():\n    const x: i32 = small[300]()\n"),
    ("check/v_param_unknown.hsy", "manual fn small[N: u8]() -> i32:\n    return 1\n\nmanual fn main():\n    const x: i32 = small[NOPE]()\n"),
    ("check/v_param_value.hsy", "manual fn small[N: size]() -> u8:\n    const b: u8 = N\n    return b\n\nmanual fn main():\n    _ = small[300]()\n"),
    ("check/v_param_wrong_len.hsy", "manual fn zeros[N: size]() -> array[i32, N]:\n    mut out: array[i32, N] = [0, 0, 0]\n    return out\n\nmanual fn main():\n    const z: array[i32, 4] = zeros[4]()\n"),
    ("check/v_params.hsy", "comptime BUFFER: size = 3\n\nmanual fn zeros[N: size]() -> array[i32, N]:\n    mut out: array[i32, N] = [0, 0, 0]\n    return out\n\nmanual fn filled[N: size](value: i32) -> vector[i32]:\n    mut out: vector[i32] = []\n    for _i in range(N):\n        out.push(value)\n    return out\n\nmanual fn total[N: size](values: &array[i64, N]) -> i64:\n    mut sum: i64 = 0\n    for i in range(N):\n        sum += values[i]\n    return sum\n\nmanual fn main():\n    const z: array[i32, BUFFER] = zeros[BUFFER]()\n    const four: vector[i32] = filled[4](7)\n    const a: array[i64, 4] = [1, 2, 3, 4]\n    _ = (z, four, total(&a))\n"),
];

#[test]
fn checker_matches_rust() {
    let fixtures = CHECK_FIXTURES
        .iter()
        .chain(CHECK_FIXTURES_2)
        .chain(CHECK_FIXTURES_3)
        .chain(CHECK_FIXTURES_4)
        .chain(CHECK_FIXTURES_5)
        .chain(CHECK_FIXTURES_6)
        .chain(CHECK_FIXTURES_7)
        .chain(CHECK_FIXTURES_8)
        .chain(CHECK_FIXTURES_9)
        .chain(CHECK_FIXTURES_10)
        .chain(CHECK_FIXTURES_11)
        .chain(CHECK_FIXTURES_12)
        .chain(CHECK_FIXTURES_13)
        .chain(CHECK_FIXTURES_14)
        .map(|(path, text)| (path.to_string(), *text))
        .collect::<Vec<_>>();
    partial_differential("check", &[], &fixtures, PARSER_PIECES, crate::typeck::check_dump::dump, None);
}

/// Every fixture of the checker's steps, by its path.
fn check_fixtures() -> Vec<(String, &'static str)> {
    CHECK_FIXTURES
        .iter()
        .chain(CHECK_FIXTURES_2)
        .chain(CHECK_FIXTURES_3)
        .chain(CHECK_FIXTURES_4)
        .chain(CHECK_FIXTURES_5)
        .chain(CHECK_FIXTURES_6)
        .chain(CHECK_FIXTURES_7)
        .chain(CHECK_FIXTURES_8)
        .chain(CHECK_FIXTURES_9)
        .chain(CHECK_FIXTURES_10)
        .chain(CHECK_FIXTURES_11)
        .chain(CHECK_FIXTURES_12)
        .chain(CHECK_FIXTURES_13)
        .chain(CHECK_FIXTURES_14)
        .map(|(path, text)| (path.to_string(), *text))
        .collect()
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
    partial_differential(bin, &[], edge_cases, pieces, rust, None);
}

/// As `differential`, for a stage ported in part: an output starting with `skip` marks a file
/// the selfhost does not handle yet, which is counted apart. Every edge case must be compared.
/// The binary gets `args` before each file.
fn partial_differential(
    bin: &str,
    args: &[&str],
    edge_cases: &[(String, &str)],
    pieces: &[&str],
    rust: fn(&Path) -> String,
    skip: Option<&str>,
) {
    let binary = build_selfhost(bin);
    let scratch =
        std::env::temp_dir().join(format!("hsy-selfhost-{bin}{}-{}", args.concat(), std::process::id()));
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
    let (mut compared, mut skipped) = (0, 0);
    for (i, (name, path)) in cases.iter().enumerate() {
        if fs::read_to_string(path).is_err() {
            continue;
        }
        let output = Command::new(&binary).args(args).arg(path).output().expect("selfhost binary runs");
        let actual = normalize(&String::from_utf8_lossy(&output.stdout));
        if let Some(prefix) = skip
            && output.status.success()
            && actual.starts_with(prefix)
        {
            if i < edge_cases.len() {
                failures.push(format!("{name}: selfhost {bin} skips an edge case: {}", actual.trim_end()));
            }
            skipped += 1;
            continue;
        }
        compared += 1;
        let expected = normalize(&rust(path));
        if !output.status.success() {
            failures
                .push(format!("{name}: selfhost {bin} stopped\n{}", String::from_utf8_lossy(&output.stderr)));
        } else if let Some(diff) = first_difference(&expected, &actual) {
            failures.push(format!("{name}: {diff}"));
        }
    }
    if std::env::var("HSY_KEEP").is_err() {
        let _ = fs::remove_dir_all(&scratch);
    }
    if skip.is_some() {
        eprintln!("`{bin}`: {compared} files compared, {skipped} not handled yet");
    }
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
/// or whose second is (`L:C float text`, a token). Both sides go through it: a name such as
/// `float` can start a line too.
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

/// The checked program, as code generation reads it, in the format of `selfhost/src/checked.hsy`.
fn rust_lower_dump(path: &Path) -> String {
    crate::typeck::check_dump::checked(path, parse_dump::checked)
}

fn rust_c_code(path: &Path) -> String {
    crate::typeck::check_dump::c_code(path, false)
}

fn rust_debug_c_code(path: &Path) -> String {
    crate::typeck::check_dump::c_code(path, true)
}

/// The C code of release builds, compared with the Rust code generator's on every file of the
/// repository and their damaged copies; a file that does not check gives `error` on both sides.
#[test]
fn codegen_matches_rust() {
    differential("cgen", &check_fixtures(), PARSER_PIECES, rust_c_code);
}

/// `bootstrap/<triple>.c`, the self-hosted compiler as C for each target of
/// `bootstrap/targets.txt`, is the C of `selfhost/` as it is now.
#[test]
fn bootstrap_is_current() {
    let compiler = root().join("selfhost/src/hsy.hsy");
    let targets = fs::read_to_string(root().join("bootstrap/targets.txt")).expect("bootstrap/targets.txt");
    for triple in targets.lines().filter(|line| !line.trim().is_empty()) {
        let platform = crate::platform::Platform::parse(triple).expect("a target");
        let expected = crate::typeck::check_dump::c_code_for(&compiler, platform);
        let committed = fs::read_to_string(root().join(format!("bootstrap/{triple}.c"))).unwrap_or_default();
        assert!(
            expected == committed,
            "bootstrap/{triple}.c is not the C of selfhost/ any more: run bootstrap/update.sh, and commit it"
        );
    }
}

/// The same for debug builds, which map each statement back to its line.
#[test]
fn debug_codegen_matches_rust() {
    partial_differential("cgen", &["--debug"], &check_fixtures(), PARSER_PIECES, rust_debug_c_code, None);
}

/// What each name leads to, as the language server records it while checking, compared with the
/// Rust checker's on every file of the repository and their damaged copies.
#[test]
fn refs_match_rust() {
    differential("refs", &check_fixtures(), PARSER_PIECES, crate::typeck::check_dump::refs);
}

/// Writes the Rust refs dump of the file `HSY_REFS`, to compare by hand.
#[test]
#[ignore]
fn refs_dump_of() {
    let path = std::env::var("HSY_REFS").expect("HSY_REFS names a file");
    // A folder: each `.hsy` file's dump is written beside it, as `<file>.rust`.
    if Path::new(&path).is_dir() {
        for entry in fs::read_dir(&path).expect("a folder") {
            let file = entry.expect("an entry").path();
            if file.extension().is_some_and(|e| e == "hsy") {
                fs::write(file.with_extension("rust"), crate::typeck::check_dump::refs(&file)).expect("written");
            }
        }
        return;
    }
    print!("{}", crate::typeck::check_dump::refs(Path::new(&path)));
}

/// Writes the Rust checked dump of the file `HSY_LOWER` to standard output, to compare by
/// hand: `HSY_LOWER=file.hsy cargo test lower_dump_of -- --ignored --nocapture`.
#[test]
#[ignore]
fn lower_dump_of() {
    let path = std::env::var("HSY_LOWER").expect("HSY_LOWER names a file");
    print!("{}", rust_lower_dump(Path::new(&path)));
}

/// The checker's rewrites, compared with the Rust checker's on every file of the repository and
/// their damaged copies: the tree code generation reads.
#[test]
fn lowering_matches_rust() {
    differential("checked", &check_fixtures(), PARSER_PIECES, rust_lower_dump);
}
