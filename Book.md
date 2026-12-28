# The Hesychia Book

Hesychia compiles to C, then to a small native binary. It has two levels:

- **`managed`**: Python-like, the compiler infers types, borrows and ownership.
- **`manual`**: every annotation written out, plus low-level access.

---

## 1. Getting started

### Hello world
The entry point of every program.
```python
from io import print

managed fn main():
    print("Hello, Hesychia!")
```

### Commands
Build, run, test, and create projects.
```sh
hsy run main.hsy                 # build and run
hsy run -- verify                # the words after `--` go to the program
hsy build main.hsy --release     # optimized binary
hsy test                         # run @test functions
hsy new app                      # new project
hsy lsp                          # language server, started by the editor
```

### Comments
Notes for the reader; comments above a function, a struct or a field also serve as docs, shown by the editor on hover.
```python
# This is a comment
```

---

## 2. Values and variables

### Managed variables
Declare by assigning; the type is inferred.
```python
managed fn main():
    x = 5
    x += 1
    name = "Ada"
```

### Automatic widening
A managed variable grows its type when a value needs more room.
```python
count = 0                 # i32
count += 5000000000       # count becomes i64 for the whole function
```

### `mut` and `const`
Manual variables with a written type: `mut` changes, `const` stays.
```python
manual fn main():
    mut total: i64 = 0
    const limit: i64 = 10
    total += limit
```

### Number types
Integers of every width, floats, and sizes.
```python
const a: i8 = -5
const b: u64 = 42
const c: f64 = 3.14
const n: size = 10        # lengths and indexes
const big: u32 = 0b1010 | 0xff
```

### `bool` and `char`
Truth values and single characters.
```python
const ok: bool = True and not False
const letter: char = 'a'
```

### Arithmetic operators
Usual math, with `//` for integer division and `**` for powers.
```python
q = 17 // 5     # 3
r = 17 % 5      # 2
p = 2 ** 10     # 1024
```

`//` rounds toward zero, and `%` takes the sign of the left side. Python rounds down instead, so
the two differ on negative numbers.
```python
a = -7 // 2     # -3 (Python: -4)
b = -7 % 2      # -1 (Python: 1)
day = (day + 7 - 1) % 7   # the day before, from 0 to 6: add 7 first
```

### Bitwise operators
Work on the bits of integers.
```python
flags = 0b0101 & 0b0011 | 1 << 3 ^ ~0 >> 2
```

### Safe arithmetic
Overflow, division by zero and bad indexes stop the program; `wrapping_*` wraps on purpose.
```python
mut h: u32 = 4000000000
h = h.wrapping_add(500000000)
```

### Conversions
Change a number's type; `T(x)` stops the program if the value does not fit.
```python
const y: i32 = i32(3.99)          # 3
const s: Optional[u8] = u8.checked(300)   # None
const t: u8 = u8.truncate(300)    # 44, low bits
const bits: u32 = u32.reinterpret(1.0)
const q: char = char(34)          # '"'; stops on an invalid code point
const c: Optional[char] = char.checked(0xD800)   # None: a surrogate
const code: u32 = u32('A')        # 65
```

### Text to number
Parse a number from a string; failure raises `ParseError`, whose `text` is what was read
and `reason` says why ("not a whole number", "too large for `u8`").
```python
n = i64("42")
x = f64("2.5e1")
s = str(n)
try:
    u8("300")
except ParseError as e:
    print(e.reason)               # too large for `u8`
```
`base=` reads another base; its prefix is allowed:
```python
addr = u64("0x401000", base=16)
mask = u8("0b1010", base=2)
```

---

## 3. Strings

### `str`
UTF-8 text, measured in characters.
```python
s = "été"
len(s)          # 3
byte_len(s)     # 5
s = s + "!"
data = s.bytes()           # vector[u8], the UTF-8 bytes
back = str.from_bytes(data)  # Optional[str]; `manual` lends it a variable: str.from_bytes(&data)
text = str.from_any_bytes(data)  # str: bad bytes become �
path = r"C:\temp\new"     # raw: backslashes kept as written
```

### f-strings
Insert values into text.
```python
print(f"{name} is {age} years old")
print(f"{point}")    # Point(x=1, y=2)
```

### Format specs
Control width, alignment, precision and base.
```python
f"{pi:.2f}"     # 3.14
f"{n:,}"        # 1,234,567
f"{name:>6}"    #    Ada
f"{255:x}"      # ff
f"{0.256:.1%}"  # 25.6%
```

### String methods
Everyday text tools from the prelude.
```python
" hi ".strip()
"a,b".split(",")
"Hi".upper()
"-".join(parts)
"abc".starts_with("a")
"ell" in "hello"
s[1:3]
"say \"hi\"".quoted()   # the text as a literal, printed "say \"hi\""
```

### Templates
An f-string is written in the code. A template comes from outside it, like a translated
message or a format typed on the command line, and is filled when the program runs.
```python
template = load_message(language)          # "{name} is {age} years old"
line = template.format({"name": name, "age": f"{age}"})
# a `{name}` with no value raises FormatError
```

---

## 4. Control flow

### `if` / `elif` / `else`
Choose a branch.
```python
if n < 0:
    print("negative")
elif n == 0:
    print("zero")
else:
    print("positive")
```

### `while`
Repeat while a condition holds.
```python
while i < 10:
    i += 1
```

### `for` over a range
Count with `range(start, end, step)`.
```python
for i in range(1, 11):
    total += i
for j in range(10, 0, -3):
    print(f"{j}")
```

### `break`, `continue`, `pass`
Leave a loop, skip a turn, or do nothing.
```python
for i in range(10):
    if i == 2:
        continue
    if i == 5:
        break
    pass
```

### `match`
Pick a case by value or shape; every case must be covered.
```python
match n:
    case 0:
        print("zero")
    case 1 | 2 | 3:
        print("small")
    case other:
        print(f"{other}")
```

### Match guards
Add a condition to a case.
```python
match n:
    case x if x < 0:
        print("negative")
    case _:
        print("other")
```

---

## 5. Functions

### Functions
Name a piece of code with typed parameters and a result.
```python
manual fn square(x: i64) -> i64:
    return x * x
```

### Defaults and named arguments
Leave out a parameter, or pass it by name.
```python
manual fn shift(dx: i32, dy: i32 = 1) -> i32:
    return dx + dy

shift(10)
shift(10, dy=5)
```

### Parameter modes
Say how a function receives a value: read `&`, change `&mut`, keep `owned`.
```python
manual fn show(v: &vector[i32]): ...
manual fn add(v: &mut vector[i32]): ...
manual fn keep(owned v: vector[i32]): ...
```

### Inferred modes
In `managed`, the mode comes from the body, and calls borrow by themselves.
```python
managed fn add_one(v: vector[i32]):   # &mut, since it pushes
    v.push(1)

managed fn main():
    v = vector[i32]()
    add_one(v)
```
A change to what a parameter holds is seen by the caller, whatever its type. Another value given to a parameter stays in the function, and so does one given to a loop variable: it is the turn's own copy.
```python
managed fn clean(name: str) -> str:
    name = name.strip()               # the caller keeps its text
    return name

managed fn move_to(p: Point, x: i32):
    p.x = x                           # the caller sees it

for line in lines:
    line = line.strip()               # `lines` stays as it is
for x in &mut values:
    x *= 2                            # `values` is changed
```
Arguments are computed in the order they are written.

### Tuples
Group values; read by position, or unpack.
```python
manual fn pair() -> (i64, str):
    return (1, "a")

p = pair()
print(f"{p[0]} {p[1]}")
n, s = pair()
m, _ = pair()        # `_` discards, as often as needed; it cannot be read
```

### Function values
Pass a function as a value, compatible with C function pointers.
```python
manual fn apply(f: fn(i32) -> i32, x: i32) -> i32:
    return f(x)
```
One that can fail says so in its type, `fn(i32) -> i32 raises TooBig`: see [Functions that raise](#functions-that-raise).

### Lambdas
A one-expression function written in place.
```python
apply(lambda (x: i32) -> i32: x * 2, 21)
```

### Captures
Let a lambda use outer variables, always by reference, passed as `&fn`.
```python
manual fn each(values: &vector[i32], f: &fn(i32)): ...

mut seen: vector[i32] = []
each(&values, lambda [&mut seen] (x: i32): seen.push(x))
```

### Nested functions
Define a function inside another, with optional captures.
```python
manual fn main():
    mut lines: vector[str] = []

    manual fn record[&mut lines](x: i32):
        lines.push(f"{x}")

    record(1)
```

---

## 6. Collections

### Lists and `vector`
A growable list; `[1, 2, 3]` builds one. Any bracketed list may end with a `,`, as when each item has its own line.
```python
v = [1, 2, 3]
v.push(4)
last = v.pop()
v.insert(0, 9)
v.remove(1)
print(f"{len(v)} {v[0]}")
```

### Vector methods
Search, sort and slice from the prelude.
```python
v.sort()
v.reverse()
v.contains(3)
v.count(1)
part = v[1:3]
3 in v
v.swap(0, 1)
```

### `array`
A fixed-size list, sized at compile time.
```python
const a: array[i32, 4] = [1, 2, 3, 4]
```

### Iterating a vector
Read items with `&v`, change them with `&mut v`.
```python
for x in &values:
    print(f"{x}")
for x in &mut values:
    x *= 2
```

### Characters of a text
Read a text one character at a time: each one is a `char`.
```python
for c in "a1b2":
    if c >= '0' and c <= '9':
        print(f"digit {c}")
```

### Keys of a `dict`, items of a `set`
Go over them in the order they were added. `manual` writes `for name in &ages:`.
```python
for name in ages:
    print(f"{name} {ages[name]}")
for tag in tags:
    print(tag)
```

### Unpacking in loops
Take each item apart in the loop header.
```python
for name, age in ages.items():
    print(f"{name} {age}")
```

### Conditional expressions
Choose between two values in one line; only the chosen one is computed.
```python
label = "even" if n % 2 == 0 else "odd"
size = len(name) if name is not None else 0
grade = "A" if score >= 90 else "B" if score >= 80 else "C"
```

### List comprehensions
Build a list from another in one line.
```python
evens = [x * 2 for x in v if x > 0]
```

### `dict`
Map keys to values, kept in insertion order.
```python
ages = dict[str, i32]()
ages["ana"] = 31
ages["ana"] += 1
"ana" in ages
ages.get("eve")      # None
d = {"a": 1, "b": 2}  # a literal
empty = dict[str, i32]()  # `{}` only where its type is known
```

### `set`
Unique values.
```python
seen = {1, 2}
seen.add(3)
both = seen.intersection(other)
```

### Built-in helpers
Common functions on numbers and lists.
```python
min(a, b)
max(v)
sum(v)
```

### Sort, group and count
On a list of values, or of structs with `by=` and the name of a field.
```python
for user in sorted(users, by="age", reverse=True):      # a sorted copy
    print(user.name)

for word, times in tally(words):                        # the most frequent first
    print(f"{word} {times}")

cities = group(users, by="city")                        # {"Lyon": [...], "Paris": [...]}
once = unique(users, by="email")                        # the first of each
for part in batches(users, 100):                        # lists of 100
    db.insert("users", part)
```

### Show anything
```python
show(users)      # a table, a column for each field
show(config)     # one field to a line
show(data)       # bytes, in hexadecimal and as text
```

### Ask a question
```python
name = ask("Your name? ")
age = ask[i64]("Your age? ", default=18)     # again until it is a number
if ask[bool]("Go on? "):                     # y or n
    word = ask("Password? ", hidden=True)
```
When nobody can answer, as in a task that cron starts, the default is given; without one, `IoError` is raised.

### Show progress
```python
for i in range(len(files)):
    copy(files[i])
    progress(i + 1, len(files), "Copying")   # Copying [############------------]  50%  3 s left
```

### Compare two texts
Line by line; two lists too, item by item.
```python
d = diff(old, new)
if not d.same():
    print(f"{d}")                            # - the lines gone, + the lines added
```

### Take a part of a text
```python
title = between(page, "<title>", "</title>")  # None if it is not there
```

---

## 7. Optional values

### `Optional[T]` and `None`
A value that may be absent.
```python
manual fn find(v: &vector[i32], x: i32) -> Optional[size]:
    for i in range(len(v)):
        if v[i] == x:
            return i
    return None
```

### Narrowing
After an `is not None` test, the value is used directly. After `if x is None:` whose block leaves (`return`, `raise`, `break` or `continue`), `x` is used directly below it.
```python
found = find(v, 7)
if found is not None:
    print(f"at {found}")

for item in items:
    if item is None:
        continue
    print(f"{item}")
```
A `while` narrows too, and the value may then be replaced for the next turn:
```python
line = next_line(f)
while line is not None:
    print(line)
    line = next_line(f)
```
Parameters narrow the same way, and a plain value can be given to one that may be `None`:
```python
managed fn shout(text: Optional[str]) -> str:
    if text is not None:
        return text.upper()
    return ""

print(shout("abc"))
```
Changing what the value holds, `x.name = "new"`, keeps it narrowed. Giving `x` itself another value ends it, for everything that may run afterwards: test `x` again.

---

## 8. Structs

### `struct`
Group named fields into one type.
```python
managed struct Point:
    x: i32
    y: i32

p = Point(x=1, y=2)
print(f"{p.x}")
```

### Field defaults
A field that may be left out.
```python
managed struct Options:
    path: str
    mode: str = "fast"
    retries: i64 = 3

o = Options(path="a")
```
`[]` and `{}` are defaults too, for an empty `vector`, `dict` or `set`, and so for a parameter: `managed fn get(url: str, headers: dict[str, str] = {})`. A new empty one is made each time the value is left out.

### Methods
Functions attached to a type, receiving `self`.
```python
manual struct Point:
    x: i32
    y: i32

    method sum(&self) -> i32:
        return self.x + self.y

    method shift(&mut self, dx: i32):
        self.x += dx

    method origin() -> Point:        # static
        return Point(0, 0)
```

### Managed methods
A plain `self`; its mode is inferred.
```python
managed struct Counter:
    hits: vector[i32]

    method record(self, n: i32):
        self.hits.push(n)
```

### `priv`
Keep a field or item visible only inside its file.
```python
manual struct Account:
    owner: str
    priv balance: i64
```

### Recursive structs
In `managed`, a field holding its own type goes to the heap by itself.
```python
managed struct Node:
    value: i32
    next: Optional[Node]
```

---

## 9. Enums

### Simple enums
A type with a fixed list of cases.
```python
managed enum Color:
    Red
    Green
    Blue

c = Color.Green
```

### Enums with data
Each case carries its own fields (`manual`).
```python
manual enum Shape:
    Circle(radius: f64)
    Rect(width: f64, height: f64)
    Empty
```

### Matching enums
Open a case and bind its fields.
```python
match shape:
    case Shape.Circle(r):
        return 3.14 * r * r
    case Shape.Rect(w, h):
        return w * h
    case Shape.Empty:
        return 0.0
```

### Nested patterns
Each field of a variant is itself a pattern: a name, `_`, a literal, `None` or another variant.
```python
match tok:
    case Tok.Sym(Sym.LParen):
        return "open"
    case Tok.Int(0):
        return "zero"
    case Tok.Int(_) | Tok.Float(_):
        return "number"
    case Tok.Ident(name):
        return name
    case _:
        return "other"
```
A `|` joins patterns; each option binds the same names, of the same types, and the one that matches gives them.
```python
match value:
    case Value.Text(t) | Value.Date(t):
        print(t)
    case _:
        pass
```
On an `Optional`, a variant or a literal tests the value it holds; `None` is a case of its own.
```python
match found:
    case None:
        print("absent")
    case Shape.Circle(r):
        print(f"{r}")
    case _:
        pass
```

### Matching by reference
`match &x:` binds parts as references and keeps `x` whole.
```python
match &shape:
    case Shape.Circle(r):
        print(f"{r}")
    case _:
        pass
```
The parts are read before `x` is given another value; `.copy()` keeps one for after.

### Changing through a match
`match &mut x:` binds each part as a `&mut` reference: changing it changes `x`.
```python
match &mut item:
    case Item.Fn(name, calls):
        calls += 1
        name = name + "!"
    case _:
        pass
```

---

## 10. Errors

### `raises` and `raise`
Declare and throw the errors a function can fail with.
```python
manual struct TooBig:
    value: i32

manual fn check_size(n: i32) -> i32 raises TooBig:
    if n > 100:
        raise TooBig(value=n)
    return n
```

### `check`
Mark a call that can fail in `manual`; the error goes up.
```python
manual fn double(n: i32) -> i32 raises TooBig:
    return check check_size(n) * 2
```

### `try` / `except`
Catch errors by type, by variant, or all the rest.
```python
try:
    print(f"{check parse(s)}")
except ParseError.InvalidChar(pos):
    print(f"bad char at {pos}")
except TooBig as e:
    print(f"{e.value}")
except _e:
    print("other error")
```

### Several error types
`|` lists them; `match` on the caught error tells them apart.
```python
manual fn open(n: i32) -> i32 raises NotFound | Denied: ...

except e:
    match e:
        case NotFound as m:
            print(m.path)
        case Denied:
            print("denied")
```

### Functions that raise
Take a function that can fail: `E` stands for whatever it raises.
```python
manual fn retry[T, E](work: &fn() -> T raises E, times: i64) -> T raises E:
    for _ in range(times - 1):
        try:
            return check work()
        except _:
            pass
    return check work()

rows = retry(lambda () -> str: fs.load[str]("rows.txt"), 3)      # raises what `fs.load` raises
```
A function that never raises is taken too: calling `retry` with it raises nothing.

### Managed errors
No `check` needed; `raises` is inferred.
```python
managed fn double(n: i32) -> i32:
    return validate(n) * 2
```
In a debug build, a panic also says where it happened: `at src/main.hsy:12`. A release build
carries no file names. An error that escapes `main` stops the program and says what it holds:
`error: IoError(path='data.txt', reason='No such file or directory') was raised and not caught`.

### `panic`
Stop the program at once with a message.
```python
panic("unreachable state")
```

---

## 11. Ownership and memory

### Moves
Assigning or passing an owned value hands it over; the old name is closed.
```python
manual fn shout(owned text: str) -> str:
    return text + "!"

const a: str = "hi"
const b: str = shout(a)     # `a` is moved
```

### Borrows
Lend a value with `&` to read or `&mut` to change.
```python
bump(&mut counter)
print(f"{length(&segment)}")
```
A method that changes `self` can be given numbers and other copied values of it, read before it runs: `self.place(self.filled)`. Separate fields are separate values: `self.log.add(&self.url)`.

A value made on the spot is lent too, then released after the call: `length(&f"{a}{b}")`, `count(&s.rest())`.

### `.copy()`
Make an independent duplicate.
```python
const b: Point = a.copy()
```

### `take()`
Move a `str`, `vector`, `Optional`, `dict` or `set` out of a field: an empty one stays in its place.
```python
manual struct Builder:
    items: vector[str]

    method finish(&mut self) -> vector[str]:
        return self.items.take()    # `self.items` is now `[]`
```

### Copied structs
A struct without `Drop` whose fields are all copied (numbers, `bool`, `char`, plain enums, other such structs) is copied like a number: no `&` or `owned`, and the original stays usable.
```python
manual struct Span:
    line: u32
    col: u32

manual fn next_line(s: Span) -> Span:
    return Span(line=s.line + 1, col=1)

const a: Span = Span(line=1, col=4)
const b: Span = next_line(a)    # `a` is still usable
```

### Automatic release
Owned memory is freed when its variable leaves scope.
```python
if True:
    const tmp: str = "freed at the end of this block"
```

### Managed copies
Where a move would be refused, `managed` inserts a copy; `--warn-copies` lists them.
```python
v = [1, 2]
a = v
b = v       # copied
```

### `heap[T]`
Put a value on the heap, often for recursive types.
```python
manual struct Node:
    value: i32
    next: Optional[heap[Node]]

const list: Node = Node(1, allocate(Node(2, None)))
const b: heap[Node] = allocate(Node(3, None))
const inner: Node = deallocate(b)    # the value back, its memory released
```

### `shared[T]`
One value with several owners, cycles collected (`managed`).
```python
alice = shared(Person(name="alice", friends=[]))
bob = shared(Person(name="bob", friends=[]))
alice.friends.push(bob)
bob.friends.push(alice)
```
A loop, a call or a `match` that is using a part of a `shared` value holds it in place: releasing that part meanwhile, through any owner, stops the program with a message. Loop over a `.copy()` to change the original.
```python
for name in group.names.copy():
    group.names.push(name + "!")
```

### `Drop`
Run code just before a value is released.
```python
manual struct File(Drop):
    name: str

    method drop(&mut self):
        print(f"closing {self.name}")
```
A value that implements `Drop` is never copied, so it stays in the value that holds it. Keep that value in a variable to use it: `open_archive().file` is refused.
```python
const archive: Archive = open_archive()
print(archive.file.name)
```

---

## 12. Traits and generics

### Traits
A set of methods a type promises; methods may have defaults.
```python
trait Shape:
    method area(&self) -> f64
    method describe(&self) -> str:
        return f"area {self.area()}"

manual struct Square(Shape):
    side: f64

    method area(&self) -> f64:
        return self.side * self.side
```

### Operator traits
`Add`, `Sub`, `Mul`, `Div`, `Mod`, `Equal`, `Order` give a type its operators; `Div` gives both `/` and `//`.
```python
manual struct Vec2(Add):
    x: i32
    y: i32

    method add(&self, other: &Vec2) -> Vec2:
        return Vec2(self.x + other.x, self.y + other.y)

const v: Vec2 = Vec2(1, 2) + Vec2(3, 4)
```

### Collection traits
`Index`, `IndexSet`, `Contains`, `Slice`, `Len` give a type `c[k]`, `in`, `c[a:b]`, `len(c)`.
```python
manual struct Bag(Len, Contains):
    items: vector[i32]

    method len(&self) -> size:
        return len(self.items)

    method contains(&self, item: &i32) -> bool:
        return self.items.contains(item)
```

### `@derive`
Write `Equal`, `Order`, `Hash` and `Show` from the fields.
```python
@derive(Equal, Order, Hash, Show)
manual struct Point:
    x: i32
    label: str
```

### Generic functions
One function for many types, limited by trait bounds.
```python
manual fn total[T: Add](values: &vector[T], owned start: T) -> T:
    mut sum: T = start
    for i in range(len(values)):
        sum = sum + values[i]
    return sum
```

### Generic structs and enums
Types with type parameters.
```python
manual struct Pair[T]:
    first: T
    second: T

manual enum Result[T, E]:
    Ok(value: T)
    Err(error: E)

const p: Pair[i32] = Pair(1, 2)
```

### Value parameters
A type parameter that is a compile-time integer.
```python
manual fn total[N: size](values: &array[i64, N]) -> i64:
    mut sum: i64 = 0
    for i in range(N):
        sum += values[i]
    return sum
```

---

## 13. Modules and projects

### Imports
A file is a module, a folder is a package.
```python
import shop.cart              # shop/cart.hsy, used as cart.name
import fs                     # its types too: fs.Stat
from io import print
from lib.util import twice as double
```
In a package, a name taken with `from` from another of its modules is offered too: `from parts import Square` in `lib.hsy` makes `shapes.Square` available to those who `import shapes`.

### Projects
`hesychia.toml` names the project, its dependencies and settings.
```toml
[project]
name = "app"
version = "0.1.0"

[dependencies]
math = { path = "../math" }
text = { git = "https://example.com/text.git", tag = "v1.0" }

[settings]
links = ["curl"]
targets = ["x86_64-linux-gnu", "x86_64-windows-gnu"]
```

### Dependencies
`hsy` adds, updates and removes Git dependencies.
```sh
hsy add https://example.com/text.git --tag v1.0
hsy update text
hsy list
hsy remove text
```

### `.env`
`hsy run` gives the program the variables of the project's `.env`.
```sh
API_URL=https://example.com
```
```python
url = os.env("API_URL")
```

### Several binaries
One `[[bin]]` per program; `hsy build` builds them all.
```toml
[[bin]]
name = "Colleen"
path = "Colleen.hsy"

[[bin]]
name = "Grace"
path = "Grace.hsy"
```
```sh
hsy run --bin Grace
```

### Attached files
Write a model or any data file into the binary, so that it runs alone, and read it in place.
```toml
[[bin]]
name = "agent"
path = "src/main.hsy"
attach = ["models/qwen2.5-0.5b.Q4_K_M.gguf"]
```
```python
model = llm.load(fs.attached("qwen2.5-0.5b.Q4_K_M.gguf"))
```

### Cross-compiling
Build for another machine.
```sh
hsy build main.hsy --target x86_64-windows-gnu
```

---

## 14. Compile time

### `comptime` constants
Values computed while compiling.
```python
comptime BLOCK: size = 256 * 4
comptime PRIMES: array[i32, 4] = [2, 3, 5, 7]
comptime NAME: str = "Grace"
comptime KID: str = NAME + "_kid.hsy"
```
A text constant is stored once and stays in place: `manual` lends it (`shout(&NAME)`) or owns a copy (`NAME.copy()`); `managed` copies it by itself.

### `comptime if`
Keep only the code for the target machine.
```python
comptime if target.os == "windows":
    extern fn GetTickCount() -> u32
else:
    extern fn clock() -> i64
```

### `comptime assert`
Stop compiling when a condition fails.
```python
comptime assert(size_of[u64]() == 8, "u64 must be 8 bytes")
```

### `comptime fn`
A function run by the compiler, on values or types: numbers, `bool`s, texts, cases of enums. In code, its value takes the type it declares.
```python
comptime fn fact(n: i64) -> i64:
    if n <= 1:
        return 1
    return n * fact(n - 1)

comptime N: i64 = fact(5)
```

### Reflection
Loop over the fields of a struct at compile time.
```python
comptime for f in fields(T):
    print(f"{f.name} = {field(x, f)}")
```

### Embedded files
A file placed in the program when compiling, from the folder of this file.
```python
help = embed("data/help.txt")        # str
logo = embed_bytes("data/logo.png")  # vector[u8]
me = source()                        # this file, as it was compiled
where = f"{file_name()}:{line()}"   # "src/main.hsy:12"
```

### Layout queries
Size and alignment of a type.
```python
size_of[i64]()      # 8
align_of[i128]()    # 16
```
Inside a function, they work on every type. Module-level `comptime` code runs before struct fields are resolved: there, they work on types laid out without a struct's or an enum's fields (numbers, pointers, plain enums, arrays and tuples of them), and the size of a struct is asked inside a function.

---

## 15. Concurrency

### Threads
Run a function on another thread and get its result.
```python
from thread import spawn

t = spawn(square_sum, 100)
print(f"{t.join()}")
```

### Channels
Send values between threads.
```python
from thread import channel

tx, rx = channel[str]()
tx.send("hello")
msg = rx.receive()       # None once every sender is gone
```

### `atomic`
A number or bool safely shared by threads.
```python
from thread import atomic

counter = atomic(0)
counter.add(1)
print(f"{counter.load()}")
```

### `mutex`
A value reached by one thread at a time, inside `with`.
```python
from thread import mutex

total = mutex(0)
with total as n:
    n += 1
```

### Scoped threads
Threads that borrow local values; the block waits for them.
```python
from thread import scope

with scope() as s:
    low = s.spawn(part_sum, &values, 0, 500)
    high = s.spawn(part_sum, &values, 500, 1000)
    print(f"{low.join() + high.join()}")
```

### `parallel for`
Spread a loop over every core.
```python
parallel for x in &mut values:
    x *= 2
```

### `select`
Wait for the first ready channel, with a timeout or `else`.
```python
select:
    case msg = rx.receive():
        print(f"{msg}")
    case time.sleep(2, unit=time.Unit.S):
        print("timeout")
```

---

## 16. Low level (`manual`)

### `extern fn`
Call a C function.
```python
extern fn printf(fmt: ptr[u8], ...) -> i32

printf("%d\n".to_c(), 42)
```

### `@symbol`
Give an extern function a name of its own.
```python
@symbol("abs")
extern fn c_abs(x: i32) -> i32
```

### C callbacks
Pass a `manual` function to C.
```python
extern fn qsort(base: ptr[i32], count: size, width: size, compare: fn(ptr[i32], ptr[i32]) -> i32)

manual fn descending(a: ptr[i32], b: ptr[i32]) -> i32:
    return b[0] - a[0]

qsort(ptr(&mut values[0]), 5, size_of[i32](), descending)
```

### Pointers
Raw, unchecked memory access.
```python
const p: ptr[i32] = ptr(&mut values[0])
p[2] = 7
const q: ptr[i32] = p + 2
const bytes: ptr[u8] = ptr[u8](p)
p.volatile_write(p.volatile_read() + 1)
```

### Arenas
Many values released together, from pages of memory taken from the system.
```python
import mem

mut a: mem.Arena = mem.arena()
const p: mem.Ref[Point] = a.put(Point(1, 2))
a[p].x = 10
const raw: mem.Ref[u8] = a.bytes(256)
a[raw, 0] = 255
a.reset()    # releases everything; `p` and `raw` stop working
```
Each `a[r]` checks that `r` still belongs to `a`: using `p` after the `reset` stops the program with a message.

### `@packed` and `@align`
Control a struct's memory layout.
```python
@packed
manual struct Header:
    tag: u8
    length: u32

@align(16)
manual struct Block:
    value: u8
```

### `asm`
Inline Intel assembly with operands bound to registers.
```python
mut sum: u64 = a
asm(inout("rax") sum, in("rcx") b):
    "add rax, rcx"
```

### `SIMD`
Act on several numbers at once.
```python
const a: SIMD[f32, 4] = SIMD[f32, 4](1.0, 2.0, 3.0, 4.0)
const twos: SIMD[f32, 4] = SIMD[f32, 4](2.0)
const p: SIMD[f32, 4] = a * twos
print(f"{p[0]}")
```

### SIMD conversions and shifts
Change the type of every lane, shift every lane, and read lanes from any address.
```python
const words: SIMD[i32, 4] = ptr[SIMD[i32, 4]](ptr(&bytes[1]))[0]
const low: SIMD[i32, 4] = words & SIMD[i32, 4](15)
const high: SIMD[i32, 4] = (words >> 4) & SIMD[i32, 4](15)
const f: SIMD[f32, 4] = SIMD[f32, 4](low)
```

### `multiply_pairs`
Multiply 16-bit lanes and add them by pairs, into 32-bit lanes.
```python
const a: SIMD[i16, 8] = SIMD[i16, 8](1, 2, 3, 4, 5, 6, 7, 8)
const sums: SIMD[i32, 4] = multiply_pairs(a, a)
print(f"{sums[0]}")
```

### `@panic_handler`
Run code before the program stops on a fault.
```python
@panic_handler
manual fn on_panic(message: &str):
    print(f"handled: {message}")
```

---

## 17. Testing

### `@test`
A function run by `hsy test`.
```python
from testing import expect, equal

@test
managed fn sorts():
    v = [3, 1, 2]
    v.sort()
    equal(v, [1, 2, 3])
    expect(len(v) == 3)
```

---

## 18. Standard library

### `io`
Read and write text.
```python
from io import print, input, read, stdin, stderr

name = input("name? ")
print("oops", to=stderr)
line = read(stdin)
```

### `fs`
Files and folders. Read and write a file in one line: its text, or your struct in the format its name says, `.json`, `.toml`, `.yaml` or `.csv`.
```python
import fs

notes = fs.load("notes.md")                       # its text
config = fs.load[Config]("config.yaml")
users = fs.load[vector[User]]("users.csv")
fs.save("config.toml", config)
```
One step at a time:
```python
f = fs.open("out.txt", fs.Mode.Write)
print("hi", to=f)
data = fs.read_bytes("in.bin")
path = fs.join("data", "sales.csv")
```

Set permissions, and make links:
```python
fs.set_mode("deploy.sh", 0o755)
fs.link("current", to="releases/42")
print(fs.read_link("current"))         # releases/42
```
On Windows, `set_mode` takes `0o444` and `0o666`, and links need its developer mode; anything else raises `IoError`.

### `fs.map`
A file's bytes in memory, read from the disk as they are used.
```python
m = fs.map("model.gguf")
print(f"{len(m)} {m[0]}")
header = m.bytes(0, 16)
```

### `archive`
Pack a folder, and unpack what you receive: the end of the name gives the format, `.tar`, `.tar.gz`, `.tgz` or `.zip`.
```python
import archive

archive.create("backup.tar.gz", "site")          # the number of files
archive.extract("backup.tar.gz", "restored")     # gives restored/site
for entry in archive.list("release.zip"):
    print(f"{entry.path} {entry.size}")
```
Keep dated backups, here the 7 newest:
```python
archive.backup("site", into="backups", keep=7)   # backups/site-2026-12-28-141500.tar.gz
```
Everything extracted stays inside the folder you name. A file already there is kept and raises `ArchiveError`, unless you say `overwrite=True`; past 1 GiB, say how much you accept with `limit=`.

Bytes in memory:
```python
small = archive.compress(data)       # gzip
data = archive.decompress(small)
```

### `math`
Common math functions and constants.
```python
import math

math.sqrt(2.0)
math.sin(math.pi)
math.log(8.0, base=2.0)
```

### `stats`
Sum up a list of numbers.
```python
import stats

stats.mean(v)
stats.median(v)
stats.quantile(v, 0.9)                 # nine values in ten are under it
stats.deviation(v)
stats.correlation(a, b)                # from -1 to 1
stats.winsorized_mean(v, cut=0.05)     # the extremes brought back to the 5% and 95% limits
```
An empty list raises `StatsError`.

### `time`
Clocks, durations and dates.
```python
import time

start = time.now()
time.sleep(10, unit=time.Unit.Ms)
print(f"{time.elapsed(start, unit=time.Unit.Ms)}")
```
Dates are read as timestamps, in seconds:
```python
t = time.parse("2026-12-23T09:53:00+02:00")
u = time.parse("23/12/2026", format="dd/mm/yyyy")
print(f"{time.date(t)} {(t - u) / 3600.0}")
```
They are written in UTC, or where the computer is, in the format you choose:
```python
print(f"{time.date(t, zone=time.Zone.Local)}")
print(time.format(t, "yyyy-mm-dd HH:MM:SS", zone=time.Zone.Local))
```
Small letters are the date, capitals the time: `mm` is the month, `MM` the minutes.

### `os`
Command line, environment and processes.
```python
import os

words = os.args()
home = os.env("HOME")
os.set_env("MODE", "test")
code = os.run(["git", "status"])
o = os.output(["git", "status"], cwd="project")
text = str.from_any_bytes(o.out)
```
Give a program 30 seconds: past them, it is stopped with those it started, and `IoError` is raised (`timed out`).
```python
o = os.output(["git", "fetch"], timeout=30.0)
```
Start a program and talk to it while it runs:
```python
p = os.start(["python3", "-i"])
print("1 + 1", to=p.input)
print(f"{io.read(p.out)}")     # '2'
code = p.wait(timeout=10.0)    # closes its input and waits; `p.stop()` ends it now
```
Finish the work under way when Docker, systemd or Ctrl-C asks the program to stop:
```python
while not os.stopping():
    work()
```

### `log`
Tell what a program does, line by line, on its errors.
```python
import log

log.info("import done", {"rows": "120"})     # 2026-12-27 15:40:12Z INFO import done rows=120
log.error("no answer")
```
Write more, for a program that gathers logs, in a file:
```python
file = fs.open("run.log", fs.Mode.Append)
log.setup(level=log.Level.Debug, form=log.Form.Json, to=file)
```

### `term`
Keys as they are pressed, and the screen.
```python
import term

term.clear()
k = term.key(timeout=0.3)   # None after 0.3 s without a key
if k == 'q':
    print("bye")
```

### `random`
Random numbers.
```python
import random

n = random.int(1, 6)
pick = random.item(v)
random.shuffle(v)
```

### `args`
Read the command line into a struct.
```python
import args

managed struct Options:
    # The file to read
    source: str
    retries: i64 = 3
    @short("v")
    verbose: bool = False

o = args.from_command_line[Options]()   # tool a.txt --retries 5 -v
t = args.parse[Options](words)          # given words; raises ArgsError
```

### `scan`
Read a text piece by piece, for a parser of your own.
```python
import scan
from scan import Class

s = scan.over("port = 8080")
key = s.take_while(Class.Word)    # "port"
s.skip_space()
s.expect("=")                     # raises ScanError(line, column, reason) if absent
s.skip_space()
port = i64(s.take_while(Class.Digit))
```

### `toml`
Read a configuration file: the struct is its schema.
```python
import toml

manual struct Bin:
    name: str
    path: str

manual struct Manifest:
    bin: vector[Bin]          # [[bin]] tables
    links: Optional[vector[str]]

m = toml.parse[Manifest](text)
value = toml.parse(text)          # a toml.Value, without a type
text = toml.to_text(m)            # and back
```

### `sqlite`
Keep data in a database that is one file.
```python
import sqlite

managed struct User:
    name: str
    age: i64

db = sqlite.open("data.db")
db.create[User]("users", if_missing=True)
db.insert("users", User(name="ann", age=31))     # or a list of them
```
Ask for rows: `?` takes the items of a list, `:name` the field of that name of a struct.
```python
adults = db.query[User]("SELECT * FROM users WHERE age >= ?", [18])
count = db.query[i64]("SELECT count(*) FROM users")[0]
db.run("UPDATE users SET age = :age WHERE name = :name", user)
```
Keep several changes together, all or none:
```python
t = db.transaction()
db.insert("users", team)
db.run("DELETE FROM waiting")
t.commit()     # an error before it undoes them all
```

### `yaml`
Read the files of Compose, Kubernetes, Ansible or a continuous integration tool, and write them.
```python
import yaml

config = yaml.parse[Config](text)
manifests = yaml.parse_all[Manifest](text)     # documents separated by `---`
text = yaml.to_text(config)
print(json.to_text(yaml.parse(text)))          # YAML to JSON
```
`true` and `false` are booleans; `no`, `on` and `0644` are texts.

### `json`
Read and write JSON as structs.
```python
import json

user = json.parse[User](text)
value = json.parse(text)          # a json.Value, without a type
print(json.to_text(user, indent=2))
```
A field that the text leaves out takes its default, or `None` for an `Optional`; without either, `JsonError` says which one is missing. `toml` does the same.

### `csv`
Load and write tables.
```python
import csv

rows = csv.load[dict](f)          # from a file
table = csv.parse[vector](text)   # from a text
csv.dump(rows)
print(csv.to_text(table, sep=";"))
```
A struct reads each row, its fields from the columns of their names:
```python
users = csv.load[User](f)         # vector[User]
csv.dump(users)                   # the field names, then a row each
```
A file from a spreadsheet, whatever its encoding, separator and decimal comma:
```python
table = csv.tidy(fs.read_bytes("sales.csv"))    # the column names, then the rows
```

### `sql`
The rows of an SQL export, without a database.
```python
import sql

tables = sql.parse(text)          # each table's name to its rows
for name, rows in tables.items():
    print(f"{name}: {rows[0]}")   # the column names come first
print(csv.to_text(tables["users"]))
```

### `re`
Regular expressions in Python's syntax.
```python
import re

m = re.search(r"(\d+)", "abc 42")
if m is not None:
    print(m.group(1))
```

### `url`
Parse and build URLs.
```python
import url

u = url.parse("https://a.com:8080/p?q=1")
print(f"{u.host} {u.port}")
if u.scheme == url.Scheme.Https:
    print("secure")
```

### `html`
Read the tags and the text of a page, given as bytes.
```python
import html

for tag in html.tags(page):
    if tag.name == "a":
        href = html.attribute(tag, "href")   # Optional[str]
        if href is not None:
            print(href)
print(html.text(page))
safe = html.escape(name.bytes())
```

### `http`
Ask an API, and get your struct:
```python
import http

user = http.call[User]("https://api.example.com/users/1")
made = http.call[User]("https://api.example.com/users", send=new_user, key=key)
```
With `send=`, it is a POST; `verb=http.Verb.Put` asks for something else. An answer that is not a success raises `HttpError`. When the request may safely be sent twice, try again in a loop:
```python
for _ in range(3):
    try:
        user = http.call[User](address)
        break
    except http.HttpError as e:
        print(e.reason)
        time.sleep(1.0)
```

Every part of an answer, for requests to `http://` and `https://` addresses:
```python
r = http.get("https://example.com/")
if r.status == http.Status.Ok and http.media_type(r) == "text/html":
    tags = html.tags(r.body)
print(f"{http.code(r.status)} {r.final_url}")
sent = http.post("https://example.com/search", "q=tea".bytes())
```
Read an answer line by line, as the server sends it:
```python
answer = http.post_stream("https://example.com/logs", "from=today".bytes())
while True:
    line = answer.line()
    if line is None:
        break
    print(line)
```
Read a page of the web:
```python
page = http.page("https://example.com")
print(f"{page.title} {len(page.links)} {len(page.images)}")
print(page.text)
```
Answer requests, until Ctrl-C:
```python
managed fn answer(request: http.Request) -> Optional[User]:
    return find_user(request.path)        # sent as JSON; None is "404 Not Found"

http.serv(answer, port=8080)
```
A text is sent as a page, and an `http.Response` as it is, to choose the status. When your function raises, the client is told "500 Internal Server Error" alone, the reason goes to the logs, and the server goes on. Only your machine can ask, unless you say `host="0.0.0.0"`.

The same step by step:
```python
listener = net.listen("127.0.0.1", 8080, timeout=5.0)
while True:
    try:
        conn = net.accept(listener)
        request = http.receive(conn)
        if request is not None and http.is_local(request):
            http.respond(conn, page.bytes())
    except IoError as _:
        pass                                      # nobody came, or a client left
```

### `http.Session`
Requests that share a connection and cookies.
```python
session = http.Session()
session.post("https://site/login", "user=ann&pw=secret".bytes())
profile = session.get("https://site/profile")     # the login cookie goes with it
session.set_cookie("site", "PHPSESSID", "abc123")
sid = session.cookie("site", "PHPSESSID")         # Optional[str]
session.close()
```

### `net`
TCP and UDP connections.
```python
import io
import net

conn = net.connect("example.com", 80)
print("GET / HTTP/1.0\r\n\r\n", to=conn)
reply = io.read(conn, end="")

sock = net.udp("0.0.0.0", 9000)
net.send(sock, "ping".bytes(), "10.0.0.2", 9000)   # a message is bytes
data, sender = net.receive(sock)                   # vector[u8], "host:port"
```

### TLS
The same connection, encrypted; the certificate is checked.
```python
conn = net.connect_tls("example.com", 443)
test = net.connect_tls("localhost", 8443, verify=False)   # self-signed
```

### TLS servers and certificates
Make a certificate authority, sign a server certificate with it, and serve TLS.
```python
ca = net.certificate("Lab CA", authority=True)
cert = net.certificate("localhost", names=["127.0.0.1"], signer=ca)
listener = net.listen_tls("0.0.0.0", 8443, cert)
conn = net.accept(listener)                          # a TLS connection

client = net.connect_tls("localhost", 8443, authority=ca)
quick = net.certificate("localhost")                 # self-signed
saved = net.load_certificate("server.pem", "server.key")
```

### `crypto`
Encrypt data with a key: `decrypt` raises `CryptoError` when it was changed, or for another key.
```python
import crypto

key = crypto.random_key()
sealed = crypto.encrypt(data, key)
data = crypto.decrypt(sealed, key)
```
Keep a password as a text it cannot be read back from, and check one:
```python
stored = crypto.hash_password("correct horse")
crypto.check_password("correct horse", stored)     # True
```
Make a key from a password; the salt stays beside the encrypted data:
```python
salt = random.sys_bytes(16)
key = crypto.password_key("correct horse", salt)
```
Sign data, for others to check with your public key:
```python
key = crypto.new_key(crypto.Curve.Ed25519)
public = crypto.public_key(key, crypto.Curve.Ed25519)
signature = crypto.sign_data(data, key)
crypto.verify_data(data, signature, public)        # True
```
Digests and tags:
```python
digest = crypto.hash(data, crypto.Algo.Sha256)
tag = crypto.hmac(secret, data, crypto.Algo.Sha256)
```

### `binary`
Read and write numbers in byte buffers, with bounds checks.
```python
import binary

n = binary.read_u32(data, 0, binary.Order.Little)
binary.push_u16(out, 512, binary.Order.Big)
```
Bytes written as text, in hexadecimal or in base64, and read back:
```python
digest = binary.to_hex(data)
login = binary.to_base64("ann:secret".bytes())
part = binary.to_base64(data, alphabet=binary.Alphabet.Url)    # for addresses and JSON Web Tokens
back = binary.from_base64(part)
```

### `elf`
Read an ELF binary into sections, segments and symbols.
```python
import elf

file = elf.parse(data)
print(f"{file.header.entry}")
sym = elf.find_symbol(file, "main")
```

Find where a program keeps the address of a function it imports (its entry of the GOT):
```python
address = elf.got(file, "puts")      # None if it is not imported
for r in file.relocations:
    print(f"{r.at:x} {r.symbol}")
```

### `elf` editing
Patch an ELF in place and emit the result.
```python
ed = elf.edit(data)
ed.set_entry(0x401000)
ed.patch(offset, &bytes)
out = ed.build()
```

### `pe`
Read a Windows program: its sections, and the functions it takes from Windows.
```python
import pe

file = pe.parse(fs.read_bytes("sample.exe"))
for dll in file.imports:
    print(f"{dll.name}: {dll.functions}")       # KERNEL32.dll: ['VirtualAlloc', ...]
pe.find_import(file, "VirtualAlloc")            # 'KERNEL32.dll', or None
```

### `defsec`
See how a program, ELF or Windows, is protected, and whether it is packed.
```python
import defsec

print(f"{defsec.inspect("app.exe")}")      # all of it, from the path
```
See what changed in a folder since a snapshot:
```python
changes = defsec.watch("/etc", "etc.snap", key=key)     # create=True the first time
if not changes.clean():
    print(f"{changes}")
```
A change is told at each run, until `accept=True` takes the folder as it is.

One part at a time, from a program already read by `elf.parse` or `pe.parse`:
```python
print(f"{defsec.checksec(file)}")          # ASLR: yes | DEP: yes | CFG: no | canary: yes | ...
print(f"{defsec.packing(file, data)}")     # packed: yes | UPX: yes | ...
```

---

## 19. OffSec

### `offsec.cyclic`
De Bruijn pattern to find the overflow offset of a saved return address.
```python
from offsec.cyclic import pattern, padding

send = pattern(200)
off = padding(0x6161616c)     # Optional[size] from the crash value
```

### `offsec.payload`
Join raw bytes, text and addresses into one packed payload.
```python
from offsec.payload import flat, Part

p = flat([Part.Bytes(sled), Part.Address(0x401000), Part.Text("sh")])
```

### `offsec.shellcode`
Ready-made null-free `execve("/bin/sh")` machine code.
```python
from offsec.shellcode import sh
from binary import Width

code = sh()                   # x86-64
code32 = sh(Width.Bits32)
```

### `offsec.encode`
Reversible XOR encoding to dodge bad bytes.
```python
from offsec.encode import xor, has_byte

enc = xor(data, key)
bad = has_byte(enc, u8(0))
```

### `offsec.rop`
Find gadgets in an ELF and build a return-oriented chain.
```python
from offsec.rop import find, chain, Gadget

pop = find(data, file, Gadget.PopRdi)    # Optional[u64]
c = chain()                              # x86-64; chain(Width.Bits32)
if pop is not None:
    c.set_reg(pop, 0x404000)
words = c.bytes()
```

### `offsec.fmt`
Build a `printf` format-string write of a value to an address.
```python
from offsec.fmt import write

payload = write(0x404040, 0xdeadbeef, offset=6)    # x86-64; width=Width.Bits32
```

### `offsec.quine`
The program's own source, placed in it when compiling.
```python
import offsec.quine

print(quine.source(), end="")    # the main file, byte for byte
quine.write(to="clone")          # every file of the program; `hsy build` works there
quine.write(to="clone", overwrite=True)
quine.files()                    # dict[str, vector[u8]], embedded files included
child = quine.source().replace("COUNT: i64 = 5", "COUNT: i64 = 4")
```

### `offsec.tube`
Bridge your terminal to a target, once a shell has opened there.
```python
from offsec.tube import interactive

interactive(conn)     # until Ctrl-D
```
The same for a program of this machine:
```python
p = os.start(["./vuln"], merge_errors=True)
print("%7$p", to=p.input)
interactive(p)
```

---

## 20. AI

### `ai`
Ask a question. Name the model once, in the `.env` of your project: a file on your machine, or a server and the name of a model there.
```
AI_MODEL=models/qwen3-4b.gguf
```
```
AI_MODEL=https://api.openai.com/v1 gpt-4o-mini
AI_KEY=...
```
```python
import ai

print(f"{ai.ask("What is a linker?")}")
```
Have it answer from your documents: a file, a folder, or a pattern such as `"docs/**/*.md"`.
```python
answer = ai.ask("How do I deploy?", about="docs/")
print(f"{answer.text} {answer.sources}")
```
Turn a file into your struct, or a text with `text=`:
```python
managed struct Invoice:
    supplier: str
    total: f64
    # The day it is due, as 2026-12-31
    due: Optional[str]

invoice = ai.extract[Invoice]("invoice.txt")
```
The comment above a field tells the model what goes there. Make a field `Optional` when the text may not mention it.

When your documents hold more than the model reads at once, a second model finds the parts that matter: name it in `AI_SEARCH`, a model of embeddings (see `ai.embed`).

### `ai.llm`
Run a language model on this machine, from a GGUF file or a Hugging Face folder.
```python
import ai.llm

model = llm.load("models/mistral-7b-instruct.Q4_K_M.gguf")
text = llm.generate(model, "Il était une fois", max_tokens=200)
```
Make it choose, to sort texts: the answer is always one of the options.
```python
kinds = ["invoice", "letter", "other"]
messages = [llm.Message(role=llm.Role.System, text=rules), llm.Message(role=llm.Role.User, text=letter)]
kind = kinds[llm.chat_choose(model, messages, kinds, cache="read")]   # the rules are read once, then kept
```

### Streaming
Write the text as it comes.
```python
from io import stdout

text = llm.stream(model, "Il était une fois", to=stdout, temperature=0.7, seed=42)
```

### Conversations
Ask a chat model, in the format it was trained on.
```python
messages = [llm.Message(role=llm.Role.System, text="Réponds en une phrase."), llm.Message(role=llm.Role.User, text="Qu'est-ce qu'un compilateur ?")]
answer = llm.chat(model, messages)
messages.push(llm.Message(role=llm.Role.Assistant, text=answer))
```

### Structured output
Have the model fill a struct: it writes the JSON of the type, held to it token by token.
```python
managed enum Sentiment:
    Positive
    Negative

managed struct Review:
    sentiment: Sentiment
    score: i64
    summary: str

review = llm.generate[Review](model, "Avis : « Livré vite, mais l'écran est terne. » En JSON : ", temperature=0.0)
print(f"{review.sentiment} {review.score}")
```

### Stop texts and repetition
End the text at a marker, and make repeated tokens less likely.
```python
text = llm.generate(model, prompt, stop=["\n\n"], repeat_penalty=1.2)
```

### Devices
Run on the graphics card through Vulkan, or on the processor.
```python
model = llm.load(path, device=llm.Device.Gpu, context=8192)
print(f"{model.device()} {model.device_name()}")
```

### Token by token
Read a prompt, then pick each token yourself.
```python
manual fn main():
    const model: llm.Model = check llm.load("models/llama-3.2-1b")
    mut state: llm.State = llm.state(&model)
    mut next: u32 = check llm.step(&model, &mut state, &llm.encode(&model, "Bonjour"))
    mut tokens: vector[u32] = []
    while not llm.is_end(&model, next):
        tokens.push(next)
        next = check llm.step(&model, &mut state, &[next], temperature=0.0)
    print(llm.decode(&model, &tokens))
```

### Saved states
Read a long prompt once, and start from it again later.
```python
llm.save_state(model, state, "prompt.state")
state = llm.load_state(model, "prompt.state")
```

### Logits
The scores of every token after the last one read.
```python
scores = llm.logits(state)
```


### A distant model
The same functions on a model served elsewhere: OpenAI, Mistral, or Ollama on another machine.
```python
import os

model = llm.connect("https://api.openai.com/v1", "gpt-4o-mini", key=os.secret("OPENAI_API_KEY"))
answer = llm.chat(model, messages)
review = llm.chat[Review](model, messages)
```

### An answer as it comes
`chat_stream` writes the answer while the model produces it, then gives it whole, for a model on this machine or a distant one.
```python
from io import stdout

answer = llm.chat_stream(model, messages, to=stdout)
```

### Tools
Let the model call your functions: the cases of an enum are the tools, their fields the arguments, the comment above each case its description.
```python
manual enum Tool:
    # The weather now in a city.
    Weather(city: str)
    # The notes closest to `query`.
    Search(query: str, count: i64)

messages = [llm.Message(role=llm.Role.User, text="Il fait quel temps à Lyon ?")]
reply = llm.chat_tools[Tool](model, messages)
match reply:
    case llm.Reply.Text(t):
        print(t)
    case llm.Reply.Call(Tool.Weather(city)):
        messages.push(llm.called(reply))
        messages.push(llm.Message(role=llm.Role.Tool, text=weather(city)))
        print(llm.chat(model, messages))
    case llm.Reply.Call(Tool.Search(query, count)):
        messages.push(llm.called(reply))
        messages.push(llm.Message(role=llm.Role.Tool, text=search(query, count)))
        print(llm.chat(model, messages))
```

### `ai.embed`
Turn texts into vectors and find the ones closest to a question, with a model of embeddings (Qwen3-Embedding).
```python
import ai.embed

model = embed.load("models/qwen3-embedding-0.6b.Q8_0.gguf")
notes = ["Le chat dort au soleil", "Rust gère la mémoire", "Le félin se repose"]
index = embed.index(model, notes)
for hit in embed.search(model, index, "un animal qui dort", count=2):
    print(f"{hit.score:.3f}  {notes[hit.position]}")
embed.save(index, "notes.idx")
index = embed.load_index(model, "notes.idx")
```

### A distant model of embeddings
The same functions on a model served elsewhere: OpenAI, Mistral, or Ollama.
```python
model = embed.connect("https://api.openai.com/v1", "text-embedding-3-small", key=os.secret("OPENAI_API_KEY"))
index = embed.index(model, notes)
```
`chunks` and `count_tokens` need a model loaded on your machine.

### Long documents
Cut a document into parts that fit the model, overlapping a little, then index them.
```python
text = str.from_any_bytes(fs.read_bytes("notes.md"))
parts = embed.chunks(model, text, size=512, overlap=64)
index = embed.index(model, parts)
print(f"{len(parts)} parts, {embed.count_tokens(model, parts[0])} tokens in the first")
```

### Vectors
One text as a vector, and how close two of them are.
```python
a = embed.vector(model, "Le chat dort")
q = embed.vector(model, "un animal qui dort", kind=embed.Kind.Query)
print(f"{embed.similarity(a, q):.3f}")
```
