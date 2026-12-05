# selfhost

The Hesychia compiler, written in Hesychia, one stage at a time. Each stage gives what the Rust compiler gives on the same input; `cargo test` in the repository checks it (`src/selfhost.rs`).

| File | Role |
| --- | --- |
| `src/lexer.hsy` | Turns source text into tokens, with `INDENT` / `DEDENT` for blocks: the port of `src/lexer/` |
| `src/token.hsy` | Tokens, keywords and symbols |
| `src/diag.hsy` | Positions and errors |
| `src/text.hsy` | Code points: decoding, building texts, character classes |
| `src/lex.hsy` | `lex <file.hsy>`: prints the tokens of a file in the format the test compares |

```sh
hsy build
target/debug/lex ../examples/milestone.hsy
```

A float token keeps its digits as written (`2.5e3`); the value is read where it is used.
