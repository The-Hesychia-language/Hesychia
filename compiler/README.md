# compiler

The Hesychia compiler, `hsy`, written in Hesychia. `bootstrap/` at the root of the repository holds the C it compiles to, from which a C compiler alone builds it; `tests/check.hsy` tests it.

| File | Role |
| --- | --- |
| `src/hsy.hsy`, `src/driver.hsy`, `src/platform.hsy` | The commands (`hsy build`, `run`, `test`, `new`, `lsp`), the pipeline from a file or a project to a binary through the system C compiler, and the machines it builds for |
| `src/lexer.hsy`, `src/token.hsy` | Source text to tokens, with `INDENT` / `DEDENT` for blocks |
| `src/parser.hsy`, `src/ast.hsy` | Tokens to a syntax tree. Expressions, statements and types live in the arenas of `Ast` and point to each other by index (`ExprId`, `StmtId`, `TypeId`) |
| `src/loader.hsy` | Finds and parses the main file and every module it imports, from the project's packages and the standard library, then gathers the program's files and runs `@derive`; the language server gives it the text of the files open in the editor |
| `src/project.hsy`, `src/paths.hsy` | Reads `hesychia.toml` with the `toml` module, finds the packages, fetches Git dependencies and keeps `hesychia.lock`; paths joined and cut alike on every system |
| `src/derive.hsy` | Writes the methods `@derive(Equal, Order, Hash, Show)` asks for, then parses them into the file's arenas |
| `src/sources.hsy` | The files of a program as a copy of it holds them, for `source()` and `offsec.quine` |
| `src/resolve.hsy` | The resolver's first phases: `comptime` items worked out and each module's names registered, then each module's namespace |
| `src/signer.hsy` | The resolver's third phase: trait signatures and default methods, fields, signatures, the structs and enums made from generic ones, and the checks after |
| `src/tables.hsy`, `src/types.hsy` | The tables of names, how a written type resolves through them, and compile-time evaluation, `comptime fn` calls included; types once resolved, as messages show them, and their size and alignment |
| `src/checker.hsy` | The type checker on function bodies, `managed` inference included; it records, beside a node, what is to be read in its place, and, for the language server, what each name leads to. The standard library's bodies are checked too, as code generation needs them |
| `src/lower.hsy`, `src/lowered.hsy` | The copy of each checked declaration into its module's own arenas, the checker's rewrites made: the program as code generation reads it |
| `src/cg.hsy`, `src/cg_expr.hsy`, `src/cg_stmt.hsy`, `src/cg_parts.hsy` | Code generation: the C of the program, of its expressions and statements, and of what both share: owned values, errors, lambdas, threads, `parallel for` and `select` |
| `src/cg_lend.hsy` | The order arguments are taken in (what they compute, then the places they lend, then the values they move), indexes run once, and the places pinned while they are lent in a program with `shared` values |
| `src/cg_types.hsy`, `src/cg_helpers.hsy`, `src/cg_runtime.hsy` | The C types and the functions made for them (drop, copy, equality, show), the checked-arithmetic helpers, and the C runtime taken in from `runtime/` |
| `src/c_folder.hsy`, `src/c_items.hsy` | The C as a folder, for `--emit-c`: each module's source and header, and the Makefile; the declarations of a C text, and the names each defines and uses |
| `src/python.hsy`, `src/py_folder.hsy` | The Python of a program, for `--emit-py`: the facts gathered over every module until none is new, then the package, its tests and `pyproject.toml` |
| `src/py_items.hsy`, `src/py_stmt.hsy`, `src/py_expr.hsy`, `src/py_calls.hsy` | Declarations, statements, expressions and calls as Python writes them, from the syntax tree as parsed and what the checker noted beside each node |
| `src/py_names.hsy`, `src/py_text.hsy` | What these share: names, imports, type hints, copies, what is refused; lines cut at 79 columns, and the comments put back |
| `src/py_support.hsy`, `templates/py/` | The Python versions of standard modules, for `<package>/std/`: only the definitions a program uses are written |
| `src/unused.hsy` | The imports a file never uses, found in its tokens |
| `src/lsp.hsy`, `src/lsp_analysis.hsy`, `src/lsp_query.hsy`, `src/lsp_complete.hsy`, `src/lsp_signature.hsy`, `src/lsp_hints.hsy`, `src/lsp_fixes.hsy`, `src/lsp_names.hsy`, `src/lsp_rename.hsy`, `src/lsp_brackets.hsy`, `src/lsp_text.hsy`, `src/lsp_recover.hsy`, `src/lsp_stdlib.hsy`, `src/lsp_builtins.hsy` | `hsy lsp`, the language server: messages read and written, each open file loaded with the editor's text and checked while recording what each name leads to, then hover, go to definition, completion, signature help and inlay hints from that look, the quick fixes of an error, each tried out first, and rename from one of the whole project; the lines that do not parse yet are made harmless first, and a file of the standard library is looked at as such |
| `src/stdlib.hsy` | The standard library, built in: the files of `stdlib/`, taken in with `embed` |
| `src/format_spec.hsy`, `src/diag.hsy`, `src/mark.hsy`, `src/text.hsy` | The format after `:` in an f-string; positions and errors; what an error underlines; code points: decoding, building texts, character classes |

In this folder, `hsy build` builds `target/debug/hsy`, a compiler like any other:

```sh
hsy build
target/debug/hsy run ../examples/milestone.hsy
HSY_COMPILER=$PWD/target/debug/hsy ../tests/check.sh
```

A float keeps its digits as written (`2.5e3`); the value is read where it is used.

A Git dependency is fetched with `git`; the commit checked out is read from `.git/HEAD`, as `os.run` gives a program's exit code and not what it prints.
