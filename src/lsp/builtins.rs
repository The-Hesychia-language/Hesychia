//! What the editor says of the functions and methods the compiler provides itself: they have
//! no declaration in a `.hsy` file to show.

/// (name, signature, what it does).
const BUILTINS: &[(&str, &str, &str)] = &[
    (
        "print",
        "print(value, end=\"\\n\", to=io.stdout)",
        "Writes `value` as text, then `end`, to the terminal or to the file `to`.",
    ),
    (
        "len",
        "len(x) -> size",
        "The number of items of a vector, an array, a `dict` or a `set`, or of characters of a `str`.",
    ),
    ("byte_len", "byte_len(text: &str) -> size", "The number of bytes of the text in UTF-8."),
    (
        "range",
        "range(start, end, step=1)",
        "The integers from `start` up to `end`, left out, in a `for` loop. `range(n)` starts at 0.",
    ),
    ("panic", "panic(message: &str)", "Stops the program with `message`."),
    (
        "spawn",
        "spawn(f, args...) -> thread[R]",
        "Runs `f(args...)` in a new thread; the arguments are moved into it. `join()` gives its result.",
    ),
    (
        "channel",
        "channel[T]() -> (sender[T], receiver[T])",
        "A channel: what the sender sends, the receiver receives, in order.",
    ),
    (
        "atomic",
        "atomic(value) -> atomic[T]",
        "An integer or a `bool` that threads read and change without a lock.",
    ),
    ("mutex", "mutex(value) -> mutex[T]", "A value that one thread at a time reaches, with `with m as x:`."),
    (
        "scope",
        "scope() -> scope",
        "A block whose threads may borrow local values: `with scope() as s:`, then `s.spawn(...)`. They are joined at its end.",
    ),
    ("allocate", "allocate[T](value) -> heap[T]", "Puts `value` on the heap."),
    ("deallocate", "deallocate(owned value: heap[T]) -> T", "Takes the value back from the heap."),
    ("size_of", "size_of[T]() -> size", "The size of `T` in bytes."),
    ("align_of", "align_of[T]() -> size", "The alignment of `T` in bytes."),
    (
        "embed",
        "embed(path: str) -> str",
        "The text of a file, placed in the program when compiling. The path starts from this file's folder.",
    ),
    (
        "embed_bytes",
        "embed_bytes(path: str) -> vector[u8]",
        "The bytes of a file, placed in the program when compiling.",
    ),
    ("source", "source() -> str", "This file, as it was compiled."),
    ("file_name", "file_name() -> str", "The path of this file, as a panic shows it."),
    ("line", "line() -> size", "The line this call is on."),
    ("program_source", "program_source() -> str", "The main file of the program, as it was compiled."),
    (
        "program_files",
        "program_files() -> vector[(str, vector[u8])]",
        "Every file of the program, with its path.",
    ),
    ("doc", "doc(x) -> str", "The comment written above a struct, a field or an enum case."),
    ("empty", "empty[T](capacity=0) -> T", "An empty vector, `dict`, `set` or `str`."),
    ("fields", "fields(T)", "The fields of a struct, in a `comptime for`."),
    ("field", "field(x, f)", "The field `f` of `x`, in a `comptime for` over `fields(...)`."),
    ("vector.push", "push(item: T)", "Adds `item` at the end."),
    ("vector.pop", "pop() -> Optional[T]", "Takes the last item away; `None` when empty."),
    ("vector.insert", "insert(at: size, item: T)", "Puts `item` at `at`, moving the next ones by one."),
    (
        "vector.remove",
        "remove(at: size) -> T",
        "Takes the item at `at` away, moving the next ones back by one.",
    ),
    ("vector.clear", "clear()", "Removes every item."),
    ("vector.swap", "swap(a: size, b: size)", "Swaps two items."),
    ("str.byte", "byte(at: size) -> u8", "The byte at `at`, counted in bytes."),
    (
        "str.to_c",
        "to_c() -> ptr[u8]",
        "The text as a C string ending with a zero byte, for `extern` functions.",
    ),
    ("int.wrapping_add", "wrapping_add(other) -> T", "The sum, wrapped around on overflow."),
    ("int.wrapping_sub", "wrapping_sub(other) -> T", "The difference, wrapped around on overflow."),
    ("int.wrapping_mul", "wrapping_mul(other) -> T", "The product, wrapped around on overflow."),
    ("int.hash", "hash() -> u64", "A hash of the value, for `dict` and `set`."),
    ("sender.send", "send(owned value: T)", "Moves `value` into the channel."),
    (
        "receiver.receive",
        "receive() -> Optional[T]",
        "Waits for a message; `None` once every sender is gone and nothing is left.",
    ),
    ("thread.join", "join() -> R", "Waits for the thread to end and gives its function's result."),
    ("atomic.load", "load() -> T", "The value."),
    ("atomic.store", "store(value: T)", "Replaces the value."),
    ("atomic.add", "add(n: T) -> T", "Adds `n` and gives the value before."),
    ("atomic.sub", "sub(n: T) -> T", "Subtracts `n` and gives the value before."),
    ("atomic.exchange", "exchange(value: T) -> T", "Replaces the value and gives the one before."),
    (
        "atomic.compare_exchange",
        "compare_exchange(expected: T, value: T) -> bool",
        "Replaces the value with `value` if it is `expected`.",
    ),
    (
        "scope.spawn",
        "spawn(f, args...) -> thread[R]",
        "A thread that may borrow values of the enclosing block.",
    ),
    (
        "ptr.volatile_read",
        "volatile_read() -> T",
        "Reads through the pointer, always, as for memory-mapped hardware.",
    ),
    ("ptr.volatile_write", "volatile_write(value: T)", "Writes through the pointer, always."),
];

const INTEGERS: &[&str] =
    &["i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "size", "offset"];

/// The signature and description of a built-in, by `name` or `type.name`.
pub fn find(key: &str) -> Option<(&'static str, &'static str)> {
    let key = match key.split_once('.') {
        Some((ty, method)) if INTEGERS.contains(&ty) || ty == "bool" || ty == "char" => {
            format!("int.{method}")
        }
        _ => key.to_string(),
    };
    BUILTINS.iter().find(|(name, ..)| *name == key).map(|&(_, sig, doc)| (sig, doc))
}

/// The built-in methods of a type, such as `vector` or `str`: (name, signature, doc).
pub fn methods(ty: &str) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> + '_ {
    let ty = if INTEGERS.contains(&ty) { "int" } else { ty };
    BUILTINS.iter().filter_map(move |&(name, sig, doc)| {
        let method = name.strip_prefix(ty)?.strip_prefix('.')?;
        Some((method, sig, doc))
    })
}

/// The built-in functions, for completion.
pub fn functions() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    BUILTINS.iter().copied().filter(|(name, ..)| !name.contains('.'))
}
