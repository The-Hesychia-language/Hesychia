# selfhost

The Hesychia compiler, written in Hesychia, one stage at a time. Each stage gives what the Rust compiler gives on the same input; `cargo test` in the repository checks it (`src/selfhost.rs`).

| File | Role |
| --- | --- |
| `src/lexer.hsy` | Turns source text into tokens, with `INDENT` / `DEDENT` for blocks: the port of `src/lexer/` |
| `src/token.hsy` | Tokens, keywords and symbols |
| `src/parser.hsy` | Turns tokens into a syntax tree: the port of `src/parser/` |
| `src/ast.hsy` | The syntax tree. Expressions, statements and types live in the arenas of `Ast` and point to each other by index (`ExprId`, `StmtId`, `TypeId`) |
| `src/format_spec.hsy` | The format after `:` in an f-string |
| `src/diag.hsy` | Positions and errors |
| `src/text.hsy` | Code points: decoding, building texts, character classes |
| `src/lex.hsy`, `src/parse.hsy` | `lex <file.hsy>` and `parse <file.hsy>`: print the tokens or the syntax tree of a file, in the format the test compares |
| `src/dump.hsy` | That format for the syntax tree: one node per line, its parts indented below it |

```sh
hsy build
target/debug/lex ../examples/milestone.hsy
target/debug/parse ../examples/milestone.hsy
```

A float keeps its digits as written (`2.5e3`); the value is read where it is used.
