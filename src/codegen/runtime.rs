//! The C runtime, emitted only where a program uses it. Its source lives in `runtime/` at the
//! root of the repository, in plain C, apart from the compiler that writes it out.

/// Allocation that stops the program when memory runs out.
pub const ALLOC: &str = include_str!("../../runtime/alloc.c");

/// `str`: UTF-8 bytes, always followed by a zero byte. `cap == 0` marks a literal,
/// which is never freed and is copied before being changed.
pub const STR: &str = include_str!("../../runtime/str.c");

/// Reference counting for `shared[T]`, with the synchronous cycle collector of Bacon and
/// Rajan: a count that drops without reaching zero marks a possible cycle root; roots are
/// scanned from time to time, and at exit.
pub const SHARED: &str = include_str!("../../runtime/shared.c");

/// The header of every `shared` block, declared with the other types.
pub const SHARED_HEADER: &str = include_str!("../../runtime/shared.h");

/// Channels: a queue of moved values behind a lock. The channel goes away with its last
/// sender and its receiver; a message sent once the receiver is gone is released at once.
pub const CHANNEL: &str = include_str!("../../runtime/channel.c");

/// The threads of a `with scope()` block, waited for at its end.
pub const SCOPE_HEADER: &str = include_str!("../../runtime/scope.h");

pub const SCOPE: &str = include_str!("../../runtime/scope.c");

/// `parallel for`: the items split into one slice per core, the first run by the calling thread.
pub const PARALLEL: &str = include_str!("../../runtime/parallel.c");

/// `select`: each channel tells the waiting thread when a message comes or its last sender
/// goes; the channels are tried from a random one, so that none is always served first.
pub const SELECT: &str = include_str!("../../runtime/select.c");

/// What `io` calls on a connection, in a program that makes none: never reached.
pub const CONN_STUB: &str = include_str!("../../runtime/conn_stub.c");

/// `net`: TCP connections, read through a buffer and written without one, and UDP sockets.
/// The last failure of the thread is kept as text, for `IoError`.
pub const NET: &str = include_str!("../../runtime/net.c");

/// TLS over a `net` connection, through OpenSSL: certificates checked against the system's
/// trusted ones and the host name, TLS 1.2 at least. Comes after `NET`, whose `hsy_conn` it
/// fills in.
pub const TLS: &str = include_str!("../../runtime/tls.c");

/// `mem.Arena`: memory taken from the system in pages (`mmap`, `VirtualAlloc`), handed out
/// by moving a cursor, and released all at once. The values put in it that own memory are
/// recorded, and released, newest first, before the pages go.
pub const ARENA: &str = include_str!("../../runtime/arena.c");

/// The Unicode case tables of `str.upper` and `str.lower`, written by `tools/unicode_case.py`.
pub const CASE: &str = include_str!("../../runtime/case.c");

/// The functions of one `vector[T]` type, given its C names: `runtime/vector.c`, its `@NAME@`
/// marks filled in.
pub fn vector(
    v: &str,
    item: &str,
    drop_item: Option<&str>,
    optional: &str,
    some: &str,
    none: &str,
) -> String {
    let drop_all =
        drop_item.map_or(String::new(), |d| format!("for (size_t i = 0; i < v->len; i++) {d}(&v->data[i]);"));
    include_str!("../../runtime/vector.c")
        .replace("@DROP_ALL@", &drop_all)
        .replace("@OPTIONAL@", optional)
        .replace("@SOME@", some)
        .replace("@NONE@", none)
        .replace("@ITEM@", item)
        .replace("@V@", v)
}
