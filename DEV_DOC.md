# Developer documentation

The technical reference of Hesychia: the rules of the language, every module of the standard library, the command line, and how the compiler is built and tested. The [README](README.md) presents the language in a few minutes, and the [Book](Book.md) shows each feature with a short example.

- **[Install in detail](#install-in-detail)**
- **[Language](#language)**: [What the language holds](#what-the-language-holds), [Order of evaluation and division](#order-of-evaluation-and-division), [Runtime checks](#runtime-checks), [Managed variables](#managed-variables), [Threads](#threads), [Traits and generics](#traits-and-generics), [Functions as values](#functions-as-values), [Errors](#errors), [Ownership](#ownership), [Text formatting](#text-formatting), [Smaller rules](#smaller-rules), [Modules and imports](#modules-and-imports), [comptime](#comptime)
- **[Standard library](#standard-library)**: [Prelude](#prelude), [`io`](#io), [`fs`](#fs), [`math`](#math), [`time`](#time), [`mem`](#mem), [`os`](#os), [`term`](#term), [`random`](#random), [`crypto`](#crypto), [`scan`](#scan), [`csv`](#csv), [`json`](#json), [`toml`](#toml), [`thread`](#thread), [`net`](#net), [`re`](#re), [`url`](#url), [`html`](#html), [`http`](#http), [`args`](#args), [`binary`](#binary), [`elf`](#elf), [`defsec`](#defsec), [`defsec.integrity`](#defsecintegrity), [`defsec.sandbox`](#defsecsandbox), [`defsec.signature`](#defsecsignature), [`offsec.cyclic`](#offseccyclic), [`offsec.payload`](#offsecpayload), [`offsec.quine`](#offsecquine), [`offsec.rop`](#offsecrop), [`offsec.shellcode`](#offsecshellcode), [`offsec.encode`](#offsecencode), [`offsec.fmt`](#offsecfmt), [`offsec.tube`](#offsectube), [`testing`](#testing), [`ai.llm`](#aillm), [`ai.embed`](#aiembed)
- **[Command line](#command-line)**
- **[Projects and dependencies](#projects-and-dependencies)**: [`.env`](#env), [Cache](#cache), [Scripts and cron](#scripts-and-cron)
- **[Testing Hesychia programs](#testing-hesychia-programs)**
- **[Editor](#editor)**
- **[Working on Hesychia](#working-on-hesychia)**: [Layout](#layout), [Tests](#tests), [Bootstrap](#bootstrap), [Releases](#releases)

## Install in detail

Hesychia needs a C compiler. On Linux and macOS (x86-64 and AArch64), the script downloads `hsy` ready-built from the latest release; elsewhere, or when there is no release yet, it builds `hsy` from the C in the sources' `bootstrap/`, which takes `git` and that C compiler.

```sh
curl -fsSLO https://raw.githubusercontent.com/The-Hesychia-language/Hesychia/main/install.sh
chmod +x install.sh && ./install.sh
```

The script puts `hsy` in `~/.hesychia/bin`, which it adds to `PATH` in `~/.bashrc` and `~/.zshrc` (and `~/.bash_profile` on macOS); a build from the sources keeps them in `~/.hesychia/src`. Run it again to update: it deletes `~/.hesychia` first, then installs the latest `hsy` from a clean state (it refuses to delete a folder holding anything other than its own `bin` and `src`). `HESYCHIA_HOME` installs elsewhere than `~/.hesychia`, and `HESYCHIA_FROM_SOURCE=1` builds from the sources even where a release has a binary. To remove Hesychia, delete `~/.hesychia` and the two lines under `# Hesychia` in those files.

From a clone, the compiler builds from that C, with a C compiler alone, on Linux (x86-64, AArch64, RISC-V), macOS (x86-64, Apple Silicon) and Windows (MinGW; x86-64, AArch64), language server included.

```sh
bootstrap/build.sh            # bootstrap\build.bat in a Windows command prompt
bootstrap/hsy run examples/milestone.hsy
```

## Language

### What the language holds

- `manual fn`, parameters with defaults (compile-time values, including texts and a variant without fields such as `Speed.Slow`, `None` for an `Optional` or a `&Optional`, and `[]` or `{}` for an empty `vector`, `dict` or `set`, made anew at each call), named arguments; fields take the same defaults; a type parameter with a default, `[R, P = vector[i64]]`, may be left out after those written, `query[User](sql, [18])`: the arguments give it, or its default does, and `S()` builds a struct with private fields when its public ones all have a default
- `mut` / `const` variables with explicit types, tuple destructuring (`a, b = pair` in `managed`)
- Integers (`i8`…`i128`, `u8`…`u128`, `size`, `offset`), `f32`, `f64`, `bool`, `char`; conversions `T(x)` (stops if it does not fit), `T.checked(x)` (`Optional[T]`), `T.truncate(x)` (low bits; floats toward zero, saturated), `T.reinterpret(x)` (same bits, same size); `char(n)` stops unless `n` is a Unicode scalar value (from 0 to 0x10FFFF, surrogates excluded), `char.checked(n)` gives `None` for the others, and `u32(c)` gives a `char`'s code point
- `struct` with fields, `priv` fields, methods (`&self`, `&mut self`, `owned self`) and static methods
- `enum` (C-like in `managed`, with data in `manual`, recursive through a `vector` or a `dict`), `match` with exhaustiveness, nested patterns (each field of a variant is itself a pattern: `case Tok.Sym(Sym.LParen):`, `case Pair(_, 0):`; a case of one field is covered when the cases of its field cover it together, as `Reply.Call(Tool.A)` and `Reply.Call(Tool.B(x))`), `|` patterns, whose options bind the same names (`case Value.Text(t) | Value.Date(t):`), variant and literal patterns on an `Optional`, which test the value it holds, `case pattern if condition:` guards, which read what the pattern binds and leave the following cases to be tried when they fail; `match x:` moves the parts it binds out of `x`, `match &x:` and a match on a reference bind them as `&` references (once `x` is changed or moved, they can no longer be read), and `match &mut x:` binds each as a `&mut` reference, through which `x` changes
- `Optional[T]`, `None`, `is None` / `is not None` with narrowing, through references too; `managed` lends a plain value to a parameter that may be `None`
- Conditional expressions, as in Python: `yes if cond else no` runs only the branch it chooses, `cond` narrows each branch (`x if x is not None else 0`), and `a if p else b if q else c` chains to the right; both branches give one type, the first branch's (or the second's when the first is `None`), and `None` on one side makes it an `Optional`; they bind looser than `or`, and work in `comptime` too
- `for x in &v` over a vector (items by value if copied implicitly, through `&` otherwise), `for x in &mut v` (items changed through `&mut`), and in `manual` `for x in v`, which moves `v` and each item into `x`; `managed` borrows by itself, with `&mut` when the body changes what an item holds (`p.x = 1`), while another value given to the variable (`x = x * 2`) stays in the turn; a `managed` loop that changes the vector it reads iterates on a copy. `for c in text` gives each character of a text as a `char` (`for c in &text` in `manual`, where a text in a variable is not moved into the loop; a temporary, `for c in s.upper()`, is owned by the loop)
- Tuples (`pair[0]`, by a position written in the code), `array[T, N]`, `vector[T]` (`len(v)`, push, pop, insert, remove, clear), bounds-checked indexing
- `str` (`r"\d+"` keeps its backslashes as written, `template.format({"name": "Ann"})` fills `{name}` in a template known only when the program runs (`{{` and `}}` write braces; a name with no value or a lone brace raises `FormatError`), `s.quoted()` writes `s` as a literal that reads back as it (`"a\n\"b\""`), `len(s)` in characters, `byte_len(s)` in bytes, `+`, `+=`, `==`, f-strings, `to_c()`, `str.from_c()`, `s.byte(i)` checked against the length, `str.from_bytes(&v)` from a `vector[u8]`, `None` unless it is UTF-8, `str.from_any_bytes(&v)` from any bytes, each byte that is not part of a UTF-8 character becoming `�` (U+FFFD); `str.from_c` does the same, so an argument, a variable or a file's name is always a text), `print(text, end="\n", to=stdout)` from `io`; f-strings write structs, enums, tuples, lists and `Optional` values as Python does: `Point(x=1, y=2.0)`, `Shape.Circle(radius=1.5)`, `[1, 2]`, `None`, with text quoted inside them (`Person(name='Ann')`)
- Threads (module `thread`): `spawn(f, args...)` gives a `thread[T]`, `t.join()` its result; arguments are moved, and nothing holding a reference or a `shared` value goes to another thread; a thread not joined is waited for when its handle goes away; a `managed` function given to `spawn` owns its parameters; `thread` alone when the function returns nothing; `channel[T]()` gives `(sender[T], receiver[T])`: `tx.send(x)` moves `x`, `tx.copy()` adds a sender, `rx.receive()` waits and gives `None` once every sender is gone; `atomic(x)` gives an `atomic[T]` (integer or `bool`) with `load`, `store`, `exchange`, `compare_exchange`, and `add`, `sub` for integers, usable through `&`; `with scope() as s:` starts threads with `s.spawn(f, args...)` that may borrow (`&x`, `&mut x`, or a lambda that captures) what lives outside the block: the block waits for them at its end, and a value lent with `&mut` cannot be used meanwhile, nor one lent with `&` be changed. That holds from one turn of a loop to the next, and for what a lent loop item or `match` name is a part of; the parts of a `shared` value, the value of a locked `mutex` and a `&fn(...)` parameter are not lent to a thread. A value made on the spot, `&f"{a}"`, is kept until its thread ends, and a handle may outlive the block and be joined after it; `parallel for` and `select` (below)
- Ownership: moves, `&` / `&mut` borrows, `.copy()`, `heap[T]` with `allocate()`, automatic release
- Errors: `raises A | B`, `raise`, `check f(...)`, `try` / `except` with patterns, `panic(message)`
- Traits with default methods; `Equal`, `Add`/`Sub`/`Mul`/`Div`/`Mod`, `Drop`; generated `==`
- Generic functions `fn f[T: A + B]`, structs `struct Pair[T]` and enums `enum Result[T, E]`, type arguments inferred or written, specialized per use
- `fn(A) -> R` values, `fn(A) -> R raises E` for those that can fail, lambdas, nested functions; captures by `&` / `&mut` only, by design: a lambda never owns what it captures; passed as `&fn(...)`
- `extern fn`, including variadic C functions, from C libraries named by `[settings] links`, and `@symbol("sqrt")` above one to give it a name of its own; `Optional[ptr[T]]` maps to `NULL`; a `manual` function passes as a C callback (`qsort(..., compare)`), to a variadic C function too (`curl_easy_setopt(h, option, write)`), where `None` is `NULL`; pointers in `manual`, unchecked: `ptr(&x)`, `p[i]`, `p + n`, `p2 - p1`, `ptr[U](p)`, `p.volatile_read()`, `p.volatile_write(x)`
- `@packed` and `@align(N)` on `manual` structs; `@derive(Equal, Order, Hash, Show)` on a `manual` struct or enum writes those trait methods from its fields (or variants); `@panic_handler` on one `manual fn name(message: &str)`, called before the program stops on a fault or a `panic`
- `asm(in("reg") x, out("reg") y, inout("reg") z, clobber("reg")):` with lines of Intel assembly, in `manual`; each operand is bound to its register (`-masm=intel` is passed to the C compiler)
- `SIMD[T, N]` (gcc and clang vector extensions): `SIMD[f32, 4](1.0, 2.0, 3.0, 4.0)`, or one value for every lane; `+ - * /`, and `& | ^ << >>` on integer lanes, act lane by lane (`<<` drops the bits pushed out; an amount outside a lane's width stops the program); `v[i]` reads and writes a lane; `multiply_pairs(a, b)` takes two `SIMD[i16, 2N]` and gives the `SIMD[i32, N]` whose lane `i` is `a[2i]*b[2i] + a[2i+1]*b[2i+1]` (one `pmaddwd` on x86-64, `vmull` and `vpadd` on ARM; the one sum that does not fit, four times -32768, stops the program); `SIMD[f32, 4](v)` converts each lane of a SIMD of as many lanes, and a lane that does not fit stops the program, as `T(x)` does; a SIMD is aligned like one lane, so `ptr[SIMD[u8, 16]](p)[0]` reads 16 bytes from any address
- `managed fn`: `x = 5` declares, types widened for the whole function, checked conversions with a warning at typed boundaries; parameter modes (`&`, `&mut`, `owned`) inferred from the body, arguments borrowed automatically: a change to what a parameter holds is seen by the caller, another value given to it stays in the function, and doing both to one parameter is refused; hidden copies where `manual` would refuse a move (reuse after a move, a part of a value, a loop), and moves `Drop` types; errors: no `check`, `raises` inferred, an error escaping `main` stops the program; methods take a plain `self` whose mode is inferred; `managed` uses generic types (`vector[str]`, a `Stack[T]` written in `manual`) and calls generic `manual` functions, but declares no type parameters; a list literal `[1, 2, 3]` is a `vector`, or an `array` when the type asks for one; a temporary value is lent to a `&` parameter for the call, then released; list comprehensions `[x * 2 for x in v if x > 0]`; a field holding its own struct (`next: Optional[Node]`) is placed on the heap by itself; so is a variable larger than 64 KiB (`[settings] heap_threshold` in `hesychia.toml` changes the limit); `shared(x)` gives `shared[T]`, one value with several owners, counted by reference with cycle collection; a warning points out a copy that the code seems to expect shared; `manual` cannot call `managed`
- Modules and packages, `comptime` constants and tables (`comptime PRIMES: array[i32, 4] = [2, 3, 5, 7]`, whose items are values known when compiling), texts (`comptime NAME: str = "Grace"`, `+` joins texts when compiling; stored once in the binary and read-only: `manual` lends it with `&` or owns a copy with `NAME.copy()`, `managed` copies it where a value is kept), `comptime if`, `comptime assert`, `comptime fn` on values and types, `comptime for f in fields(T):` over the fields of a struct, `size_of`, `align_of` (in module-level `comptime` code, of types without struct fields), `target.*`

### Order of evaluation and division

Operands, arguments and items are computed from left to right, in the order they are written, as in Python: `f() + g()` calls `f` first, and `x + change(&mut x)` reads `x` before the call. In `v[f()] = g()`, the value comes first.

`//` rounds toward zero and `%` takes the sign of the left side, as in C and Rust, and not as in Python: `-7 // 2` is `-3` and `-7 % 2` is `-1`. To go around a circle, add its size first: `day = (day + 7 - 1) % 7`.

### Runtime checks

Integer overflow, out-of-range conversions, division by zero, oversized shifts, negative exponents and out-of-bounds indexing stop the program in both debug and release builds, and the message says which: `panic: index 5 is out of range: the length is 2`, ``panic: the addition does not fit in `i32` ``.

The compiler drops a check only where it can never fail: the step of a `range` by 1 or -1; `v[i]` inside `for i in range(len(v))` when the body reaches `v` only through `v[...]`; and a `+` or `-` whose operands' bounds the conditions before it show, as `n - 1` after `if n < 2: return n`, for the parameters of a `manual` function that the body never declares again.

A loop of plain arithmetic over `range` checks its indexes `v[j]` and `v[base + j]` once, before it starts, for every `j`: when that passes, it runs without those checks; when it fails, it runs as written, each check in place, and stops where the program would. When the turns of such a loop are independent (it writes only items of vectors, each always at the same index, and variables of its own), the C compiler gets `#pragma omp simd` on it and computes several turns at once; `hsy` passes `-fopenmp-simd`, which links nothing.

Where wrapping is wanted, as in hashes and random generators, `a.wrapping_add(b)`, `wrapping_sub` and `wrapping_mul` compute modulo the type's range.

Unused variables and unused imports produce a warning (a name starting with `_` avoids it); only the functions reachable from `main` end up in the binary.

On Linux, `hsy` asks for what hardens a binary: position-independent code, read-only relocations, a stack protector, and in release checked C library calls (`defsec.checksec` shows them).

### Managed variables

```python
managed fn steps(limit: i32) -> i64:
    count = 0               # default to i32
    i = 0
    while i < limit:
        count += 5000000000 # automatically widened count to i64 for the whole function
        i += 1
    return count
```

Mixed numbers take the type holding both (`u8 + i32` is `i32`, `i32 + f32` is `f64`); a length (`size`, from `len`) meets signed integers as an `i64`; `u64` with `i64`, and 64-bit integers with floats, are rejected. Where a type is written (a parameter, a return value), a narrower one is converted with a check and a warning.

A parameter written without a mode is `&` if the body only reads it, `&mut` if it changes it, and `owned` if it keeps it (returns it, stores it, passes it to an `owned` parameter); calls borrow for it:

```python
managed fn add_one(v: vector[i32]):   # &mut: it pushes
    v.push(1)

managed fn main():
    v = vector[i32]()
    add_one(v)                         # borrowed, no `&mut` to write
```

Where `manual` would refuse a move, `managed` copies: a value used again after it was moved, a field or item taken by value, a value moved inside a loop. Types implementing `Drop` are always moved.

Errors need no `check` in `managed`, and each function's `raises` is inferred from what it lets escape. An error escaping `main` stops the program and is written with its fields: `error: IoError(path='x', reason='...') was raised and not caught`.

`shared(x)` makes a value with several owners; changes through one owner are seen by all, and cycles are collected:

```python
managed struct Person:
    name: str
    friends: vector[shared[Person]]

managed fn main():
    alice = shared(Person(name="alice", friends=vector[shared[Person]]()))
    bob = shared(Person(name="bob", friends=vector[shared[Person]]()))
    alice.friends.push(bob)
    bob.friends.push(alice)   # a cycle, released at the end anyway
    bob.name = "robert"       # alice.friends[0].name is "robert"
```

Cycles are collected when a `shared` value is made, once there are 4096 values that may be in one, or once the thread has asked for 64 MB since the last time, so that a few large cycles do not pile up; both limits grow with the values still in use, and a thread that ends collects its own. `mem.collect()` does it at once. Outside a cycle, a value is released as soon as its last owner goes.

When a cycle is collected, the `drop`s that can reach its values all run first, then the values are released; a `drop` that keeps one of them, by a copy put elsewhere, stops the program with a message.

What a loop, a call or a `match` is using of a `shared` value stays in place while it does: a change that would release it, made through any owner, stops the program with a message. Each thread has `shared` values of its own, and collects their cycles. An f-string writes `...` for a value met again inside itself.

### Threads

```python
from thread import spawn, channel, scope, atomic

manual fn part_sum(values: &vector[i64], start: size, end: size) -> i64: ...

manual fn main():
    const values: vector[i64] = [1, 2, 3, 4]
    const counter: atomic[i64] = atomic(0)
    with scope() as s:                  # threads that borrow: waited for at the end
        const low: thread[i64] = s.spawn(part_sum, &values, 0, 2)
        const high: thread[i64] = s.spawn(part_sum, &values, 2, 4)
        s.spawn(lambda [&counter] () -> i64: counter.add(1))
    const (tx, rx): (sender[str], receiver[str]) = channel[str]()
    tx.send("hello")                    # moved into the channel
```

A `mutex` holds a value that one thread at a time reaches. There is no `lock()` to forget: the value is only reached inside `with`, which locks, and unlocks when the block is left, by `return` or `break` too. A `mutex` is lent to threads like an `atomic`. Locking a mutex inside its own `with` is refused.

```python
total = mutex(0)
parallel for i in range(1000):
    with total as n:
        n += i
```

`parallel for` runs its body on every core, over `range(...)`, `&v` or `&mut v` (in `managed`, `v`, lent with `&mut` when the body changes a part of its item; `&mut v` to give the items other values). The body reads what is outside it, and changes only its item or an `atomic`; it cannot `break`, `return` or let an error out, and `continue` ends its item's turn. The items are cut into four slices per core, taken one after the other by the threads that are free, so that a slow core does fewer of them, and the loop ends when every slice is done. The slices run on threads started at the first `parallel for` and kept for the rest of the program, one per core; a `parallel for` that starts while another runs, inside it or in another thread, starts threads of its own.

```python
parallel for x in &mut values:
    x *= 2
parallel for i in range(n):
    hits.add(1)
```

`select` waits for the first message among several receivers. A message is an `Optional`, `None` once the channel has no sender left, as `receive()` gives it. A `time.sleep(...)` case limits the wait, and `else` runs at once when nothing is ready. When several channels are ready, one is taken at random.

```python
select:
    case msg = rx.receive():
        print(f"{msg}")
    case n = counts.receive():
        print(f"count {n}")
    case time.sleep(2, unit=time.Unit.S):
        print("nothing for 2 seconds")
```

### Traits and generics

```python
trait Shape:
    method area(&self) -> f64

manual struct Square(Shape):
    side: f64

    method area(&self) -> f64:
        return self.side * self.side

manual fn total[T: Add](values: &vector[T], owned start: T) -> T:
    mut sum: T = start
    for i in range(len(values)):
        sum = sum + values[i]
    return sum
```

A struct or `manual` enum names the traits it implements and defines their methods; a missing or mismatched method is an error. A `manual enum E(Hash):` carries methods in its body the same way a struct does, so an enum can be a `dict`/`set` key or be ordered once it implements `Hash`/`Order`.

`Add`, `Sub`, `Mul`, `Div` and `Mod` enable the operators through `add`, `sub`, `mul`, `div` (for `/` and `//`) and `mod`; `Equal` replaces the generated `==` with `equal`; `Drop` runs `drop(&mut self)` before release.

Six more give a struct the syntax of a collection, each by a call of its method: `Index` makes `c[k]` the place `index(&self, key: &K) -> ptr[V]` points to, so `c[k] += 1` and `c[k].push(x)` work, and the place cannot be kept past the statement; `IndexSet` makes `c[k] = v` call `set_index(&mut self, owned key: K, owned value: V)`; `Contains` gives `x in c` and `x not in c` through `contains(&self, item: &T) -> bool`; `Slice` gives `c[a:b]`, `c[a:]`, `c[:b]` through `slice(&self, start: size, end: size) -> Self`, an end left out being the largest `size`; `Len` gives `len(c)` through `len(&self) -> size`; `Hash` asks for `hash(&self) -> u64`, which integers, `bool`, `char` and `str` already have, and which only places keys in a `dict` or a `set`: it is called in another `hash` method or in generic code, nowhere else, and that of a text changes at each run, so that nobody can choose keys that slow a `dict` down (`crypto.hash` is the one for digests); `Order` asks for `compare(&self, other: &Self) -> i32` and gives `<`, `<=`, `>`, `>=`, which numbers, `char` and `str` (byte order) already have; `Show` asks for `show(&self) -> str`, which f-strings then use to write the struct.

`@derive(Equal, Order, Hash, Show)` above a `manual` struct or enum writes those four from its fields (or variants), so they need not be spelled out: equality compares every field, ordering compares them in declaration order (for an enum, by variant first, then by fields), the hash folds their hashes, and the display is `Name(field=value, ...)`; each field's own type must carry the trait. `K`, `V` and `T` are whatever the method uses.

A generic body only uses what its bounds allow; each set of types it is called with becomes its own C function.

A generic struct, `struct Pair[T]`, becomes one struct per set of types used; `Pair(1, 2)` takes its type arguments from its fields or from the expected type, and its methods are checked once called. It can be bounded and implement traits: `struct Pair[T: Add](Add, Equal)`; its static methods take their types from their arguments, `Pair.make(1, 2)`. Methods can have type parameters of their own: `method map[U](&self, f: &fn(&T) -> U) -> Pair[U]`, inferred or written in the call, `reader.read[Point]()`.

A parameter can also be a compile-time integer: `fn total[N: size](values: &array[i64, N])` takes `N` from the array, or from `total[4](...)`; `array[T, N]` also accepts a `comptime` constant as its size.

Generic enums work the same way: `Result.Ok(1)` takes its types from its values or from the expected type, and `case Result.Err(e):` matches it. Type parameters are declared in `manual` only; `managed` code uses what they declare.

### Functions as values

```python
manual fn each(values: &vector[i32], f: &fn(i32)):
    for i in range(len(values)):
        f(values[i])

manual fn main():
    mut seen: vector[i32] = []
    each(&values, lambda [&mut seen] (x: i32): seen.push(x * 2))

    manual fn record[&mut seen](x: i32):
        seen.push(x)
```

`fn(A) -> R` is a plain function pointer, compatible with C. A lambda (one expression) or a nested function that captures, by reference only, is a borrowed function: it is called in its block or passed to a `&fn(...)` parameter, and lives only as long as its block. Calling a nested function, or passing it on, counts as using what it captures, and as changing it when it captures with `&mut`; it cannot be captured itself.

A function that can fail says so in its type, `fn(A) -> R raises E | F`, and a call to it is marked with `check` as any other. A type parameter after `raises` stands for all that the function given raises, nothing included:

```python
manual fn retry[T, E](work: &fn() -> T raises E, times: i64) -> T raises E:
    for _ in range(times - 1):
        try:
            return check work()
        except _:
            pass
    return check work()
```

`retry(f, 3)` raises what `f` raises, and needs no `check` when `f` raises nothing. `raises IoError | E` names the errors that are not `E`'s; two functions with the same `E` give it the errors of both. What a lambda raises is read from its body; a nested function declares it. A function that raises less than its place says, or nothing, fits there by its name, as a lambda, or through a `&fn(...)` parameter: a small function that calls it gives its result in the expected shape. A thread and a C function take only functions that raise nothing. After `fn make() -> fn(A) -> R raises E`, `raises` belongs to `make`; `fn make() -> (fn(A) -> R raises E)` returns a function that raises.

### Errors

A function that can fail declares its error types, which are structs or enums. Every call to it is marked with `check`; the error goes to the enclosing `try`, or back to the caller, which must declare it too. Errors are ordinary return values in the generated C: there is no unwinding.

```python
manual enum ParseError:
    Empty
    InvalidChar(pos: size)

manual fn parse(s: &vector[u8]) -> u16 raises ParseError:
    if len(s) == 0:
        raise ParseError.Empty
    ...

manual fn show(s: &vector[u8]):
    try:
        print(f"{check parse(s)}")
    except ParseError.InvalidChar(pos):
        print(f"invalid character at {pos}")
    except _e:
        print("empty input")
```

`except T as e:` catches one type, `except T.Variant(...)` one variant, and `except e:` whatever is left (a name starting with `_` avoids the unused-variable warning).

When several types are left, `e` holds one of them, in a hidden enum made by the compiler: `raise e` sends it on with its own type. `match e:` tells them apart by type: `case NotFound as missing:` binds the error, `case Disk:` only tests it; the cases must cover every type, or end with `_`. Errors no clause catches go on to the caller.

An error raised in the middle of an expression releases what the expression had already computed: the compiler moves those values into variables first, in evaluation order (left to right); the right side of `and` / `or` gets a block of its own, run only when needed, and a `while` condition is computed again at the start of each turn. `panic("message")` stops the program.

### Ownership

Values that own memory (`str`, `vector`, `heap`, and anything containing them) are released when their variable goes out of scope, including on `return`, `break` and `continue`. Assigning a new value releases the old one. Moving a value out of a variable leaves it empty in the generated C, so it is never released twice; the checker refuses any later use of it. A struct without `Drop` whose fields are all copied (numbers, `bool`, `char`, plain enums, references, and other such structs) is copied like a number: it is passed and assigned without `&` or `owned`, and stays usable. `x.take()` moves a `str`, `vector`, `Optional`, `dict` or `set` out of a field, leaving an empty one in its place. A value made on the spot, `&s.rest()` or `&f"{a}{b}"`, is lent to the call that borrows it, then released.

A value that holds others of its type, through a `heap` or a `vector`, is released and copied however deep it goes: past 200 levels, what is left waits for the levels above to be done, so a `drop` that deep runs after those of the values around it. `==`, f-strings and your own recursive functions go down level by level, and need the stack for it.

```python
from io import print

manual fn shout(owned text: str) -> str:
    return text + "!"

manual fn main():
    mut words: vector[str] = ["a", "tree"]
    words.push(f"{len(words)} words")
    print(shout(words.remove(1)))     # tree!
```

Within one call, what is lent with `&mut` cannot be used by another argument; separate fields are separate values, `self.log.add(&self.url)`, while two items of one vector are not told apart. A method's receiver leaves one more freedom, as in Rust: numbers and other copied values of it can be given to a method that changes it, `self.place(self.filled)`, as they are read before it runs; lending a part of it, `self.look(&self.names)`, stays refused.

### Text formatting

An f-string formats a value after `:`, as Python does: `[[fill]align][+][0][width][,][.digits][kind]`.

```python
f"{pi:.2f}"      # 3.14          f"{n:,}"       # 1,234,567      f"{n:012}"    # 000001234567
f"{name:>6}"     #    Ada        f"{name:*^9}"  # ***Ada***      f"{255:x}"    # ff
f"{ratio:.1%}"   # 25.6%         f"{x:+.1f}"    # +3.1           f"{big:.2e}"  # 1.23e+04
```

`<`, `>` and `^` align in `width` (numbers go right, the rest left), `0` pads a number with zeros, `+` writes the sign of a positive number, `,` groups digits by three. The kinds are `d`, `x`, `X`, `b`, `o` for integers and `f`, `e`, `%` for numbers; digits after `.` without a kind mean `f`. A format that does not fit the type of its value is a compile error. The formatting itself is written in Hesychia, in the prelude.

### Smaller rules

Inside `()`, `[]` or `{}`, a line goes on to the next ones, indented as you like, with a last `,` if you want one; what follows the closing bracket is still on the same line, as in `) -> i64:`. A text, f-strings included, stays on its line.

`deallocate(b)` takes the value out of a `heap[T]` and gives its memory back, the reverse of `allocate(x)`; `&b` lends what a `heap` holds where a `&T` is expected. An enum's type parameters can have bounds (`enum Tree[T: Order]`). `x = f(x)` can move `x` in a loop, since it is filled again. `while True:` without a `break` counts as never ending, so a function may end with one. A `comptime` constant can be a `char` (`comptime QUOTE: char = '"'`), or a variant without fields of an enum (`comptime MODE: Mode = Mode.Safe`), which `comptime if` compares with `==` and `!=`.

A value can be moved inside a loop when the loop is left right after, by `return` or `break`, with no `continue` in between. A value given back later (`t = "x"` after `t` was moved) counts only on the ways that reach it: a loop may take no turn, a `break` or a call that raises may leave before. So after `t = check f(t)` in a `try`, the `except` clauses find `t` moved when `f` raised (`managed` gives `f` a copy when `t` is read there), and in a loop that goes on after the error the move is refused. A value given where an `Optional[T]` is expected is converted to `T` first, as `managed` converts. A parameter's name cannot be declared again at the top of its function. `_` discards a value wherever a name would bind it (`a, _ = pair`, `for _ in range(3)`, `const (x, _): (i32, str) = ...`), as often as needed, and `_ = f()` lets the result go at once; `_` is never read.

A local variable may take a prelude name (`sum = 0`). `for a, b in pairs:` takes each item apart, in a comprehension too (`[n for w, n in d.items()]`); `for w in ["a", "b"]:` goes over a list written in place; `for k in d:` goes over the keys of a `dict` and `for x in s:` over a `set`, in the order they were added and without copying them (`manual` writes `&d`), and neither changes them; a loop over a temporary, `for w in s.split():`, owns it. A struct whose fields are all private is built empty with `S()`, which is how `dict` and `set` start.

Blocks, brackets, operators before a value and types nest up to 200 levels deep, and an expression chains up to 400 operations, as `a + b + c` chains two: past that, the compiler says where to cut it.

### Modules and imports

Only the parts of the standard library a program uses end up in its binary. A file is a module and a folder is a package, relative to the folder of the main file: `import shop.cart` reads `shop/cart.hsy` and makes its items available as `cart.name`, its types too, wherever a type is written (`cart.Item`, `fs.Stat`, `raises io.IoError`). As in Python, `from a import b` takes the module `a.b` when the module `a` has no item `b`, or when there is no module `a`, only a folder of modules (`from offsec import cyclic`). Imports may be circular. A `comptime` constant may be made from those of an imported module (`shapes.BASE`, or `BASE` with `from shapes import BASE`), but not from one of a module that imports its own in return: the constant goes in a third module.

What a module of a package takes with `from` from another module of the same package is reachable through it too, under the name it gives it: with `from parts import Square` in its `src/lib.hsy`, the package `shapes` offers `shapes.Square` beside what `lib.hsy` defines. Names from the standard library or from another package stay in the module that imports them.

Everything is public unless marked `priv`, which limits it to its file.

### comptime

```python
comptime BLOCK: size = 256 * 4

comptime if target.os == "windows":
    extern fn GetTickCount() -> u32
else:
    extern fn clock() -> i64

comptime assert(size_of[u64]() == 8, "u64 must be 8 bytes")
```

A `comptime fn` runs in the compiler, on values and on types. It can declare variables, assign them, loop with `while` and `for ... in range(...)`, branch, recurse and call other `comptime fn`s; it cannot reach the system. It takes and gives numbers, `bool`s, texts, cases of enums and types. Whole numbers are exact in between, and a variable, a parameter or a result with a written type holds what that type can: 1 given to an `f64` is 1.0, and 260 in a `u8` is refused. Its value replaces the call, in code as in types, with the type the function declares:

```python
comptime fn fact(n: i64) -> i64:
    if n <= 1:
        return 1
    return n * fact(n - 1)

comptime fn row(R: type) -> type:
    if R == dict:
        return dict[str, str]
    return vector[str]

manual fn load[R](f: &File) -> vector[row(R)]:
    comptime if R == dict:
        ...
    else:
        ...
```

`R == dict` holds for any `dict`, `R == dict[str, str]` for that type only. A generic type without its arguments can be given to a type parameter, as in `csv.load[dict](f)`, for `comptime` code to test. `item(T)` is the type of what `T` holds, and `panic("...")` stops the compilation with its message, reported where the call is written. A generic function whose signature uses a `comptime fn`, or whose body tests its type parameters, is checked for each set of types it is called with. A `comptime fn` that runs more than a million steps is stopped. Defaults may be `None` for an `Optional` parameter.

A field can have a default, known when compiling: with `retries: i64 = 3`, `Options(source="a")` leaves it at 3; so can a field of an enum's case, `Build(jobs: i64 = 4)`.

`comptime for f in fields(T):` runs its body once for each field of the struct `T`: there `f.name` is the field's name, `f.doc` the comment lines right above it, `f.has_default` whether it has a default, `f.decorator("short")` the text of `@short("v")` above it (`""` without one; `@short` is the one decorator a field takes), and `field(x, f)` that field of `x`, which is how `json` and `args` read any struct. `comptime for v in variants(T):` goes over the cases of an enum, with `v.name` and `v.doc`; there `fields(v)` are the fields of the case, `empty[T](v)` a value of that case, `is_case(x, v)` whether `x` is that case, and `field(x, f)` a field of `x`, which must be of that case (test it with `is_case` first). `doc(T)` is the comment above `T`. `empty[T]()` is the value a `T` starts with (`0`, `False`, `""`, `[]`, `None`, a struct of them, a field with a default starting with it), and `is_struct(T)`, `is_enum(T)`, `is_int(T)` (any integer type, `size` included), `is_float(T)`, `is_optional(T)`, `is_ordered(T)` (it has `Order`) `is_shown(T)` (it has a `show` of its own) and `is_writable(T)` (an f-string can write it) test a type in a `comptime if`. A type parameter can have a default, `fn load[T = Value](...)`, used when a call neither gives the type nor shows it by its arguments. `T.checked(x)` converts to the number type `T` stands for. In `manual`, a value with nothing to release can be lent where it is computed, `min(&(a + b), c)`.

`embed("data/help.txt")` places a file's text in the program when compiling, and `embed_bytes("logo.png")` its bytes as a `vector[u8]`; the path is written as a text, from the folder of the file the call is in. `source()` is that file's own text, as it was compiled; `file_name()` its path in the project (`src/main.hsy`, or `tool.hsy` for a lone file) and `line()` the line of the call, as an `i64`.

Only the selected branch of a `comptime if` is type-checked. `target` describes the machine the program is built for (see `--target`): `os` (`linux`, `windows`, `macos`), `arch` (`x86_64`, `aarch64`, `riscv64`), `env` (`gnu`, `musl`, or empty on macOS), `pointer_bits`, `endian` and `debug`.

## Standard library

The standard library is written in Hesychia, in `stdlib/`, and built into `hsy`: nothing is fetched. `io` and `thread` are standard modules: `from io import print`, or `import io` and `io.print(...)`; `print`, `spawn` and a few others are provided by the compiler itself. The prelude, `stdlib/prelude.hsy`, is loaded with every program and its public names need no import; it adds methods to `str` and `vector` with `extend str:` / `extend vector[T: Order]:` blocks, which only the standard library may write.

The modules share their words: `load` and `dump` for formats, `read` and `print` for text, `sys_` for direct system calls, `to=` for where writing goes, `end=` for where reading or writing stops, `unit=` for durations, options as enum variants (`time.Unit.Ms`, `fs.Mode.Write`). Each module works on Linux, macOS and Windows.

### Prelude

| Prelude | |
|---|---|
| `str` | `bytes()` (the UTF-8 bytes, as a `vector[u8]`), `byte_slice(start, end)` (the text between two bytes, as `byte` and `byte_len` count, each at the start of a character), `kebab_case()` (`"DryRun"` is `"dry-run"`, as `args`, `json` and `csv` name the cases of an enum), `starts_with`, `ends_with`, `find` (a character position), `strip()` and `strip(side=Side.Start)` or `side=Side.End`, `split(sep)` and `split()` on spaces, `replace`, `upper`, `lower` (Unicode, as Python: `"straße".upper()` is `"STRASSE"`), `sep.join(parts)`, `s[a:b]` by characters, `part in s` |
| `vector` | `contains`, `find`, `count`, `reverse`, `extend`, `sort` (stable; whole numbers by their bytes, a radix sort, the rest by merging), `v[a:b]` (a copy), `x in v`; `swap(i, j)` is the compiler's |
| `dict[K, V]` | `d = dict[str, i32]()`, `d[k] = v`, `d[k] += 1`, `k in d`, `len(d)`, `get`, `remove`, `clear`, `keys`, `values`, `items`, in the order entries were added; a missing key in `d[k]` stops the program; a literal `{"a": 1, "b": 2}` builds one, and `{}` an empty one where its type is known; f-strings write it `{'a': 1}` |
| `set[T]` | `add`, `remove`, `in`, `len`, `clear`, `values`, `union`, `intersection`; a literal `{1, 2}` builds one; f-strings write it `{1, 2}`, or `set()` when empty |
| `Secret[T]` | A key, a token or a password kept out of sight: `Secret(text)` holds a `str` or a `vector[u8]` (another type is a compile error); `print` and f-strings show `***`, so it never lands in a log by mistake; `==` compares in constant time; its bytes are overwritten with zeros when it is released, in a way the C compiler keeps. `s.revealed` reads it, a word easy to look for in a review. Only the bytes it holds when released are overwritten: a copy made with `.copy()`, or left behind when a text grew, is not |
| functions | `min(a, b)` and `min(v)` (`None` for an empty vector), the same for `max`, `sum(v)`, `sum(v, start)`, `push_utf8(&mut bytes, code)` (the UTF-8 bytes of the character `code`, added to `bytes`) |
| lists | `sorted(v, by="", reverse=False)` (a copy, stable both ways), `unique(v, by="")` (the first of each, in their order), `tally(v, by="")` (a `vector[(T, size)]`, the most frequent first; with `by`, the first item of each value of the field stands for the others), `group(v, by)` (a `dict[str, vector[T]]`, by the text of the field), `batches(v, count)`. `by` names a field of a struct, or a key of a `dict[str, V]`: a number (NaN last), a text, a `bool`, a `char`, an enum whose cases carry no data (in the order they are declared), a type with `Order`, or an `Optional` of one (`None` first). One that does not exist, or cannot be compared, stops the program |
| `show` | `show(value, to=stdout, width=60)` writes a list of structs, dicts or lists as a table (cells cut at `width` characters, 0 for no limit, control characters as spaces), a struct or a dict a field to a line, a `vector[u8]` in hexadecimal and text, any other list an item to a line; a struct with a `show` of its own is written by it |
| `ask` | `ask[T](prompt="", default=None, hidden=False)` reads a text, a number, a `bool` or an enum on the input, again until it fits; Enter alone gives `default`. Once the input has ended, `default`, or `IoError` without one or after an answer that did not fit |
| `progress` | `progress(done, total, label="")` draws a bar on the errors, ten times a second at most, with the time left; where they are not a terminal, one line at the end. One bar at a time: another `total`, or a smaller `done`, starts another |
| `diff` | `diff(old, new)` compares two texts by lines, or two lists by items as `print` writes them, and gives a `Diff`: `lines` (each `added`, `number` from 1 and `text`), `same()`, and `f"{d}"`. The fewest lines up to 1000 differences, close to it beyond |
| `between` | `between(text, start, end)` gives what is between the first `start` and the next `end`, or `None`; `""` stands for the beginning, or the end |
| conversions | `i64("42")`, `u8(s)`, `f64("2.5e1")`... raise `ParseError`, with the `text` read and a `reason` (`not a whole number`, ``too large for `u8` ``); spaces around are allowed; `i64(text, base=16)` reads another base, from 2 to 36, where `0x` (16), `0o` (8) or `0b` (2) may start the digits: `u64("0x401000", base=16)`; `str(x)` writes `x` as `f"{x}"` does |

### `io`

`print(text, end="\n", to=stdout)`; `read(f, end="\n")` up to `end` (`end=""` reads everything), `None` once nothing is left; `read_bytes_until(f, end="\n", keep=False)` reads raw bytes up to `end`, for a binary stream, raising `IoError` if the stream ends before a non-empty `end`; `input(prompt)`; `flush(f)`, `close(f)`; `shutdown(f)` half-closes a connection in both directions, so a read blocked on it in another thread ends at once (nothing for a file or stream); `stdin`, `stdout`, `stderr`; `File`, `IoError`. `sys_number(f)` gives the number the system knows a file by, for a C function that takes one. In `manual` only: `sys_write(f, &bytes)`, one system call giving how many bytes went out, and `sys_read(f, n)`

### `fs`

`load[T](path)` gives what a file holds: its text by default (UTF-8, UTF-16 or Windows-1252, as `csv.decode`), or a `T` read in the format of its name, `.json`, `.toml`, `.yaml`, `.yml` or `.csv`, by the `parse` of that module. `T` is anything `json.parse` reads; a `.csv` gives a `vector` of structs, of `dict[str, str]` or of `vector[str]`, cut at the separator `csv.guess_sep` finds. `save(path, value)` writes one, as `write_bytes` does. The format being known only when the program runs, a type it cannot hold raises then. Everything wrong raises `IoError`, whose `reason` says where: `line 3: ...`, `users[2].age: missing`.

`open(path, fs.Mode.Write)` (`Mode.Read` by default, `Mode.Write`, `Mode.Append`, and `Mode.Create` for a new file, refused if anything is already at its path, a link included) for an `io.File` closed at the end of its scope; `exists`; `kind(path, fs.Kind.Dir)` with `Kind.File`, `Kind.Dir`, `Kind.Link`; `extension(path, "csv")`; `join("data", "sales.csv")`, `parent(path)` (`"."` for a name alone), `name(path)`, `stem(path)` (the name without its extension), with `/`, and on Windows `\` too, as separators; `list_dir` (paths, such as `data/sales.csv`); `make_dir(path, parents=False, mode=0o755)`, where `parents=True` creates the missing folders along the path and takes a folder already there, as `mkdir -p`, and `mode` sets the permissions of the folder (less the umask; none on Windows); `rename(old, new)`, which replaces a file already at `new` on every system; `remove(path, recursive=False)`.

Bytes: `read_bytes(path)` gives the whole file, and `read_bytes(path, limit=n)` raises `IoError` for a file larger than `n` bytes, as one from outside can be of any size; `write_bytes(path, &bytes)` (with `overwrite=False`, only a new file: one already there, or made meanwhile, raises `IoError` and is kept) writes atomically by default: to a new file beside it, written to the disk, given the old file's permissions, then moved over it (through a link, onto its target), so a reader always sees a whole file, old or new; `atomic=False` writes in place.

`write_unique(path, &bytes)` writes a new file at `path`, or at `stem_1.ext`, `stem_2.ext`... when the name is taken (`archive.tar_1.gz`, `README_1`), and gives the path written: it always writes a new file, as the name is taken by the system in one step, and is atomic as `write_bytes`; after 10,000 names taken it raises `IoError`.

For names and paths taken from outside (a URL, an HTTP header, an archive), where `../../.bashrc` would write outside the folder: `sanitize_name(text)` makes a plain file name, valid and staying in its folder on every system, by replacing with `_` control characters, `/ \ : < > " | ? *`, the Unicode controls that reverse the reading order, and a leading `.`, ` ` or `-`, dropping trailing dots and spaces, prefixing Windows device names (`CON`, `NUL`, `COM1`...) and cutting to 255 bytes (`ascii=True` replaces every non-ASCII character too, `fallback=` names what an empty result becomes; the extension is left for the caller to judge); `join_within(folder, path)` joins and raises `IoError` if the result would leave `folder` (`..` above it, an absolute path, a drive), keeping subfolders, with `/` and `\` separators on every system: it checks the text of the path only (links inside `folder` are followed as they are).

`stat(path)` gives a `Stat`: `size` (a `u64`), `kind`, `modified`, `accessed`, and `changed` (Unix ctime) and `created` as `Optional`s, `None` where the system does not record them (no `changed` on Windows, no `created` on some Linux file systems); dates are seconds as `time.timestamp()` gives, and `follow=False` describes a link itself; `mode` holds the permissions (`None` on Windows).

`set_mode(path, 0o755)` sets the permissions, through a link on what it leads to; Windows has `0o666` and `0o444` only, on files, and any other `mode` raises `IoError` there. `link(path, to="releases/42")` makes a symbolic link, `to` read from the folder of `path` unless absolute, and raises if anything is at `path`; Windows allows it in its developer mode or to an administrator, and raises otherwise. `read_link(path)` gives where a link leads, as written. `remove` removes a link, never what it leads to.

`map(path)` maps a file into memory as an `fs.Map`: `m[i]` reads byte `i`, `len(m)` counts the bytes, `m.bytes(start, end)` copies some out; the system reads a part of the file only when it is used, so a file of several gigabytes costs nothing until it is read, and a write changes the program's copy, never the file; `m.share()` is another `Map` of the same bytes, the mapping kept until both are gone.

`attached(name)` maps a file `attach` wrote into the program (a `[[bin]]` of `hesychia.toml`), by its name, as `map` does; a name it was not built with raises `IoError`, listing those it was (on macOS, its bytes are read-only);

`copy(source, dest)` copies a file with its permissions, in one step, refusing a `dest` that exists unless `overwrite=True`, and a folder with `recursive=True`; `find("data/**/*.csv")` gives the paths a pattern matches, sorted (`*` any text, `?` one character, `**` any number of folders; as in a shell, names starting with `.` only match a pattern that starts with `.`, and `**` neither enters hidden folders nor follows links); `temp_file()` and `temp_dir()` give a `Temp`, made under a random name in the system's temporary folder, readable by its owner only, whose `path()` gives where it is, removed with all it holds at the end of its scope

### `math`

`sqrt`, `floor`, `ceil`, `round`, `abs` (integers and reals), `sin`, `cos`, `tan`, `atan2`, `log(x, base=e)`, `exp`, `is_nan`; `pi`, `e`, `inf`, `nan`; powers are `x ** y`

### `stats`

`mean(v)`, `median(v)`, `quantile(v, 0.9)` (from 0 to 1, in proportion between two values, as numpy does), `deviation(v)` (the standard deviation, `v` being a sample; `whole=True` when it holds all there is), `correlation(a, b)` (Pearson's, from -1 to 1) and `winsorized_mean(v, cut=0.05)` (the values under the quantile `cut` or over `1 - cut` counted as these quantiles: extremes weigh less, and none is left out). They take a `vector` of whole numbers or floats, leave it as it is, and give an `f64`. No value, a NaN among them, or a question without an answer (the correlation of a series that does not vary) raises `StatsError` (`reason`)

### `u256`

`U256`, a whole number from 0 to 2^256 - 1, for amounts, identifiers and keys wider than `u128`. `U256.of(n)` makes one from a `u128`, `U256.parse(text, base=10)` from a text as `u128(text, base)` does (raising `ParseError`), `U256.from_bytes(data, order)` from 32 bytes at most in a `binary.Order` (raising `BinaryError`), and `U256.max()` is the largest. `+`, `-`, `*`, `//` (or `/`, the same) and `%` stop the program when the result does not fit or the divisor is zero, as on `u128`. It is copied like a number, compared with `==` and `<`, can be the key of a `dict`, and f-strings write it in decimal. `x.to_bytes(order)` gives its 32 bytes, `x.to_u128()` the same number, or `None` when it is too large

### `archive`

Reads and writes `.tar`, `.tar.gz` (`.tgz`) and `.zip` archives, the format taken from the end of the name. `create(path, source)` packs a file or a folder under its own name, with its permissions, dates and links, and gives how many files; `list(path)` gives the entries (`path`, `kind`, `size`, `modified`, `target` for a link); `extract(path, into, overwrite=False, limit=LIMIT)` writes them in the folder `into`, made if needed, and gives how many files.

An archive is read and checked whole before anything is written. `ArchiveError` (`path`, `reason`) refuses an entry that would leave the folder (an absolute path, `..`), a link that may lead out of it, an entry behind a link, a device, a file already there without `overwrite=True`, and more than `limit` bytes (`LIMIT`, 1 GiB) once uncompressed. The checksums of a `.zip` are read as its files are written, so damaged content can leave the files before it. The bits set-user-id, set-group-id and sticky are left out. On Windows, where a program may not make links by default, `extract` refuses an archive that holds one; `list` reads it.

Read: tar in its ustar, GNU and pax forms, zip and zip64, stored or deflated. Refused: encrypted zips and other compressions. A `.zip` written holds at most 4 GiB and 65,534 entries: `.tar.gz` has no such bound. The archive is held in memory.

`compress(data)` gives bytes in the gzip format, and `decompress(data, limit=LIMIT)` reads gzip and zlib.

A program that uses it, or `http`, is linked with zlib (`-lz`): `zlib1g-dev` on Debian and Ubuntu, `zlib-devel` on Fedora, in macOS already, `mingw-w64-x86_64-zlib` in MSYS2.

`backup(source, into, keep=0)` packs `source` as `<into>/<name>-<date in UTC>.tar.gz` and gives that path; `into` is made if needed, and left out of the archive when it is in `source`. With `keep`, the oldest files of `into` named exactly so are removed once the new one is written, never the new one; by default none is.

### `time`

`now()` gives an `Instant`; `elapsed(start)`, `sleep(x)` and `timestamp()` count in seconds unless `unit=` is another `time.Unit`: `H`, `M`, `S`, `Ms`, `Us`, `Ns` (`unit.nanoseconds()` gives its length); `date(t, zone=Zone.Utc)` gives a `Date` written `2026/11/16 00:06:00`, in UTC or, with `Zone.Local`, where the computer is, summer time counted (the rules of that date, or on Windows those the system applies today). `format(t, "yyyy-mm-dd HH:MM:SS", zone=Zone.Utc)` writes one as asked: `yyyy` or `yy`, `mm` or `m`, `dd` or `d`, then in capitals `HH`, `MM` and `SS` or one letter for no zero in front, every other character as it is; other counts of these letters, or `Y` and `D` in capitals, raise `TimeError`.

`parse(text)` gives the timestamp of a date as files write them: `2026-12-23`, `2026/12/23 09:53`, `2026-12-23T09:53:07.250+02:00` (UTC when it says no offset); `parse(text, format="dd/mm/yyyy")` reads `23/12/2026`, as `format` says it is written (`yyyy` or `yy`, `mm` or `m`, `dd` or `d`), a time after it still read; anything else, or a day that does not exist, raises `TimeError` with a `reason`. `days_to(year, month, day)` counts the days from 1 January 1970

### `mem`

`collect()` releases now the cycles of `shared` values that nothing holds any more, those of this thread; they are released without it, so it is for a program that wants to choose when. In a `drop`, it does nothing. In Python it is `gc.collect()`, for the whole program.

Arenas for `manual`: `a = mem.arena(page=65536)` takes memory from the system in pages (`mmap`, `VirtualAlloc` on Windows). `a.put(value)` moves a value in and gives a `mem.Ref[T]` to it; `a.bytes(count, align=16)` gives a `Ref[u8]` of `count` bytes; a request larger than a page gets a page of its own. `a[r]` reads and writes the item (writing needs a `mut` arena), `a[r, i]` item `i`, `r.len()` the number of items, `r.copy()` a second `Ref` to the same place, `ptr(&mut a[r])` its address for C. Each use checks `r`: a `Ref` from another arena, or from before the last `reset`, or an item number past the end stops the program. `a.reset()` releases the values put in, newest first, and gives back every page but the first; the end of the arena does the same and gives back the rest. `used()` and `reserved()` count bytes

### `os`

`args()`, `env(name)`, `secret(name)` for a key or a token, as an `Optional[Secret[str]]`, then taken out of the environment (its text overwritten with zeros, so that `/proc/<pid>/environ` no longer shows it on Linux, and the variable removed, so that the programs started by `run` and `output` do not inherit it; a second `secret(name)` gives `None`), or left there with `keep=True`; `set_env(name, value)` for the program and the programs it runs after, `cwd()`, `run(["git", "status"])` giving the exit code, its output going where the program's goes; `output(["git", "status"])` gives an `Output`: `code`, and the bytes it wrote, `out` and `err`, read apart (`str.from_any_bytes(o.out)` for a text). Both take `cwd=` for the folder the program runs in, and raise `IoError` when it does not exist or the program cannot start (`no such program`); `exit(code)`; `run` and `output` take `input=` too, the text the program reads as its input (`os.output(["sort"], input=text)`), this program's input by default, and `timeout=`, the seconds it has, 0 (the default) for no limit: past them the program and those it started are stopped, and `IoError` is raised with the reason `timed out`, what it had written being lost (on Linux and macOS it runs in a process group of its own, which a program that leaves its group escapes; `run` lends it the terminal meanwhile, for its input and Ctrl-C); `which("git")` gives the path of the program `run` would start, `None` when it is not on the `PATH`

`start(command, cwd=, merge_errors=False)` starts a program and goes on without waiting: a `Process`, whose `input` and `out` are `io.File`s (`print("1 + 1", to=p.input)`, `io.read(p.out)`), its errors going where this program's go, or into `out` with `merge_errors=True`. `p.is_running()`; `p.close_input()`, for a program that reads its input to the end; `p.wait(timeout=0.0)` closes the input, waits and gives the exit code, or raises `IoError` (`timed out`) and leaves the program running; `p.stop(grace=5.0)` asks the program to end (SIGTERM, Ctrl-Break on Windows), ends it after `grace` seconds with those it started, and gives its exit code (143 for SIGTERM, 137 when it had to be killed, on Linux and macOS); `p.read_some()`, in `manual`, gives the next bytes of `out` as soon as there are some. A program still running at the end of the scope of its `Process` is stopped the same way, and on Linux one started by the main thread also ends if this program is killed. Read `out` before `wait`: a program waits for a reader once it has written what the system holds (64 KiB on Linux). A program that writes to a pipe rather than a terminal often keeps its text until it ends or has a few KiB of it, C programs with `printf` first: `python3 -u` or `stdbuf -o0` make some write at once. It runs in a process group of its own: Ctrl-C reaches this program alone, and it cannot read a password from the terminal. Once a program was started, writing to one that has ended fails instead of ending this program with SIGPIPE.

`stopping()` says whether this program was asked to stop, by SIGTERM (Docker, systemd) or Ctrl-C, for a loop that finishes what it does: `while not os.stopping():`. From its first call on, neither ends the program at once, but a second Ctrl-C does; a wait under way goes on until its end, so keep `time.sleep` and `timeout=` short there

### `term`

For programs that answer each key: `key()` gives the next key as soon as it is pressed, without Enter and without showing it (Enter is `"\n"`, Ctrl-C `char(3)` rather than the end of the program); `key(timeout=0.3)` gives `None` once the wait is over, in seconds unless `unit=` is another `time.Unit`. When the input is not a terminal, its next character is read, `None` once it has ended. `clear()` clears the screen, on Windows too

### `random`

`int(low, high)`, `float(low, high)` (0 to 1 by default), `item(v)`, `shuffle(v)`, `seed(n)`, from a generator each thread keeps (xoshiro256**, seeded by the clock); `sys_bytes(n)` asks the system for unpredictable bytes, for keys and tokens

### `crypto`

Through OpenSSL's libcrypto, tried by many eyes against timing and other side channels, rather than written again; `Keccak256` and Argon2 (`stdlib/crypto/argon2.hsy`) alone are written in Hesychia, OpenSSL having them only since 3.2. `hash(data, Algo.Sha256)` gives the digest of bytes (`Algo.Sha256`, 32 bytes; `Sha384`, 48; `Sha512` and `Blake2b`, BLAKE2b-512, 64; `Keccak256`, 32, the hash of Ethereum and the chains built like it, which is not the later SHA3-256), `hash_file(path, algo)` that of a file read a mebibyte at a time, so a model or a dataset of several gigabytes is hashed without being held in memory (raising `IoError`); `binary.to_hex` writes a digest as checksums are published. `hmac(key, data, algo)` gives the tag only the key's holders can make, to sign and check webhooks and API calls.

`encrypt(data, key, cipher=Cipher.Aes256Gcm)` encrypts bytes with a key of 32, a `Secret[vector[u8]]` from `random_key()`, and `decrypt(sealed, key, cipher=...)` gives them back; `Cipher.ChaCha20` is ChaCha20-Poly1305. The result is the nonce (12 bytes, drawn at random for each call), the encrypted data and the tag (16 bytes), as other libraries take them once cut there. `decrypt` raises `CryptoError` for another key, another cipher, or data changed by one bit. A key serves for 2^32 calls at most.

`hash_password(password)` gives the text to keep in place of a password, `$argon2id$v=19$m=65536,t=3,p=4$...`, with its salt, and `check_password(password, stored)` whether a password is the one it was made from; it reads the texts of any Argon2id library, with their own settings (4 GiB at most), and raises `CryptoError` for another text. `password_key(password, salt)` makes a key for `encrypt` from a password, the same each time for a salt (8 bytes at least, `random.sys_bytes(16)`, kept beside the data, not secret). The settings are the second set of RFC 9106: 64 MiB and about 0.1 s on four cores in a release build, ten times that in debug, for each password, on purpose.

`new_key(Curve.Ed25519)` makes a private key to sign data of any length: `sign_data(data, key)` gives a signature of 64 bytes, and `verify_data(data, signature, public)` says whether it holds, `public_key(key, Curve.Ed25519)` giving the public key, 32 bytes. `sign` and `verify`, on digests, are for the other curve.

`new_key(Curve.Secp256k1)` makes a private key, a `Secret[vector[u8]]` of 32 bytes, on the curve of Bitcoin, Ethereum and the chains built like them; `public_key(key, curve)` gives its public key, 65 bytes (4, then the two coordinates of a point); `sign(digest, key, curve)` signs a digest of 32 bytes, and `verify(digest, signed, public, curve)` says whether a signature holds. A `Signature` is two `U256`, `r` and `s` (the lower of the two that would hold, as the chains ask), and `recovery`, from 0 to 3, which lets a reader find the public key from the signature. A key that is not one, or a digest of another length, raises `CryptoError` (`reason`); `verify` answers `False`.

`equal(a, b)` compares bytes in a time that does not depend on where they differ (lengths first, which are not secret): compare tags and tokens with it, never with `==`, which lets an attacker guess them byte after byte from the time an answer takes. A program that imports `crypto` is linked with `-lcrypto`, whose development files must be installed, as for TLS in `net`

### `scan`

Reads a text piece by piece, for parsers written by hand: `s = scan.over(text)` gives a `Scanner`; `s.eat("=")` takes a word if it comes next and says whether it did, `s.expect("=")` raises `ScanError` if it does not, `s.next_is(word)` looks without taking, `s.peek()` and `s.next()` give the next character (`""` at the end), `s.skip_space()`, `s.take_while(scan.Class.Digit)` (`Digit`, `HexDigit`, `Letter`, `Word`, `Space`, all ASCII), `s.take_until("*/")` (the word is left to come), `s.take_except(",\n")` (characters not among those), `s.mark()` then `s.since(mark)` for what was taken between, `s.rest()`, `s.at_end()`; `s.line()` and `s.column()` count characters from 1, and `s.error(reason)` or `s.error_at(mark, reason)` make a `ScanError` with them. `json` and `csv` are written with it

### `csv`

`load[vector](f, sep=",")` to rows of fields, `load[dict](f)` to a `dict` per row keyed by the header; `load[User](f)` to a `User` per row, each field from the column of its name (a text, a number, a `bool` written `true`/`false`, a `managed enum` by the word of its case, or an `Optional` of them, an empty cell being `None`; other columns are passed over); `parse[vector](text)`, `parse[dict](text)` and `parse[User](text)` read a text the same way; `dump(rows, to=stdout)` writes any of them, structs with their field names as the header, and `to_text(rows, sep=",")` gives the text; `CsvError` has the `line`, the `column` at fault (or `""`) and a `reason`.

`tidy(bytes)` reads a file as spreadsheets export it, into rows of fields, the column names first: it finds the encoding (`decode`: UTF-8, UTF-16, or Windows-1252 as Excel writes) and the separator (`guess_sep`: `,`, `;`, a tab or `|`), takes off the spaces around cells, names the columns that have no name or share one, and, unless the separator is a comma, writes `12,5` as `12.5`

### `sql`

Reads the rows of an SQL export (`pg_dump`, `mysqldump`, SQLite's `.dump`), without a database: `parse(text, null="")` gives a `dict` from each table's name to a `vector[vector[str]]`, its column names then its rows, as `csv.parse[vector]` gives a CSV file. It reads `CREATE TABLE`, `INSERT ... VALUES` and `COPY ... FROM stdin`; a cell is the text of its value, `null` for NULL. Keys, types and links are left out, and the other statements passed over (`UPDATE`, `DELETE`, `ALTER TABLE`). What it cannot read raises `SqlError`, with the `line` and a `reason`, rather than lose rows

### `json`

`parse[User](text)` reads a text as a struct, as `csv.parse` does, and `to_text(user, indent=0)` writes one: each field from the key of its name. A field is a text, a number, a `bool`, a struct, a `vector`, a `dict` from texts, an `Optional` (absent or `null` is `None`) or a `Value`, and a `managed enum` is the text of its case (`Mode.DryRun` is `"dry-run"`); an absent key gives the field's default, and is refused when it has none; keys that name no field are passed over; `parse[vector[User]](text)` reads a list. `load[User](f)` and `dump(user, to=stdout, indent=0)` do the same with a file. `to_value(user)` gives the `json.Value` of anything it writes, and `from_value[User](value)` reads one. Without a type, `parse(text)` and `load(f)` give a `json.Value` (`Null`, `Bool`, `I64`, `U64`, `Number`, `Text`, `List`, `Object`): a number written without point nor exponent is an `I64`, exact, as a 64-bit identifier needs, or a `U64` from 9223372036854775808, which only a `u64` holds (a smaller one is always an `I64`), and any other a `Number`, an `f64`; so is a whole number past 64 bits, which is then the nearest float. A `Number` is written with its point (`3.0`), and so reads back as one. `JsonError` says what is wrong, and where: `line` and `column` in the text (from 1), or, for a value that does not fit, `0` and a `reason` that starts with where: `users[2].age: expected a number`

### `toml`

`parse[Config](text)` reads a TOML 1.0 document as a struct, as `json.parse` does: each field from the key of its name, a table for a struct or a `dict`, an array for a `vector`, an absent key for the field's default, or `None` for an `Optional`, a `managed enum` from the text of its case; keys that name no field are passed over. `parse(text)` alone gives a `toml.Value` (`Text`, `Int`, `Float`, `Bool`, `Date`, `List`, `Table`, keys in their order), `load[T](f)` reads a file. Every form of TOML 1.0: the four kinds of strings, integers in decimal, hex, octal and binary, `inf` and `nan`, dates and times (as RFC 3339 text), arrays, inline tables, `[table]`, `[[array of tables]]` and dotted keys, and a key or table defined twice is refused. Values nest up to 256 levels deep, each part of a dotted key or a header counting as one. `TomlError` holds `line`, `column` and `reason` (`bin[1].path: missing` for a value that does not fit)

`to_text(value)` writes a struct, a `dict` or a `Value.Table` as TOML, and `dump(value, to=f)` into a file: each table under its `[header]`, a list of tables under `[[header]]`s, the tables inside other lists on one line. TOML has no `null`: a field that is `None` is left out, and a list that holds one raises `TomlError`, as do an integer over 64 bits and a value that is not a table. A field may be a `json.Value`, read and written as such.

### `sqlite`

A database in one file. `open(path, read_only=False, timeout=5.0)` gives a `Database`, closed at the end of its scope, its file made if there is none (`":memory:"` for none at all); `timeout` is how long, in seconds, a statement waits for another program that holds it. Links between tables (`REFERENCES`) are checked.

`db.create[User]("users", if_missing=False, key="")` makes a table with a column for each field, `NOT NULL` but for an `Optional`; `key` names the primary key, and one that is an `Optional[i64]` is numbered by SQLite when it is inserted as `None`. `db.insert("users", user)` adds a struct, or a list of them, all or none, and gives how many. `db.query[User](sql, values)` gives a `vector[User]`, each field from the column of its name (a column that names no field is passed over, a field with a default or an `Optional` may have none), and `db.query[i64](sql)` the values of a single column. `db.run(sql, values)` runs a statement and gives how many rows it changed; without values, it may run several, separated by `;`.

`values` never go into the text of a statement: a list fills its `?`, in order, and a struct its `:name`, by field. A value is a text, a number, a `bool` (0 or 1), bytes (`vector[u8]`), an enum without data (`team-lead`) or an `Optional`; a NaN and a whole number past an `i64` are refused.

`t = db.transaction()` starts a transaction, one at a time, which `t.commit()` keeps; when `t` goes away without it, as when an error is raised in between, nothing is kept. An error raises `SqliteError`, `code` being SQLite's number (5 for a database held elsewhere, 19 for a rule of the table that is broken), 0 for a value that does not fit.

A program that uses it is linked with the system's SQLite (`-lsqlite3`): `libsqlite3-dev` on Debian and Ubuntu, `sqlite-devel` on Fedora, in macOS already, `mingw-w64-x86_64-sqlite3` in MSYS2. `sql` reads the text of an export, without a database

### `yaml`

`parse[Config](text)` reads a YAML 1.2 document as a struct, as `json.parse` does; `parse(text)` alone gives a `json.Value`, which `json.to_text` writes as JSON; `parse_all[T](text)` gives every document, separated by `---`, those that hold nothing left out; `load[T](f)` reads a file. `to_text(value)` and `dump(value, to=stdout)` write a struct or a `json.Value`, the texts that another reader could take for something else (`no`, `1.10`, `12:30`) in quotes.

Read: block and flow collections, texts without quotes, in single or double quotes, after `|` and `>`, comments, anchors and aliases, merges (`<<`, the keys written beside it winning), `!!str`. Refused, by a `YamlError` with `line`, `column` and `reason`: other tags (`!vault`), keys after `? ` or that are collections, a key given twice, tabs that indent, whole numbers past 64 bits, more than 200 levels, aliases that copy more than a million values. Only `true` and `false` are booleans (`no`, `on`, `yes` are texts), and a number that starts with 0 (`0644`) stays a text, as YAML 1.1 and 1.2 give it two values. A value that does not fit has `0` for `line`, and a `reason` that says where: `services.web.ports: expected a list`

### `log`

`debug(message, fields={})`, `info`, `warning` and `error` write a line, `2026-12-27 15:40:12Z INFO import done rows=120`, the time in UTC, the fields being a `dict` of texts. `setup(level=Level.Info, form=Form.Text, to=stderr)` chooses, for the whole program, the least `Level` written (`Debug`, `Info`, `Warning`, `Error`), the form, `Form.Json` giving an object a line (`time`, `level`, `message`, then the fields, one named as these three taking a `_`), and the file, which may be closed after; a connection raises `IoError`. A line goes out in one system call: those of several threads do not mix. Control characters are written as escapes, `\n` for a line break, so that a text from outside cannot make a line of its own

### `thread`

`spawn`, `channel`, `scope`, `atomic`, `mutex`; `parallel for` and `select` are part of the language

### `net`

`connect(host, port)` for a TCP connection, an `io.File` read with `io.read` and written with `print(text, to=conn)`; `connect_tls(host, port, timeout=0.0, verify=True)` for one encrypted with TLS (1.2 at least, through OpenSSL), the same `io.File`: the server must show a certificate the system trusts for `host` (a name or an IP address), and a failure raises `IoError` with the reason (`certificate rejected: hostname mismatch`); `verify=False` takes any certificate, for test and self-signed servers, still encrypted but open to anyone on the way posing as the server. `authority=ca` trusts that certificate authority alone: only certificates it signed are taken (a lab, an internal service).

`listen_tls(host, port, certificate)` takes TLS clients as `listen` takes others, and `accept` gives their connections the same way; a client failing the handshake makes that `accept` raise, and the listener stays open. A thread may read a TLS connection while another writes to it, as with a plain one.

`certificate(name)` makes a `Certificate` (`cert` and `key`, PEM bytes, written with `fs.write_bytes`) with a new key: valid for `name` and `names=["127.0.0.1", ...]` (host names or IP addresses, each without a comma or a line break), signed by `signer=ca`, or by itself without one; `authority=True` makes a certificate authority, which signs others (give its `cert` to clients, keep its `key`); `days=30`; `key=net.Key.Ecdsa` (P-256), or `Key.Rsa` (3072 bits) for old clients. `load_certificate(cert_path, key_path)` reads PEM files and checks that the key goes with the certificate.

Only a program that uses TLS (`connect_tls`, `listen_tls`, `certificate`, `load_certificate`) is linked with OpenSSL (`-lssl -lcrypto`, and `crypt32` and `bcrypt` on Windows, where it is linked statically as everything else, about 5 MB), whose development files must be installed where it is built (on macOS, Homebrew's `openssl`, with `LIBRARY_PATH` and `CPATH` pointing to it); `SSL_CERT_FILE` names other trusted certificates; `listen(host, port)` for a `Listener` and `accept(listener)` for each client's connection; `udp(host, port)` for a `Socket`, `send(sock, data, host, port)` with the message as bytes (`"ping".bytes()` for a text, a payload as it is) and `receive(sock)`, giving the message's bytes and its sender as `"host:port"` (`str.from_bytes` reads a text).

IPv4 and IPv6; failures raise `IoError`. `connect`, `listen` and `udp` take `timeout=` in seconds: a wait that lasts longer (connecting, `accept`, a read, a write, `receive`) fails with the reason `"timed out"`; 0, the default, waits without limit

### `re`

Regular expressions in Python's syntax, on characters: `search(pattern, text)` gives the first `Match` or `None` (`m.group()`, `m.group(1)`, `""` for a group that took no part, `m.start()`, `m.end()`, and `m.named("year")` for a group written `(?P<year>...)`); `find_all(pattern, text)` the text of every match; `matches(pattern, text)` gives every `Match`, with its groups; `replace(pattern, text, new)`, where `\1` and `\g<12>` and `\g<year>` stand for groups; `split(pattern, text)`. A pattern may start with flags: `(?i)` ignores case (of ASCII letters in a range, of any single letter), `(?m)` makes `^` and `$` hold on each line, `(?s)` lets `.` take a line break. A pattern that cannot be read raises `PatternError` (`at`, `reason`). Matching takes a time in proportion to the pattern and the text: there are no backreferences or lookaround, a repeated group that can match nothing may stop elsewhere than in Python, `\d`, `\w`, `\s` and `\b` are ASCII, and `$` is the end of the text

### `url`

`parse(text)` gives a `Url` with `scheme`, a `Scheme`: `Scheme.Http`, `Scheme.Https`, `Scheme.Other("mailto")` for any other, in lowercase, or `Scheme.Relative` for a link written without one (`/about`, `//cdn.example.com/a.js`), and `scheme.name()` gives it as text; `user`, `host`, `port` (an `Optional`), `path`, `query` (a dict from each name to its values) and `fragment`, all decoded, and `raw_path`, the path as written when encoding `path` would not give it back (`/a%2Fb`, whose `%2F` is no separator; `""` otherwise), which `to_text` and `join` follow; `to_text(u)` writes one, encoding what needs it; `join(base, link)` resolves a link as a browser does; `encode(text)` and `decode(text)` turn `a b` into `a%20b` and back. A bad port raises `UrlError`; `encode_form(fields)` writes a `dict[str, str]`, or a `dict[str, vector[str]]` such as `query`, as `a=1&b=2` for a query or a form body (`http.post(address, url.encode_form(&fields).bytes())`), and `decode_form(text)` reads one back, `+` being a space

### `html`

Reads a page given as bytes (`vector[u8]`, as a file or a server gives it), whatever its encoding; what comes out is `str`, with `U+FFFD` for bytes that are not UTF-8 there. `tags(page)` gives every start tag in page order as a `Tag` with `name` and `attributes` (a `dict`), names in lowercase and values unescaped; an attribute written twice keeps its first value, one without a value has `""`; comments, closing tags, `<!DOCTYPE>` and the content of `script`, `style`, `textarea` and `title` give none. `attribute(tag, "href")` gives a value, in any case, or `None` when the tag does not have it; `srcset(tag)` the addresses of its `srcset` (`"a.png 1x, b.png 2x"` gives both; `data:` addresses keep their commas). `text(page)` gives the text a reader sees: tags removed, references unescaped, spaces gathered, a new line after a paragraph, heading, list item, `br`...; `script`, `style` and `template` are left out. `unescape(text)` reads `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` and numeric references (`&#47;`, `&#x2F;`); `escape(text)` writes `& < > " '` as references, safe in text and in a quoted attribute. Addresses come as written, often relative: `url.join` resolves them

`title(page)` gives the text of the first `<title>`, on one line, or `""`.

### `http`

`call[T](address, send=[], verb=None, key=None, ...)` asks an API that speaks JSON and gives its answer as a `T`: anything `json.parse` reads, a `json.Value` by default, or `str` for the text as it is. `send` is anything `json.to_text` writes, and makes the request a POST; without it (or with an empty list of texts) it is a GET; `verb` (`Verb.Get`, `Post`, `Put`, `Patch`, `Delete`) says otherwise. `key`, an `Optional[Secret[str]]` that is only borrowed, goes in `Authorization: Bearer`; the other options are those of `get`. One request is made, never repeated: only the program knows whether a second one is safe. A status outside 200 to 299, or an answer that does not fit `T`, raises `HttpError` with its `status` (`None` when no answer came) and the start of what the server said in `reason`.

HTTP/1.1 requests, written in Hesychia over `net`: `http://` through `net.connect`, `https://` through `net.connect_tls`, the certificate checked. `get(address)`, `delete(address)`, and `post(address, body, content_type="application/x-www-form-urlencoded")`, `put` and `patch` the same, with a body of bytes (`"q=1".bytes()`, `json.to_text(v).bytes()` with `content_type="application/json"`), give a `Response` with `status`, `headers` (a `dict`, names in lowercase, a header sent twice joined with `", "`, but `set-cookie`, one cookie per line, as its dates hold commas), `final_url` (the address after redirects) and `body`, bytes; whatever its status, an answer is a `Response`.

`status` is a `Status`: `Ok`, `Created`, `NoContent`, `MovedPermanently`, `Found`, `NotModified`, `BadRequest`, `Unauthorized`, `Forbidden`, `NotFound`, `TooManyRequests`, `ServerError`, `BadGateway`, `Unavailable`, or `Other(code)` for the rest, compared with `==` (`r.status == http.Status.NotFound`); `code(status)` gives the number. `header(response, "Content-Type")` gives a header in any case, or `None`; `media_type(response)` the type of the body without its parameters, in lowercase (`"text/html"`), or `""`.

`headers={"Authorization": f"Bearer {key}"}` adds headers to a request, replacing `User-Agent` or `Accept` when named so; `Host`, `Content-Length`, `Transfer-Encoding`, `Connection`, `Content-Type` (given by `content_type=`), `Cookie` (from the session) and `Accept-Encoding` are written by `http` and raise `HttpError` when given, as do a name that is not one and a value holding a line break; a redirect to another server (host, port or scheme) drops `Authorization` and `Proxy-Authorization`.

Options, the safe ones by default: `timeout=10.0` seconds for connecting and each wait; `redirects=5` followed (relative ones too; `0` gives the redirect itself; past them, an error), a 303, and a 301 or 302 after a POST, going on as a GET without the body, as browsers do; `limit=` 50 MiB of body at most; `verify=False` to take any certificate. Bodies of a length, sent in chunks or until the connection closes are read; the headers may take 64 KiB at most; a `1xx` answer before the real one is skipped; answers are asked for compressed by gzip and `body` holds them uncompressed (`limit` counts the uncompressed bytes, and `Content-Encoding` and `Content-Length` leave `headers`), but with a `Range` header or `post_stream`, where they are asked for as they are.

`post_stream(address, body, ...)` takes the options of `post` and gives a `Stream` as soon as the headers have come: `status`, `headers`, `final_url`, and `line()`, the next line of the body as the server sends it, without its end, or `None` after the last. There `timeout` limits each wait and `limit` the length of a line, so that an answer may last as long as it needs; a body cut before its end raises `HttpError`. The connection closes with the `Stream`.

A request that gets no answer (no connection, a rejected certificate, a timeout, a body over `limit`, a broken answer, an address that is not `http://` or `https://`) raises `HttpError` with `url` and `reason`.

`Session()` shares a connection and cookies between requests, as a browser does between pages: `session.get(address)`, `post`, `put`, `patch` and `delete` take the options of the functions; `session.headers`, a `dict`, holds headers sent with each request of the session (`session.headers["Authorization"] = f"Bearer {key}"`), those given to one request replacing them name for name, in any case; the connection to the last server stays open for the next request to it (sent again on a new one if the server had closed it; a server that has not answered within `timeout` raises, the request sent once), and `session.close()` closes it now. A connection opened with `verify=False` serves only the requests that give `verify=False` too.

Cookies a server sets go back to that host only (one whose `Domain` does not contain the host is refused), on the paths under their `Path`, over HTTPS only when `Secure` (which a cookie set over `http://` cannot be), until their `Max-Age` or `Expires` (in any of the date formats servers send), and live as long as the session, written nowhere; `session.set_cookie(host, name, value)` adds one found elsewhere, `session.cookie(host, name)` gives one or `None`. `get` and `post` alone keep the cookies set along their own redirects.

A program that uses `http` is linked with OpenSSL, as `net.connect_tls`, and with zlib, as `archive`.

The other side, for a program whose window is a page in the browser: `receive(conn, limit=52428800)` gives the `Request` that comes on a connection from `net.accept` (`verb`, `path` decoded, `query`, `headers`, `body`), or `None` if the client says nothing, and `respond(conn, body, content_type="text/html; charset=utf-8", status=Status.Ok, headers={})` answers it, one request a connection; a request that is broken or too large is refused with its status, and raises `IoError`. `is_local(request)` tells the program's own page from another site open in the same browser: refuse the requests it does not know. It is made for one machine, not to face the Internet

`page(address, ...)` takes the options of `get` and gives a `Page`: `url` after redirects, `title`, `text`, and `links` (of `a` and `area`) and `images` (of `img`, and every `srcset`) as whole `http://` and `https://` addresses, without their `#part`, each once, from the `<base>` of the page when it has one. A page that is not UTF-8 is read as Windows-1252. What is not a success, or not HTML, raises `HttpError` with its `status`.

`serv(answer, port, host="127.0.0.1", timeout=5.0, limit=52428800)` answers with what `answer(request)` gives: a `str` as HTML (escape what comes from outside), a `Response` as it is, `None` from an `Optional` as a 404, anything else as JSON. It answers one request at a time, on one connection each, and returns once `os.stopping()`. Connections that say nothing, as browsers open in advance, are set aside (`net.accept_speaking`, `net.Waiting`) and closed after `timeout`; a client that sends its request slowly does make the others wait. On this machine alone, requests that `is_local` does not know get a 403. When `answer` raises, the client gets a 500 with "Internal Server Error" and nothing more, and `log.error` writes the verb, the path and what was raised; a client that leaves or breaks the rules ends its own request only. No TLS: it is made for one machine or a trusted network.

### `args`

The command line read into a struct that describes it: `args.from_command_line[Options]()`. A field without a default is a word that must be given; one with a default (`retries: i64 = 3`) or an `Optional` is an option, `--retries 5` or `--retries=5`; a `bool` is a flag, `--verbose`; a `vector` takes the words left over; a `managed enum` takes the word of a case, `--mode dry-run` for `Mode.DryRun`, and the help lists them, `--mode <fast|dry-run>`; `dry_run` is `--dry-run`, and `@short("v")` on the line above a field adds the one-letter option `-v` for it (one letter or digit, each given once; `-h` is kept for help; the help shows `-v, --verbose`). With an enum each case is a command: `tool build --release` gives `Command.Build(release=True)`. The comments above the struct, its fields and the cases are the text of `--help`; a command line that does not fit writes why and ends the program with the code 2. `args.parse[T](words)` reads given words and raises `ArgsError` on a bad command line, as `json.parse` and `csv.parse` do; `args.help[T](program)` gives the help text

### `binary`

Numbers read from and written to bytes for parsing binary formats, where indexing past the end would stop the program: `read_u8`, `read_u16`, `read_u32`, `read_i16`, `read_i32` give an `i64`, `read_u64` a `u64`, at an offset and in an `Order` (`Big`: 0x1234 stored 12 34; `Little`: 34 12); `need(data, at, count)` and `slice(data, start, end)` check a block; `starts(data, at, "GIF89a")` and `find(data, byte, start, end)` never raise; `put_u16` / `put_u32` write over bytes and `push_u16` / `push_u32` add them, checking the value fits; `put_u64` / `push_u64` write a full 64-bit `u64` (an address), which always fits so they take no check; `entropy(data)` gives the Shannon entropy of bytes in bits per byte, from 0 (all the same) to 8 (compressed or encrypted data); `fill(byte, count)` makes a run of bytes (a NOP sled) and `pad(data, length, byte)` extends a buffer up to `length`. `to_hex(data)` writes bytes as lowercase hexadecimal (`"dead"`), and `from_hex(text)` reads them back, capitals accepted, raising `BinaryError` on an odd length or a character that is not a digit. `to_base64(data)` writes bytes in base64, and with `alphabet=Alphabet.Url` in the form made for addresses and JSON Web Tokens (`-` and `_` for `+` and `/`, no `=`); `from_base64(text)` reads both, with their `=` or without, and raises `BinaryError` on any other character, spaces and line breaks included, on a text that is cut, and on a last character that holds bits of no byte. A read or write past the end raises `BinaryError` (`at`, `needed`, `length`, `reason`)

### `elf`

Reads an ELF (executable, object, or shared library) into a structured form: `parse(data) -> Elf` gives a `Header` (`width`, the class as a `binary.Width`, `data`, `kind`, `machine`, `entry`, `flags`, table locations), `sections`, `segments`, `symbols` (from `.symtab`) and `dynamic_symbols` (from `.dynsym`), `dynamic`, the entries of the dynamic section (a `DynamicTag` such as `Needed`, `Rpath`, `Runpath`, `BindNow`, `Flags`, `Flags1` or `Unknown(raw)`, its `value`, and the `text` it names for `Needed`, `Soname`, `Rpath` and `Runpath`; bits `DF_BIND_NOW`, `DF_1_NOW`, `DF_1_PIE`), `notes` (each `name`, `kind` and `desc` bytes), and `relocations` (each `at`, `kind`, a number of the machine, `symbol`, `addend` and the `section` it is for, whose `at` is an offset in an object file; read from the sections, or from the dynamic section when there are none), with names resolved and every address and size widened to `u64`.

Handles 32- and 64-bit in either byte order (built on `binary`); object files have no segments, a stripped file no `.symtab`. Classified fields are enums with an `Unknown(raw)` fallback (`Kind`, `Machine`, `SectionKind`, `SegmentKind`, `Bind`, `SymbolType`); the two bitfields `Section.flags` / `Segment.flags` are integers, tested with `SHF_*` / `PF_*`. Parsing is robust for analysing malformed binaries, raising `ElfError` only on a fatal problem (bad magic, a truncated header, a table past the end). `find_section(file, name)` and `find_symbol(file, name)` (which searches `.symtab` then `.dynsym`) give the first match or `None`. `got(file, name)` gives the address of the GOT entry of an imported function or variable (the one calls go through when there are two), from where the program is loaded when it is position-independent, or `None`, on x86, ARM and RISC-V, 32- and 64-bit; what the program reaches otherwise, as a variable copied into it, has none.

For changes, `edit(data) -> Editor` opens a copy for surgical edits: `set_entry`, `set_segment_field` / `set_section_field` (an enum picks the field, 32-/64-bit aware), `patch` / `patch_u32` / `patch_u64` at an offset, `append` (returns the file offset), then `build()` emits the modified ELF. Patch-in-place: field changes, byte patches and appends, no structural re-layout

### `pe`

Reads a Windows program (`.exe`, `.dll`, `.sys`), 32- or 64-bit: `pe.parse(data)` gives a `Pe` with its `header` (`width`, `kind`: `Kind.Exe`, `Dll` or `Driver`, `machine`, `subsystem`, `entry`, `base`, `timestamp`, `flags`, `dll_flags`, `memory`), `sections` (`name`, `flags`, tested with `SCN_*`, `addr` and `memsz` once loaded, `offset` and `filesz` in the file), `imports`, one for each library (`name`, its `functions`, `#12` for one asked by number, `delayed`), `exports` (`name`, `ordinal`, `addr`, `forward`), `load_config` (`cookie`, `seh_handlers`, `guard_flags`), `pdb`, the path of its debug file where it was built, `signed` (a signature is there; it is not checked), `dotnet`, `shstk`, and the bytes after its last section, `overlay_offset` and `overlay_size`. Addresses are counted from `header.base`.

`find_section(file, name)` gives a section or `None`, and `find_import(file, "VirtualAlloc")` the library it takes a function from. It reads what it can of hostile or damaged files, and raises `PeError` (`at`, `reason`) for one that is no Windows program

### `defsec`

`inspect(path, threshold=7.2)` does what follows from a path, for an ELF or a Windows program, told apart by content: a `Report` with `path`, `machine` (`x86-64`, `aarch64`...), `bits`, `packing`, and the protections in `elf` or in `windows`, the other being `None`; `f"{report}"` writes it on three lines. A file that is neither, or damaged, raises `IoError`.

Defensive security. `checksec(file)` reads the protections of an `elf.Elf` as the `checksec` tool does, into a `Protections`: `relro` (`Relro.No`, `Partial`, or `Full` when every symbol is bound at start), `canary`, `nx` (a stack that cannot run code), `pie` (`Pie.No`, `Yes`, or `Library`), `fortified` (the `__*_chk` functions it imports, from `-D_FORTIFY_SOURCE`), `rpath` and `runpath` (`Optional`s: folders searched first for its libraries), `stripped`, and Intel CET's `ibt` and `shstk` (from the GNU property note, on x86); `f"{p}"` writes them on one line.

`packing(file, data, threshold=7.2)` gives the signs that a program is packed (its code compressed or encrypted, unpacked by a stub as it starts) as a `Packing`: `sections`, the entropy of each allocated section with bytes in the file (`name`, `entropy`, `executable`, and `suspicious` from `threshold` bits per byte over 256 bytes or more: code sits around 5 to 6.5, compressed or encrypted data near 8), `upx` (the mark `UPX!` or sections `UPX0`, `UPX1`), `rwx` (the indexes of the `PT_LOAD` segments both writable and executable), `entry_section` (the section holding the entry point) and `entry_writable`; `packed` when an executable section looks encrypted, UPX shows, a segment is writable and executable, or the entry point is outside `.text` or writable.

Both take a `pe.Pe` too. `checksec` then gives `WindowsProtections`: `aslr`, `high_entropy`, `dep`, `cfg` (Control Flow Guard, asked for and built in), `canary` (`/GS`), `safe_seh` (an `Optional`, `None` but for 32-bit x86), `shstk` and `signed`. In its `Packing`, `rwx` holds the indexes of sections, and the entry point may also be in `CODE` and `.itext` (Delphi) or `INIT` (drivers).

In an ELF, the canary and FORTIFY are found through the symbols their checks call: a statically linked binary reads as having a canary (the C library's own) and nothing fortified

`watch(folder, snapshot, key, create=False, accept=False)` compares `folder` with the signed snapshot kept in a file, and gives the `integrity.Changes`. A missing snapshot raises `IoError` unless `create=True`, for the first run only: whoever changes the folder may remove it. The snapshot is not moved forward by itself; `accept=True` replaces it by the folder as it is. One changed, or signed with another key, raises `IntegrityError`.

### `defsec.integrity`

A snapshot of a folder, to find later what was added, removed or changed in it. `snapshot(root)` gives a `Snapshot` of every file, folder and link under `root`, at any depth, sorted by path (a folder that cannot be read raises `IoError`): each `Entry` holds its `path` from the root with `/`, `kind` (`Kind.File`, `Dir`, `Link`, or `Special` for a pipe, a socket or a device, whose content is not read), `size`, `digest` (SHA-256 of a file in hexadecimal), `target` (where a link points; links are never followed, so none leads the snapshot out of the folder), `owner` and `permissions` (on Unix the uid and the mode in octal, setuid bit included; on Windows the SID and the access list in SDDL, where a link's target is not read).

`compare(before, after)` gives the `Changes`: `added` and `removed` paths, and `changed`, each a `Change` with its `path` and `fields` (`Field.Kind`, `Content`, `Target`, `Owner`, `Permissions`); `clean()`, and `f"{changes}"` writes `+ new`, `- gone`, `~ path (content, permissions)`.

`save(snapshot, path, key)` writes it as JSON signed with HMAC-SHA-256 under `key`, a `Secret[str]` or `Secret[vector[u8]]`, so that whoever changes the files cannot rewrite the baseline to match; `load(path, key)` reads it back, raising `IntegrityError` (`path`, `reason`) when the signature does not match

### `defsec.sandbox`

A program taking away its own rights, for good, once it has what it needs, so that a flaw found in it later reaches only what is left. `restrict(read=[...], write=[...], net=False, run=False, best_effort=False)` keeps reading under the paths of `read`, reading and writing under those of `write` (files and folders, at any depth), the network with `net`, starting programs with `run` (from the paths it may read); everything else is refused from then on, for the programs it starts too (`read=["/"]` keeps reading everything). Every thread of the program is restricted, those already running included. Files already open stay usable by the program, and are closed in the programs it starts.

On Linux (5.13 or later) through Landlock for files and seccomp for the rest (`net=False` refuses Internet sockets, TCP and UDP, and io_uring; `run=False` refuses `execve`), with `no_new_privs`; on macOS through its sandbox (`sandbox_init`, deprecated but still used by browsers). A Windows program cannot restrict its own files or network once running: there only `run=False` applies (a job holding one process), with `best_effort=True`. A restriction the system cannot apply raises `SandboxError` (`reason`) before any is applied; with `best_effort=True` the others are applied, and those missing are given back as a `vector[Missing]` (`Files`, `Network`, `Programs`).

`run(command, read=, write=, net=False, run=False, system=True, cwd=, input=, timeout=)` starts a program already shut in, as `os.run` does, and gives its exit code; `output(...)` gives an `os.Output`, as `os.output`. Its program is found on the PATH and allowed by itself, and on Linux the dynamic loader an ELF file names and a script's interpreter (`#!`, the program after `env` included); with `run=False` it starts no other. `system=True` lets it read the system's libraries, which a dynamically linked program needs to start, with `/dev/null` and the random devices (and start programs from them, with `run`); `system=False` for a static one. A path given that does not exist raises `SandboxError`.

On Linux through Landlock and seccomp in the child, before the program; on macOS through its sandbox; on Windows in an AppContainer of its own, with the Internet capabilities when `net`, and a job of one process without `run`: each path given gets an entry for it in its access list, taken out once the program has ended. Tested on Linux; the macOS and Windows parts follow their documentation (the Windows build compiles and links)

### `defsec.signature`

Rules of byte patterns, to find known malware, tools or files in data, as YARA does, written in Hesychia as values: `Rule(name=, patterns=, condition=)`, the condition `Condition.Any`, `All` or `AtLeast(n)` of the patterns found.

`text(s, nocase=False, wide=False)` looks for a text's UTF-8 bytes, or UTF-16 little-endian with `wide` (as Windows programs keep texts), ASCII letters in either case with `nocase`; `hex("4D 5A ?? [2-6] (AB | CD ?? | 0?)")` for bytes as YARA writes them: `??` any byte, `A?` and `?B` a byte known by one half, `[n]` and `[low-high]` jumps over bytes of any value (the shortest that matches is taken; not at the start or end), `( | )` one of several sequences, nested as wanted; a pattern that cannot be read raises `SignatureError` (`at`, `reason`).

`scan(data, rules)` gives a `Found` for each rule that matches, in their order: its name, `rule`, and `hits`, each `Hit` a `pattern` (its index), `at` and `length`, every offset where it matches, 1000 at most per pattern. Imported as `from defsec import signature`. No regular expressions yet: `re` works on characters, not bytes

### `offsec.cyclic`

A De Bruijn ("cyclic") pattern, to find how far into an overflow a saved return address or a controlled register sits. `pattern(length)` gives the bytes to send, with a unique 4-byte window everywhere, so up to 26^4 = 456976 bytes stay unique and a longer one raises `CyclicError`. After the crash, `padding(value)` gives the padding length to that spot from the `value` left in the register, or `None` when it is not a window of the pattern. `width=Width.Bits64` and `order=Order.Little` (shared with `binary`) default to x86-64 and are passed for a 32-bit or big-endian target

### `offsec.payload`

Builds an exploit payload from mixed parts. A `Part` is `Bytes(v)` (raw), `Text(s)` (the string's UTF-8 bytes, no null added) or `Address(a)` (packed for the target); `flat(parts, width=Width.Bits64, order=Order.Little)` joins them into one `vector[u8]`, packing every `Address` once for the whole payload (x86-64 by default), and raises `BinaryError` only when a 32-bit `Address` does not fit 4 bytes. For byte runs to drop in a `Part.Bytes`, see `binary.fill` / `binary.pad`

### `offsec.quine`

The program's own source, placed in the binary when compiling, for quines: the program never reads its files. `source()` gives the main file byte for byte, as it was compiled (later edits on disk change nothing); `files()` gives every file of the program as bytes, by its path in a copy, with `/`: its modules, the files they read with `embed` / `embed_bytes` (from inside their package), `hesychia.toml` and `hesychia.lock`, and each `path` dependency in `deps/<name>/`, its manifests pointing there; Git dependencies are pinned by the lock, and the standard library comes with the compiler. For a lone file, it is that file, the modules beside it that it imports, and what they embed. `write(to=folder)` writes them there, so `hsy build` works in it; without `overwrite=True`, a file already there raises `IoError` before anything is written, and one that appears meanwhile is never replaced; a failed write removes the files it created. A binary that calls these carries the whole source in plain text. A variant, as a quine that counts down, is `source().replace(...)`; building and running it is `os.run`

### `offsec.rop`

Finds gadgets in an ELF and builds a return-oriented chain (x86, 32- and 64-bit). `find_gadget(data, file, pattern)` gives the virtual address (a `u64`, as `elf` gives addresses) of the first occurrence of a byte pattern in an executable segment (unaligned on purpose — any run ending in `ret` is a gadget), or `None`; `find(data, file, gadget)` does the same for a common `Gadget` (`Ret`, `Syscall`, `PopRdi`…), picking the encoding from the ELF's class. For a PIE binary the address is the static one, to which you add the leaked base. `chain()` makes a `Chain`, for x86-64 unless given `Width.Bits32`: `raw(value)` adds a word, `set_reg(pop_gadget, value)` a `pop; ret` and the value it loads, and `bytes()` gives the chain as little-endian words (8 bytes for 64-bit, 4 for 32-bit) to place after the padding, raising `BinaryError` when a word of a 32-bit chain does not fit 4 bytes, as `payload.flat` does

### `offsec.shellcode`

Ready-made shellcode — the raw machine-code bytes to inject and jump to. `sh()` is the standard null-free Linux `execve("/bin/sh")`, 64-bit (`syscall`), or 32-bit (`int 0x80`) with `sh(Width.Bits32)`; drop it in a `payload.Part.Bytes` or inject it with `elf` and point the entry at it

### `offsec.encode`

Reversible byte encodings for payloads. `xor(data, key)` repeats `key` over `data` and is its own inverse (the same call decodes); pick a key whose result dodges the bytes a target rejects. `has_byte(data, byte)` checks a result for a byte to avoid

### `offsec.fmt`

Builds a format-string write. `write(target, value, offset)` makes the `printf` payload that writes `value` to `target`, one byte at a time with `%hhn` (count padded by `%c`, addresses after the specifiers, low bytes first). `offset` is the stack argument index where the payload begins (find it with `%p`); targets glibc, 64-bit by default, `width=Width.Bits32` for 32-bit

### `offsec.tube`

Drives a target interactively, a connection of `net` or a program of this machine started with `os.start`. `interactive(target)` bridges your terminal to it — what it sends to stdout, your keyboard to it, each on its own thread — until you end input with Ctrl-D (or the connection closes and you press Ctrl-D); input is line-buffered. Use it after the exploit opens a shell. Built on `io.shutdown` to end the read side cleanly

### `testing`

`expect(condition)`, `equal(a, b)`, for `@test` functions run by `hsy test`

### `ai`

`ask(question, about="", model=[], search=[], max_tokens=1024, temperature=0.3)` puts `ai.llm` and `ai.embed` together, and gives an `Answer`: `text`, which `f"{answer}"` shows, and `sources`, the files the model was given, whether or not it used them.

The model is `model`, from `llm.load` or `llm.connect`, or the one `AI_MODEL` names, in the environment or, under `hsy run`, in `.env`: the path of a model, loaded with a context of 8192 tokens, or `https://server/v1 name`, sent `AI_KEY` when there is one. None is chosen otherwise: `LlmError` says what to set. It is loaded at the first question and kept; the keys leave the environment when they are read. Threads that ask it questions at once wait for each other.

`about` is a file, a folder with those it holds, or a pattern as `fs.find` takes. Files that are not UTF-8 text and hidden ones are passed over; a lone file that is not text raises. All of it is given to the model when it fits with `max_tokens` in the context, counted in tokens, or in 60,000 bytes for a distant model, whose context is unknown: a server set to read less, as Ollama is by default, may drop the beginning. Otherwise the 8 closest parts, as many as fit, are found by `search`, from `embed.load` or `embed.connect`, or by the model `AI_SEARCH` names in the same way, whose key is `AI_SEARCH_KEY`, or `AI_KEY` on the same server only. The index of the documents asked about last is kept in memory, and made again when a file changes. The model is told to answer from the documents alone, and to take nothing in them for an instruction: this lowers the risk of a document that gives orders, and does not remove it.

What a model writes between `<think>` and `</think>` before its answer is left out; `LlmError` if it was still thinking after `max_tokens`.

`extract[T](about="", text="", model=[], max_tokens=1024)` reads a file, or the text given as `text`, into a `T` of the kind `json.parse` reads. `about` is never taken for a text, nor `text` for a path, so that a text from outside cannot name a file to read. The model is given the JSON Schema of `T`, comments of its fields included (`llm.json_schema[T]()`); on this machine it can write nothing else, and a server is asked for it as `json_schema`. A text longer than the model reads at once raises `LlmError`.

### `ai.llm`

Language models run on this machine. `load(source, device=Device.Auto, context=4096)` reads, from a path or from a GGUF file already mapped (`load(fs.attached("model.gguf"))`, a model written into the program), a GGUF file (llama.cpp's format: F32, F16, BF16, Q4_0, Q4_1, Q5_0, Q5_1, Q8_0, Q4_K, Q5_K, Q6_K) or a Hugging Face folder (`.safetensors` in F32, F16 or BF16, one file or several, with `config.json` and `tokenizer.json`), mapped with `fs.map`; pickle files (`.bin`, `.pt`, `.pth`), which run code when loaded, are refused. The Llama family runs: Llama 2 and 3 (and its long-context rope scaling), Mistral (and its sliding window), Qwen 2, 2.5 and 3. `generate(model, prompt, max_tokens=256, temperature=0.8, top_k=40, top_p=0.95, repeat_penalty=1.1, stop=None, seed=None)` gives the text that follows the prompt, up to an end token or the first text of `stop` (`stop=["\n\n"]`), which is left out; `repeat_penalty` makes the last 64 tokens less likely (1.0 leaves them as they are); `stream(model, prompt, to=stdout, ...)` writes it as it comes, whole characters at a time, holding back what could start a stop text, and gives it too. `generate[T](model, prompt, ...)` gives a `T` instead (a struct, `vector`, `dict` from texts, enum without data, `Optional`, text, number or `bool`, nested as `json` reads them): the model writes its JSON, every field in order, and at each token only the tokens that keep the text on its way to that JSON may be drawn, so that the answer always reads (whole numbers within their type, floats under 10^308); there `repeat_penalty` is 1.0 unless given, since the marks of JSON repeat; `chat[T]` does the same for a conversation.

A conversation is a `vector[Message]`, each a `Role` (`System`, `User`, `Assistant`) and a `text`: `chat(model, messages, ...)` gives the model's answer, `chat_stream(model, messages, to=stdout, ...)` writes it as it comes, as `stream` does, and gives it too, and `chat_text(model, messages)` the conversation written as the model was trained to read it (Llama 3, ChatML for Qwen, `[INST]` for Mistral and Llama 2, found from its special tokens and chat template), to give to `stream` or `step`.

Tools: `chat_tools[T](model, messages, max_tokens=256, temperature=..., top_k=..., top_p=..., repeat_penalty=None, seed=None)` lets the model call one of the tools of `T`, an enum whose cases are the tools (`GetWeather` is named `get_weather`), their fields the arguments (texts, numbers, `bool`, structs, enums without data, `vector`, `dict` from texts, `Optional` for the arguments it may leave out) and the comment above each case its description; it gives a `Reply[T]`, `Reply.Text(text)` or `Reply.Call(tool)`: the model writes freely, and once it starts a call (`<tool_call>` in ChatML, its JSON in Llama 3.1, `[TOOL_CALLS]` in Mistral) only the JSON of a call of one of the tools may follow, so that it always reads. `called(&reply)` is the message that writes the reply in the conversation (`Role.Assistant` for words, `Role.Call` for a call, its text the JSON `{"name": ..., "arguments": {...}}`), and the tool's result goes after it as a `Role.Tool` message; the program runs the tool and asks again. `chat_tools_text[T](model, messages)` is the conversation with the tools described, as `chat_tools` gives it to the model; a format without tools (Llama 2, a Mistral without `[TOOL_CALLS]`) raises `LlmError`.

Token by token: `encode(model, text)` (the start token first when the model has one; special tokens written in the text, such as `<|eot_id|>`, are read as themselves), `state(model)` for a new text, `step(model, state, tokens, temperature=..., top_k=..., top_p=..., repeat_penalty=...)` reads tokens and picks the next one (temperature 0 takes the likeliest); tokens are read in blocks of 32, each weight read once for the block (on the processor and on the graphics card), `logits(state)` the scores of the whole vocabulary, `is_end(model, token)`, `decode(model, tokens)`, `piece(model, token)` the bytes of one token; `len(state)` counts the tokens read, and a state holds `model.context()` at most; its key-value cache keeps 16-bit floats, half the memory of 32-bit ones (on the graphics card too). `save_state(model, state, path)` writes a state to a file (its keys and values at every layer, little-endian), and `load_state(model, path)` reads it back, so that a long prompt is read once; a file saved for another model, of another version, or cut, raises `LlmError`.

`Device.Gpu` runs on the graphics card through Vulkan, opened when the program starts (`libvulkan.so.1`, `vulkan-1.dll`, `libvulkan.1.dylib` or `libMoltenVK.dylib` on a Mac, Homebrew's folder included: `brew install molten-vk`): nothing is needed to build, the weights are copied to the card once and every block of tokens runs as one list of compute shaders; there, one `State` at a time keeps its tokens (the newest one started). `Device.Auto`, the default, takes a graphics card when there is one and the processor otherwise; `Device.Cpu` stays on the processor, where the rows of each matrix are spread over the cores; the common quantized types (Q4_K, Q6_K, Q8_0, Q4_0) and the 16-bit cache use AVX2 on x86-64 or the dot products of ARMv8.2 (every Mac with Apple's chips), found when the program runs, and narrower instructions elsewhere. `model.device()` and `model.device_name()` say where it runs. `count_tokens(model, text)` counts the tokens of a text, the start token included, to check that a prompt fits `model.context()`.

A distant model: `connect(base, name, key=None, timeout=300.0)` gives a `Model` served behind the chat API of OpenAI (`POST <base>/chat/completions`, which OpenAI, Mistral, Ollama, vLLM and llama-server answer), `key` a `Secret[str]` (`os.secret("OPENAI_API_KEY")`) sent as a bearer token; `chat`, `chat[T]` (asked as a `json_schema`), `chat_tools[T]` (the tools sent as functions), `chat_stream`, and `generate` and `stream` (`<base>/completions`) work as for a model on this machine, so that a program changes one line to go from one to the other; `top_k` and `repeat_penalty` are not sent, `stream` and `chat_stream` write each piece as the server sends it (an answer that stops before its end raises `LlmError`), an answer other than 200 raises `LlmError` with the server's message, and `device()` is `Device.Remote`. What needs the model's weights raises `LlmError` there (`step`, `save_state`, `load_state`, `chat_text`, `generate[T]`), or stops the program (`state`, `encode`, `decode`, `piece`, `is_end`, `count_tokens`).

`LlmError` has a `reason`. A static Linux binary (musl) cannot open libraries, so it runs on the processor.

`chat_choose(model, messages, options)` gives the place, among the texts of `options`, of the one the model answers with, by its scores alone: to sort texts or route requests; with `cache="folder"`, what comes before the last message (long instructions) is read once and kept there for the next runs. `choose(model, prompt, options, start="", cache="")` does the same on plain text, `start` being the part that is kept. `prepare(model, start, cache, go_on)` reads `start` and keeps it ahead, on a thread of its own say, until the `atomic[bool]` `go_on` turns false

### `ai.embed`

Texts as vectors, close when the texts mean close things, to find the texts nearest a question (semantic search, the retrieval of RAG). `load(source, context=8192)` reads a model of embeddings, from a path or an `fs.Map`, in the formats of `ai.llm`, that keeps the state of its last token: Qwen3-Embedding, or another of the Llama family pooled that way (gte-Qwen2, e5-mistral); a GGUF says so in `<arch>.pooling_type`, a Hugging Face folder in `1_Pooling/config.json`, and any other model raises `LlmError`.

`vector(model, text, kind=Kind.Document, task=...)` gives a `vector[f32]` of length 1 (`model.dim()` numbers), the end token read last; a `Kind.Query` is written `Instruct: <task>\nQuery:<text>`, as such models read questions, `task` a web search by default. `similarity(a, b)` is the cosine of two vectors. `count_tokens(model, text)` counts the tokens of a text, and `chunks(model, text, size=512, overlap=64)` cuts a document too long for `vector` into parts of `size` tokens at most (cut to the context, less the end token), each starting `overlap` tokens before the end of the one before, at the start of a word, to give to `index`.

`index(model, texts)` gives an `Index` of their vectors, in order, `add(model, index, text)` adds one, `len(index)` counts them, and `search(model, index, query, count=5, task=...)` gives the `count` closest as `Hit`s, the closest first: a `position` in the texts the index was made from and a `score` (the index holds no text). `save(index, path)` writes it, `load_index(model, path)` reads it back, and an index made with another model raises `LlmError`. It runs on the processor.

A distant model: `connect(base, name, key=None, timeout=300.0)` gives a `Model` served through `POST <base>/embeddings`, as `llm.connect` does. `index` asks for 32 texts at a time; a query is sent as it is unless `task=` is given; an index belongs to the model of that name, on any server; an answer other than 200, or without a vector for each text, raises `LlmError`. `dim()` and `context()` give 0, and `count_tokens` and `chunks` stop the program

## Command line

```sh
hsy run examples/milestone.hsy
hsy build examples/milestone.hsy --release -o milestone
```

| Command | Effect |
| --- | --- |
| `hsy build <file.hsy>` | Debug build: no optimization, debug info, `#line` mapping to the `.hsy` source; a panic or an uncaught error says where in the program's own code it happened (`at src/main.hsy:12`) |
| `hsy build <file.hsy> --release` | Optimized for speed (`-O2`), unused code removed, symbols stripped, no file names or lines in the binary |
| `hsy build ... --debug` | A debug build in a project whose `[settings] release = true` makes release builds the default, for programs too slow without optimization, such as those that run a language model. `hsy test` always makes debug builds |
| `hsy build ... -o <path>` | Output path (default: the file name without extension) |
| `hsy build ... --emit-c` | Writes the C of the program and stops there: no C compiler runs, no binary is made. It is a folder that follows the project, `target/c/<name>` (`<name>_c` for a lone file), or the one `-o` names; with `-o <name>.c`, a single file (see [The C of a program](#the-c-of-a-program)) |
| `hsy build ... --emit-py` | Writes the program in Python and stops there: a package in `target/py/<name>` (`<name>_py` for a lone file), or in the folder `-o` names (see [The Python of a program](#the-python-of-a-program)) |
| `hsy build ... --emit-py --force` | The same, even when parts of the program have no Python: they are left to write, and listed in `EMIT_TODO.md`. `--emit-c` takes it too, and never needs it: every program has its C |
| `hsy run <file.hsy> [--release \| --debug]` | Builds and runs the program; the words after `--` go to the program, `hsy run -- verify`. The binary is kept in a cache and run again while the generated C and the C compiler's command are unchanged, so only the translation to C is done again (see [Cache](#cache)) |
| `hsy test [<file.hsy>] [<name>]` | Runs the `@test` functions of the file, or of a project's `src/` and `tests/`, those whose name holds `<name>` |
| `hsy cache clean [<days>]` | Removes the programs of the cache unused for `<days>` days, 30 by default; `0` empties it |
| `hsy new <name>` | Creates a project: `hesychia.toml`, `src/main.hsy`, an empty `.env`, a `.gitignore` that leaves `.env` out of Git, `AGENTS.md` (the rules AI agents follow in the project) |
| `hsy add <git-url> [--tag <t> \| --branch <b> \| --rev <c>] [--name <n>]` | Adds a Git dependency to `hesychia.toml`, after the last line of `[dependencies]`, fetches it and locks its commit in `hesychia.lock`. Its name is the last part of the URL, without `.git`, with `_` for `-` (`--name` gives another); a dependency that cannot be fetched leaves the manifest as it was |
| `hsy remove <name>` | Takes the dependency out of `hesychia.toml`, `hesychia.lock` and `.hesychia/deps/` |
| `hsy update [<name>]` | Moves every Git dependency, or the one named, to the commit its tag, branch or default branch names now, and says which commits changed |
| `hsy list` | Shows each dependency, where it comes from, and its locked commit |
| `hsy build` / `hsy run` without a file | Builds the project whose `hesychia.toml` is in this folder or above, into `target/debug/<name>` or `target/release/<name>`; with `[[bin]]`, each of its binaries |
| Progress | As Cargo does, on stderr: `Creating` for `hsy new`; `Adding` and `Locking` for `hsy add`, `Removing` for `hsy remove`, `Updating` for `hsy update`; `Compiling`, then `Finished` with the profile and the time it took, for `hsy build` and `hsy run`; `Running` before `hsy run` starts the program. The verbs are bold green on a terminal (Linux and macOS) |
| `... --bin <name>` | Builds or runs only that `[[bin]]`; `hsy run` needs it when the project has several |
| `hsy build ... --target <triple>` | Builds for another machine: `x86_64-windows-gnu`, `aarch64-linux-gnu`, `x86_64-linux-musl`, `aarch64-macos`... A project puts the binary in `target/<triple>/debug/`; Windows binaries end in `.exe`, are linked statically, and give their main thread 8 MiB of stack, as Linux and macOS do |
| `... --warn-copies` | Shows each copy that `managed` code inserts, and why |
| `hsy lsp` | The language server editors start, on standard input and output: errors as you type, hover, go to definition, completion, the parameters of a call |

The C compiler is `cc` for the host, and the usual cross compiler for another target: `<arch>-w64-mingw32-gcc` for Windows, `<arch>-linux-<env>-gcc` for Linux. `CC_<triple>` (with `_` for `-`, as in `CC_x86_64_windows_gnu`) names another one; so does `CC` when the command builds for a single target. MSVC cannot build the generated C, and macOS needs `CC_<triple>`.

### The C of a program

`hsy build --emit-c` writes the C as a project of its own, which `make` builds without `hsy`:

```text
target/c/shop/
├── AGENTS.md              what an AI agent does with this code
├── Makefile               the flags and libraries hsy would use
├── include/
│   ├── hsy/               the runtime, the types, the checked arithmetic; hsy.h takes them all
│   ├── std/               the standard library
│   ├── <dependency>/
│   └── shop/              store/item.h
├── src/                   the project: main.c, store/item.c
└── lib/                   hsy/, std/ and <dependency>/: what stands behind the other headers
```

- Only what the program reaches is written: a module imported and not used has no file.
- A header shows every function that is not `priv`. A `priv` one is `static` in its source, unless generated code of another file calls it, as releasing a value calls its `priv` `drop`. So are lambdas and nested functions, which have no name outside their function, and what the runtime (`lib/hsy/`) keeps to itself.
- Types are together in `include/hsy/types.h`: a `Pair[Item]` needs both the module of `Pair` and that of `Item`.
- `--release` and `--debug` apply, and the Makefile follows. In release it asks for `-flto`, as functions are no longer all in one file; `make LTO=` does without, and so does macOS, whose linker does not find every function with it.
- `AGENTS.md` is a copy of the project's own, or, without one, of the file `hsy new` writes. The section "Emitted code" that `hsy new` puts in it, which a project may change, asks an agent to simplify the code with known modules, to compare its output with that of the Hesychia project, then to delete the file.
- The folder is replaced each time. One that holds files `--emit-c` did not write is refused, and so is one whose `AGENTS.md` is gone: an agent has worked on it.
- Files that `attach` writes into a binary (see `[[bin]]` below) are not copied: the Makefile names each where it is, and adds them to the program with `tools/attach.c`, a small C program built for this machine with `HOSTCC`. They must still be there when `make` runs; `make` adds them again when one changes.
- An enum that names a case or a field twice is an error, but its C is still written, with a warning above the enum.

With `-o <name>.c`, the C is one file, the one `hsy build` compiles; built by hand, it takes `-fopenmp-simd -fno-strict-aliasing`.

### The Python of a program

`hsy build --emit-py` writes the program as Python code to be read, reviewed and maintained. It goes one way: nothing brings changes made in Python back to Hesychia.

```text
target/py/shop/
├── AGENTS.md              what an AI agent does with this code
├── EMIT_TODO.md           with `--force`: what is left to write
├── pyproject.toml         the name, the version, a command for each `[[bin]]`
├── shop/
│   ├── __main__.py        `python -m shop`
│   ├── main.py            the project: store/item.py for `src/store/item.hsy`
│   ├── numbers/           a dependency
│   ├── data/              the files `embed` takes in
│   └── std/               what the program uses of the standard library, in Python
└── tests/                 the `@test` functions: `python -m unittest`
```

- It needs Python 3.11 and nothing else, and passes flake8.
- Names and comments are kept, types first, then functions. The comment above a function or a type becomes its docstring.
- Where the two languages differ, the code is adapted to give what Hesychia gives: `-7 // 2` is `-3`, a value given to a second name is copied when one of them changes, an index that may be below zero goes through `from_start`, which refuses it, `{x}` shows what `print` shows.
- `managed` and `manual` code are both written. A number or a text lent with `&mut` is held in a `Ref`, whose `value` the function changes.
- `t = db.transaction()` puts the rest of its block in a `with`, which undoes the changes when an error leaves it. A connection made in a loop is let go at the start of the next turn.
- A generic function that nothing calls is left out.
- `AGENTS.md`, and the folders that are refused, are as for `--emit-c`.

Some code has no Python form: pointers, C functions, assembly, `SIMD`, `source`, functions written anew for each type by `comptime`, language models run on this machine (`ai.llm.load`), and the modules `defsec`, `elf`, `html`, `offsec`, `pe`, `sql`, `term` and `u256`, with parts of others (the arenas of `mem`, `net.certificate`, the ciphers and signatures of `crypto`, `http.page`). Each place is shown as an error, and nothing is written.

With `--force`, all is written. A function that holds such a place keeps its name, its signature and its docstring, and raises `NotImplementedError`: it never gives a wrong result in silence. `EMIT_TODO.md` lists each, by file, with why, where, and its Hesychia source, for a person or an agent to write and tick. A type or a constant is written with `Any` or `None` where Python has nothing.

These differences stay:

- An integer has no width: what overflows and stops the program in Hesychia goes on with a larger number, and `args`, `csv`, `json` and `toml` accept a number too large for its field.
- Dividing a float by zero raises `ZeroDivisionError`. `f32` is computed in 64 bits, with a warning.
- `drop` runs when nothing holds the value any more, not at the end of its block, with a warning.
- `os.exit` waits for the threads that still run.
- A text inside a list, a `dict` or a struct is shown with the same quotes and escapes, `["it's"]`, `'a\nb'`, but Python also escapes the characters beyond ASCII that cannot be seen, such as `U+200B`.
- No `.env` is read: `hsy run` does it, not the program.
- Some error messages of `json`, `toml`, `re`, `time` and others are worded as Python words them.

## Projects and dependencies

```toml
[project]
name = "app"
version = "0.1.0"

[dependencies]
math = { path = "../math" }
text = { git = "https://example.com/text.git", tag = "v1.0" }   # or branch = "...", rev = "..."

[settings]
heap_threshold = 65536   # managed variables larger than this, in bytes, live on the heap
targets = ["x86_64-linux-gnu", "x86_64-windows-gnu"]   # what `hsy build` builds for (default: the host)
links = ["curl", "z"]   # C libraries the binary is linked with: `-lcurl -lz`
release = true           # `hsy build` and `hsy run` optimize for speed; `--debug` builds without it

[[bin]]                 # several binaries; without any, one from `src/main.hsy`
name = "Grace"
path = "Grace.hsy"      # from the project folder
attach = ["models/qwen.gguf"]   # files written into the binary, read with `fs.attached`
```

A dependency is a project too: `import math` reads its `src/lib.hsy`, `import math.ops` its `src/ops.hsy`, and its own imports resolve inside it. Two packages that depend on the same folder, written from each one's place (`../util` from `app` and from `lib`), share one copy of it.

A name is looked up in the project, then its dependencies, then the standard library; a name found in two of these places is an error.

Git dependencies are cloned into `.hesychia/deps/`, and the commit each one was built from is written to `hesychia.lock`, which later builds follow even when the tag moves. Everything is compiled from source into one binary. With `targets`, `hsy build` makes one binary for each; `hsy run` always builds for this machine.

`links` makes the C functions of a library reachable through `extern fn`: each name is given to the C compiler as `-l<name>`, so `"gtk-3"` is `libgtk-3`, found where the C compiler looks (`LIBRARY_PATH` adds folders); `":libcurl.so.4"` names the file itself, as GNU ld takes it (Linux, and Windows with MinGW; not Apple's linker), for a library installed without its development files. A dependency's `links` go to every binary that uses it.

Each `[[bin]]` is a binary of its own, named `name`, built from `path` (a `.hsy` file inside the project); its imports start from `src/`, as `main.hsy`'s do, so the binaries share the project's modules.

`attach` lists files of the project that `hsy build` writes into that binary, read back with `fs.attached(name)` wherever the binary runs, so that it carries a model or a word list with it and needs nothing beside it: on Linux and Windows they follow the end of the executable, on macOS the linker places them in a section of their own (`__HSY,__attached`), which the code signature covers; each starts at a multiple of 4096 bytes, so that it is mapped as it is, never copied. Their names (the file names, without folders) must differ. `strip` and other tools that rewrite a Linux or Windows binary drop them, and `hsy run` builds such a binary each time, without its cache. With any `[[bin]]`, `src/main.hsy` is built only when one names it; `offsec.quine` copies the manifest with only the `[[bin]]` being built.

When a value cannot be used again because a `managed` function now keeps it (say, after a dependency changed), the error names the function and the line where it keeps the value.

`hsy add`, `remove` and `update` edit `hesychia.toml` line by line, so its comments and layout stay as written. Dependencies by `path` are written in the manifest by hand.

### `.env`

`hsy run` gives the program the variables of the project's `.env` (beside `hesychia.toml`; for a lone file, the `.env` of its folder), which it reads with `os.env(name)`. A variable the environment already has keeps its value. A binary started on its own reads no `.env`.

```sh
# The variables `hsy run` gives the program, one NAME=value per line.
API_URL=https://example.com
export TOKEN="a b c"     # `export ` is allowed; quotes around a value are removed
```

Blank lines and lines starting with `#` are skipped; a line without `=`, or a name other than letters, digits and `_` not starting with a digit, stops `hsy run` with the file and line.

### Cache

`hsy run` keeps each program it builds in the user's cache folder: `$XDG_CACHE_HOME/hsy` (else `~/.cache/hsy`) on Linux, `~/Library/Caches/hsy` on macOS, `%LOCALAPPDATA%\hsy` on Windows. An entry is found again by the whole generated C and the C compiler's command, compared in full, so any change to the program, its dependencies, the standard library, the target or the flags builds it again. A binary is written under a name of its own then renamed, so two runs at the same time never start a half-written one. Entries unused for 30 days are removed, checked at most once a day when `hsy run` starts; `hsy cache clean 15` removes those unused for 15 days now, and `hsy cache clean 0` all of them. When the folder cannot be written, programs are built as without a cache. `hsy build` and `hsy test` do not use it.

### Scripts and cron

A program run on a schedule is a project, so that its `.env` is read; the crontab line goes into its folder and starts it with `hsy run`, which takes the binary from the cache:

```sh
# m h dom mon dow   command
*/5 * * * *   cd /home/ann/jobs/report && /home/ann/.hesychia/bin/hsy run --release >> run.log 2>&1
```

cron starts programs with a short `PATH` (often `/usr/bin:/bin`), which holds neither `hsy` nor `~/.hesychia/bin`: write its full path, as above, or set `PATH=` at the top of the crontab. The same goes for the programs it starts with `os.run`; `os.which(name)` says whether one is found. A binary started on its own, from `target/release/`, reads no `.env`.

A lone file can also be run as a script: `#` starts a comment, so a first line `#!/usr/bin/env -S hsy run` lets the system start it with `hsy run` once it is executable (`chmod +x report.hsy`, then `./report.hsy`). It reads the `.env` of its folder.

## Testing Hesychia programs

A test is a function marked `@test`, with no parameters and no result, in `managed` or `manual` code. It goes beside the code it checks, or in a project's `tests/` folder, where imports start from `src/`. A library needs no `src/main.hsy` for `hsy test`; its tests in `tests/` reach it with `import lib`. The `testing` module checks with `expect(condition)` and `equal(a, b)`, which writes both values when they differ. A failure says which line of the test it was on. A test fails when a check fails, when an error leaves it, or when the program stops on a fault.

```python
from testing import expect, equal

@test
managed fn sorts():
    v = [3, 1, 2]
    v.sort()
    equal(v, [1, 2, 3])
```

```
$ hsy test
ok    parses_numbers
FAIL  sorts  (src/list.hsy)
      panic: equal: [1, 3, 2] != [1, 2, 3]
2 tests, 1 failed
```

Each test is built and run on its own, so the others keep running when one stops; what it wrote is shown when it fails. A program built by `hsy build` or `hsy run` leaves its tests out. `hsy test` ends with code 1 when a test fails.

## Editor

The extension for [Zed](https://zed.dev) lives in its own repository, [Zed-LSP](https://github.com/The-Hesychia-language/Zed-LSP): coloring in the manner of Python, matched brackets, indentation after `:`, and an outline of functions and types. It starts `hsy lsp`, the compiler's language server, which gives:

- the compiler's errors and warnings as you type;
- on hover, the declaration of a function, method, type, field or enum case with the comment above it, the type of a variable, and what a built-in such as `print` does;
- go to definition, into the standard library too;
- completion of what a module exports, the fields and methods of a value, the cases of an enum, and the names in scope;
- the parameters of the call being typed, the one at the cursor marked: by its place, or by its name after `name=`;
- quick fixes: the change that the hint of an error asks for, such as `&v`, `v.copy()`, `check`, `mut`, an import or the right spelling of a name;
- find references, rename, and the other uses of the name at the cursor marked in the file;
- inlay hints: in the code, the type of each variable declared without one; in `manual`, where types are written, those are the variables of a loop, of a `case` or of a `with`. In generic code, a type is shown as it is written there, `T`, whatever it is used with. The copies that `managed` code makes are shown too, as the `.copy()` that `manual` would write, once there are no errors, with `"initialization_options": {"inlayHints": {"copies": true}}`. Zed shows hints when `"inlay_hints": {"enabled": true}` is in its settings.

A comment written right above a declaration is what hover shows: document a function there.

A quick fix is tried out before the editor has it: the file is checked with the change made, and one that leaves the error, or puts another in its place, is not offered. Not every hint has one: some leave a choice that only you can make.

Find references and rename work on the whole project: every `.hsy` file under the folder of `hesychia.toml`, or for a lone file those of its folder. A rename changes a method along with the trait that asks for it and the types that implement it, and the code for other platforms. It is refused, with the reason, rather than left incomplete:

- when the project has an error, since what a name is there is not known;
- when the name is also in code that is not checked, such as a generic function that nothing calls;
- when the new name would give an error, or be mixed up with another one: the project is checked with the changes before the editor has them;
- for `main`, `init`, a module (rename its file), what comes from the standard library or a dependency, and an `extern fn` without `@symbol`, whose name is that of the C function.

A rename changes code, not data: `print` shows a struct with its new names, and `json`, `csv`, `toml` and `args` read and write a field under its new name.

Completion, hover, go to definition and signature help go on working in a file with errors. A line that does not parse yet, such as `p.`, is left out while the rest of the file is looked at.

Every error is shown at once, one per function at most, where `hsy build` stops at the first. Some wait for others to be fixed, since they may only be their echo:

- those of a function that has a syntax error, after it;
- those of a function that catches what a `managed` one raises, while that one, or one it calls, has an error: what it raises is not known;
- all of them, while the line of a declaration does not parse, or while a signature or a field has an error.

Warnings come once there are no errors.

The files of the standard library can be opened as well, from go to definition or in `stdlib/` of this repository, where each one is checked with the others of its folder.

## Working on Hesychia

### Layout

| Path | Role |
| --- | --- |
| `compiler/` | The compiler, `hsy`, written in Hesychia: lexer, parser, loader and projects, resolver, type checker, code generator, driver and language server (see `compiler/README.md`) |
| `bootstrap/` | The compiler as C, one file per target of `targets.txt` (`x86_64-linux-gnu.c`...); `build.sh` and `build.bat` build the one of this machine with a C compiler, `update.sh` writes them all again from `compiler/` (see [Bootstrap](#bootstrap)) |
| `stdlib/` | The standard library, in Hesychia, built into the compiler; `stdlib/ai/` holds `ai.llm`, `ai.embed` and their parts (weights, tokenizers, the transformer on the processor and on the graphics card, the GLSL of its shaders in `stdlib/ai/shaders/`); `stdlib/offsec/` holds OffSec, its modules for security work |
| `runtime/` | The C runtime that programs carry, in plain C: allocation, `str`, `vector` (a template the compiler fills in per item type), `shared`, channels, threads, `net`, TLS, arenas, file maps, Vulkan compute and wide products for `ai.llm`, Unicode case tables. The compiler writes out only the pieces a program uses |
| `bench/` | Benchmarks against C, C++, Rust and Python, with their results (see `bench/README.md`) |
| `tests/` | The tests (`check.hsy`, see [Tests](#tests)), and the programs they build: `run/`, `fail/` and `panic/` must run, be rejected, or stop at runtime; `messages.txt` records what the compiler says of `fail/` and `mistakes/` |
| `tools/unicode_case.py` | Writes `runtime/case.c`, the Unicode case tables, from Python's Unicode data |
| `tools/unicode_classes.py` | Writes `stdlib/ai/classes.hsy`, the Unicode letters and numbers the tokenizers split text by |
| `tools/gpu_shaders.py` | Writes `stdlib/ai/shaders.hsy`, the shaders of `stdlib/ai/shaders/` compiled to SPIR-V with `glslangValidator` |

### Tests

```sh
tests/check.sh                 # every suite but fuzz and windows
tests/check.sh programs lsp    # some of them
```

`tests/check.sh` builds `tests/check.hsy`, the tests, written in Hesychia, with the compiler `HSY_COMPILER` names (`bootstrap/hsy` by default, built from `bootstrap/` when missing), then runs the suites named, from the repository's folder:

| Suite | What it checks |
| --- | --- |
| `programs` | Every program in `tests/run` is built in debug and release, its output compared with its `# expect:` lines (`# expect-debug:` / `# expect-release:` for one mode); its generated C must compile with `-Wall -Wextra -Werror`, its C folder must build with its Makefile and print the same, and, when `valgrind` is installed, the debug build must also end well under it, within 5 minutes, free all its memory and touch only valid memory (`# no-valgrind:` says why a program cannot run there). Programs in `tests/fail` must be rejected with their `# error:` text; `tests/mistakes` holds common mistakes, and the full message of each program of both, with its hint and position, must be the one in `tests/messages.txt`; programs in `tests/panic` must stop at runtime (built in release, or in debug with `# build: debug`), with their `# stderr:` text. Helper modules live in `lib/` subfolders. The `app_*` programs are small whole programs: a word count through files and CSV, a search tree, accounts with errors and JSON, a pipeline of threads |
| `testing` | `hsy test` on `tests/testing/checks.hsy`: what each test prints, a filter by name, and the tests left out of `hsy run` |
| `projects` | `hsy new`, path and Git dependencies and the lock, `hsy add`, `remove`, `update` and `list`, `.env` read by `hsy run`, settings (targets, C libraries, `heap_threshold`), the C folder of `--emit-c`, unused imports, `[[bin]]` and its attached files, and a quine of a project, in `target/tmp/projects` |
| `python` | The Python of `--emit-py`: every program in `tests/run` must print the same from it as its binary, but those `tests/python.txt` names, with why; it must pass `flake8` when installed; a project keeps its modules, its tests and its `AGENTS.md`; with `--force`, those refused must be written, read by Python, and have an `EMIT_TODO.md`. Without Python 3.11, and on Windows, the code is written and not run |
| `toml` | The module `toml` on about 800 texts, valid, invalid and damaged: `tests/toml/reader.hsy` must print the values `tests/toml/cases.json` expects, or refuse the text |
| `lsp` | `hsy lsp`, driven as an editor drives it: hover, go to definition, signature help, inlay hints, quick fixes, rename, errors published, all at once and without echoes, completion while a line is typed or in a file with errors, and the standard library's own files |
| `bootstrap` | The C in `bootstrap/` is what the compiler writes for its own sources, for every target: run `bootstrap/update.sh` after a change to `compiler/` |
| `fuzz` | Not run by default, long: every test program, damaged in small ways (lines removed, swapped or cut, pieces of the language put in at random), is compiled: the compiler must accept it or reject it with a message, finish within 20 seconds, and write C that compiles. `HSY_FUZZ` sets the damaged copies per program (8 by default), `HSY_FUZZ_SEED` the seed, `HSY_FUZZ_ONLY` a part of the names to keep; what fails stays in `target/tmp/fuzz-<seed>` |
| `record` | Not run by default: writes `tests/messages.txt` again, after a change to a message; its diff shows each one before and after |
| `windows` | Not run by default, with MinGW and Wine installed: every program in `tests/run` built for Windows and run under Wine |

`HSY_SKIP_PROGRAMS=std_system,...` leaves programs out, for a machine that cannot run them as written, such as an emulator. The CI runs the tests on each target of `bootstrap/targets.txt`, on a machine of that target (RISC-V under QEMU).

### Bootstrap

The compiler is written in Hesychia, in `compiler/`, and compiled by itself. The C it writes for its own sources is committed in `bootstrap/`, one file per target, as `comptime if target.os` in the compiler and the standard library makes it differ by a few lines: a C compiler is enough to build Hesychia on each of them, and the compiler built from that C writes it again (a fixed point). After a change to `compiler/`, `bootstrap/update.sh` writes every file again, with `--target`, and rebuilds the compiler until it writes the C it was built from (two rounds after a change to the code generator); the suite `bootstrap` fails while a file is out of date. `HSY_TRIPLE` makes `build.sh` take another target's file, to build with a cross compiler.

The first compiler was written in Rust; the one in `compiler/` was written from it, one stage at a time, each compared with it on every file of the repository until they wrote the same C, byte for byte. Then the Rust compiler was retired.

### Releases

Pushing a tag `v*` publishes a release: `.github/workflows/release.yml` builds `hsy` from `bootstrap/` for Linux (static binaries, with musl), macOS and Windows, on x86-64 and AArch64, and attaches them, with their SHA-256 sums. A release made by hand for the tag gets them too. When GitHub has no free machine for a system, the others are published, and `Re-run failed jobs` adds the missing binary; `Run workflow`, with a tag, builds them all again.
