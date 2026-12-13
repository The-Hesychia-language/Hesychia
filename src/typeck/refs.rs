//! What each name of the program leads to, for the editor: recorded while checking, only
//! when `hsy lsp` asks for it.

use std::cell::RefCell;

use crate::diag::Span;

/// A name where it is used or declared, and what it is.
#[derive(Clone)]
pub struct Ref {
    /// Where the name is, or the `.` before it.
    pub at: Span,
    pub name: String,
    pub target: Target,
}

#[derive(Clone)]
pub enum Target {
    /// A variable or parameter: where it is declared, and its type.
    Local {
        decl: Span,
        ty: String,
    },
    /// A function or method declared at this place.
    Decl(Span),
    /// A type, field, enum case or constant of a module, found by name in its declarations:
    /// `owner` is the struct or enum of a field or a case.
    Item {
        module: usize,
        owner: Option<String>,
        name: String,
    },
    Module(usize),
    /// A function or method the compiler provides, such as `print` or `vector.push`.
    Builtin(String),
}

thread_local! {
    static SINK: RefCell<Option<Vec<Ref>>> = const { RefCell::new(None) };
}

/// Runs `f` with recording on, and gives what it recorded, even when it failed.
pub fn collect<T>(f: impl FnOnce() -> T) -> (T, Vec<Ref>) {
    SINK.with(|sink| *sink.borrow_mut() = Some(Vec::new()));
    let result = f();
    let refs = SINK.with(|sink| sink.borrow_mut().take()).unwrap_or_default();
    (result, refs)
}

/// Whether the editor is checking: `main` may be missing then, as in a module open alone.
pub fn active() -> bool {
    SINK.with(|sink| sink.borrow().is_some())
}

/// Records a name; `target` is only built when recording.
pub fn note(at: Span, name: &str, target: impl FnOnce() -> Target) {
    // `dict[str, i64]`, a struct made from a template, is found by its template's name; the
    // variables the compiler makes, `hsy_...`, are nowhere in the source.
    if name.contains('[') || name.starts_with("hsy_") {
        return;
    }
    SINK.with(|sink| {
        if let Some(refs) = sink.borrow_mut().as_mut() {
            refs.push(Ref { at, name: name.to_string(), target: target() });
        }
    });
}
