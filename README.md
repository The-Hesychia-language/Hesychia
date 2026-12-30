# Hesychia

Hesychia is a compiled programming language for security, AI and scripting, with Python's syntax and two levels:

- **`managed`**: write as in Python; the compiler infers types, borrows and ownership.
- **`manual`**: the same language with every annotation written out, plus low-level access (pointers, C functions, assembly, SIMD).

Both levels live in the same file, so a program stays simple and goes low only where it matters:

```python
from io import print

manual fn sum_squares(values: &vector[i32]) -> i32:
    mut total: i32 = 0
    for x in values:
        total += x * x
    return total

managed fn main():
    values = [1, 2, 3, 4]
    print(f"sum of squares: {sum_squares(values)}")
```

## What it offers

- **Small native binaries**: the compiler, `hsy`, emits C, and only the code a program uses ends up in its binary. `hsy build --emit-c` gives that C as a folder laid out like your project, with a Makefile.
- **Readable Python out**: `hsy build --emit-py` turns a project into a Python package that a team can review and maintain: same modules, names and comments, type hints, tests in `unittest`, clean under flake8, nothing to install. `--force` writes even a project that uses what Python lacks, and lists in `EMIT_TODO.md` what is left to write.
- **Memory released automatically**, by ownership, at both levels.
- **Checks that stay in release**: integer overflow and out-of-bounds indexing stop the program with a clear message.
- **Cross-platform**: Linux, macOS and Windows, with cross-compiling through `--target`.
- **One tool**: `hsy` builds, runs, tests, manages dependencies and serves the editor.
- **A standard library that comes with the compiler**:

| Domain | Modules |
| --- | --- |
| Without an import | lists (`sorted`, `group`, `tally`, `unique`, `batches`), scripts (`show`, `ask`, `progress`, `diff`, `between`) |
| Files and system | `io`, `fs`, `archive`, `os`, `term`, `time`, `math`, `stats`, `u256`, `log`, `random`, `mem`, `thread` |
| Text and data | `json`, `csv`, `sql`, `sqlite`, `toml`, `yaml`, `re`, `scan`, `html`, `args` |
| Network | `http`, `net`, `url` |
| Security | `crypto` (encryption, passwords, signatures), `binary`, `elf`, `pe`, `defsec` (hardening checks, integrity, sandbox, signatures), `offsec` (payloads, ROP, shellcode) |
| AI | `ai` (a question in one line), `ai.llm` (language models on your machine or behind an API), `ai.embed` (semantic search) |

Inspecting the protections of a binary takes a few lines:

```python
from io import print
import defsec
import elf
import fs

managed fn main():
    file = elf.parse(fs.read_bytes("/bin/ls"))
    print(f"{defsec.checksec(file)}")   # RELRO: full | canary: yes | NX: yes | PIE: yes | ...
```

## Install

Hesychia needs a C compiler. On Linux and macOS:

```sh
curl -fsSLO https://raw.githubusercontent.com/The-Hesychia-language/Hesychia/main/install.sh
chmod +x install.sh && ./install.sh
```

Run the script again to update. On Windows, build from a clone with MinGW: `bootstrap\build.bat`. [More on installing](DEV_DOC.md#install-in-detail).

## First program

```sh
hsy new hello
cd hello
hsy run                 # Hello, Hesychia!
hsy build --release     # target/release/hello
```

## Going further

- [hsy-train](https://github.com/The-Hesychia-language/training-tool): learn the language through exercises in the terminal.
- [The Book](Book.md): each feature with a short example.
- [Developer documentation](DEV_DOC.md): the full rules of the language, every module, the command line, and how the compiler is built and tested.
- [Zed extension](https://github.com/The-Hesychia-language/Zed-LSP): coloring, errors as you type and quick fixes for them, hover, completion, rename in the whole project, the parameters of a call and, in the code, the types that are not written.
- [Benchmarks](bench/README.md): Hesychia beside C, C++, Rust and Python.
