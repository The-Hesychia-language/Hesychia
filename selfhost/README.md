# selfhost

The Hesychia compiler, written in Hesychia, one stage at a time. Each stage gives what the Rust compiler gives on the same input; `cargo test` in the repository checks it (`src/selfhost.rs`).

| File | Role |
| --- | --- |
| `src/lexer.hsy` | Turns source text into tokens, with `INDENT` / `DEDENT` for blocks: the port of `src/lexer/` |
| `src/token.hsy` | Tokens, keywords and symbols |
| `src/parser.hsy` | Turns tokens into a syntax tree: the port of `src/parser/` |
| `src/ast.hsy` | The syntax tree. Expressions, statements and types live in the arenas of `Ast` and point to each other by index (`ExprId`, `StmtId`, `TypeId`) |
| `src/loader.hsy` | Finds and parses the main file and every module it imports, from the project's packages and the standard library, then gathers the program's files and runs `@derive`: the port of `src/loader.rs` |
| `src/project.hsy` | Reads `hesychia.toml` with the `toml` module, finds the packages, fetches Git dependencies and keeps `hesychia.lock`: the port of `src/project.rs` |
| `src/derive.hsy` | Writes the methods `@derive(Equal, Order, Hash, Show)` asks for, then parses them into the file's arenas: the port of `src/derive.rs` |
| `src/sources.hsy` | The files of a program as a copy of it holds them, for `source()` and `offsec.quine`: the port of `src/sources.rs` |
| `src/paths.hsy` | Paths joined and cut as Rust's `Path` does, so both compilers show the same ones |
| `src/resolve.hsy` | The resolver's first phases: `comptime` items worked out and each module's names registered, then each module's namespace: the port of `src/typeck/resolve.rs` |
| `src/signer.hsy` | The resolver's third phase: trait signatures and default methods, fields, signatures, the structs and enums made from generic ones, and the checks after: the port of the rest of `src/typeck/resolve.rs`, `src/typeck/traits.rs` and `src/typeck/templates.rs` |
| `src/checker.hsy` | The type checker on function bodies: the port of `src/typeck`, every part of it (`stmt.rs`, `expr.rs`, `call.rs`, `builtin.rs`, `extend.rs`, `matching.rs`, `place.rs`, `ownership.rs`, `managed.rs`, `errors.rs`, `generics.rs`, `lambda.rs`, `nested.rs`, `collections.rs`, `reflect.rs`, `embed.rs`, `low_level.rs`, `threads.rs`, `parallel.rs` and `comptime_fn.rs`), compared with it on every file of the repository, their damaged copies and the fixtures of each step. The standard library's bodies, and the methods made from its generic structs, are taken as checked |
| `src/tables.hsy` | The tables of names, how a written type resolves through them, and compile-time evaluation, `comptime fn` calls included: the port of `src/comptime.rs` and `src/typeck/comptime_fn.rs` |
| `src/types.hsy` | Types once resolved, as messages show them, and their size and alignment: the port of `src/types.rs` |
| `src/stdlib.hsy` | The standard library, built in: the files of `stdlib/`, taken in with `embed` |
| `src/format_spec.hsy` | The format after `:` in an f-string |
| `src/diag.hsy` | Positions and errors |
| `src/text.hsy` | Code points: decoding, building texts, character classes |
| `src/lex.hsy`, `src/parse.hsy`, `src/load.hsy`, `src/names.hsy`, `src/check.hsy` | `lex`, `parse`, `load <file.hsy | folder>`, `names` and `check`: print the tokens, the syntax tree, the modules of the program (and, for a folder, its project), its top-level names and signatures, or the checker's warnings and verdict, in the format the test compares |
| `src/dump.hsy` | That format for the syntax tree: one node per line, its parts indented below it |

```sh
hsy build
target/debug/lex ../examples/milestone.hsy
target/debug/parse ../examples/milestone.hsy
target/debug/load ../examples/milestone.hsy
target/debug/load .
target/debug/names ../examples/milestone.hsy
```

A float keeps its digits as written (`2.5e3`); the value is read where it is used.

A Git dependency is fetched with `git`, as the Rust compiler does; the commit checked out is read from `.git/HEAD`, as `os.run` gives a program's exit code and not what it prints.
