//! The files a program is built from, as `source()` and `offsec.quine` give them back: each
//! module of the project and of its `path` dependencies, the files they read with `embed` and
//! `embed_bytes`, their manifests and the lock, under the paths they take in a copy of the
//! project. A Git dependency is pinned by the lock and the standard library comes with the
//! compiler: neither is copied.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::project::{LOCKFILE, MANIFEST, Project};

/// The files of a program, by their path in a copy, and the path of each module given.
pub struct Files {
    pub list: Vec<(String, Vec<u8>)>,
    pub keys: Vec<Option<String>>,
}

/// One of the program's own modules: its package, file and text, and the paths its
/// `embed("...")` and `embed_bytes("...")` calls name.
pub struct Own<'a> {
    pub package: usize,
    pub path: &'a str,
    pub text: &'a str,
    pub embeds: Vec<String>,
}

/// `bin` is the binary being built: a copy keeps only its `[[bin]]`.
pub fn collect(project: &Project, modules: &[Own], bin: &str) -> Result<Files, String> {
    let mut list: Vec<(String, Vec<u8>)> = Vec::new();
    let mut keys = Vec::new();
    for module in modules {
        let Some(place) = place(project, module.package) else {
            keys.push(None);
            continue;
        };
        let base = base(project, module.package);
        let key = format!(
            "{place}{}",
            inside(&base, Path::new(module.path)).ok_or_else(|| {
                format!("cannot place `{}` in a copy of the program: it is outside its package", module.path)
            })?
        );
        list.push((key.clone(), module.text.as_bytes().to_vec()));
        keys.push(Some(key));
        // A file outside the package, or that cannot be read, is left out: the type checker
        // reports a file it cannot read.
        let folder = Path::new(module.path).parent().unwrap_or(Path::new(""));
        for name in &module.embeds {
            let file = folder.join(name);
            let (Some(relative), Ok(bytes)) = (inside(&base, &file), fs::read(&file)) else { continue };
            let key = format!("{place}{relative}");
            if !list.iter().any(|(k, _)| *k == key) {
                list.push((key, bytes));
            }
        }
    }
    for package in 0..project.packages.len() {
        let (Some(place), Some(folder)) = (place(project, package), &project.packages[package].folder) else {
            continue;
        };
        let mut manifest = repoint_all(project, package, &read(&folder.join(MANIFEST))?)?;
        if package == 0 {
            manifest = keep_bin(&manifest, bin);
        }
        list.push((format!("{place}{MANIFEST}"), manifest.into_bytes()));
        if package == 0 && folder.join(LOCKFILE).is_file() {
            list.push((LOCKFILE.to_string(), read(&folder.join(LOCKFILE))?.into_bytes()));
        }
    }
    Ok(Files { list, keys })
}

/// The folder a package's paths in the copy start from: its manifest's, or a lone file's.
fn base(project: &Project, package: usize) -> PathBuf {
    let package = &project.packages[package];
    package.folder.clone().unwrap_or_else(|| package.root.clone())
}

/// `path` relative to `base`, with `/` between folders, once `.` and `..` are resolved;
/// `None` when it is not inside `base`.
fn inside(base: &Path, path: &Path) -> Option<String> {
    let relative = plain(path).strip_prefix(plain(base)).ok()?.to_path_buf();
    let within = relative.components().all(|c| matches!(c, Component::Normal(_)));
    (within && !relative.as_os_str().is_empty()).then(|| slashed(&relative))
}

/// `path` with `.` dropped and `..` taken back, without asking the file system.
pub fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Where a package's files go in the copy: at its root for the project, in `deps/<name>/`
/// for a `path` dependency; `None` for a Git one.
fn place(project: &Project, package: usize) -> Option<String> {
    if package == 0 {
        return Some(String::new());
    }
    let package = &project.packages[package];
    package.folder.as_ref().map(|_| format!("deps/{}/", package.prefix))
}

/// The manifest with each `path` dependency pointing where the copy puts it.
fn repoint_all(project: &Project, package: usize, manifest: &str) -> Result<String, String> {
    let table: toml::Table = manifest.parse().map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut text = manifest.to_string();
    let Some(deps) = table.get("dependencies").and_then(toml::Value::as_table) else { return Ok(text) };
    for (name, value) in deps {
        let Some(old) = value.get("path").and_then(toml::Value::as_str) else { continue };
        let index = project.packages[package].dependencies[name];
        let new = if package == 0 {
            format!("deps/{}", project.packages[index].prefix)
        } else {
            format!("../{}", project.packages[index].prefix)
        };
        text = repoint(&text, name, old, &new);
    }
    Ok(text)
}

/// The manifest without the `[[bin]]` tables of other binaries than `bin`, whose files the
/// copy does not hold; the rest is kept as written.
fn keep_bin(text: &str, bin: &str) -> String {
    let mut out = String::new();
    let mut section = String::new();
    let mut flush = |section: &mut String| {
        let header = section.lines().next().unwrap_or("").trim();
        let body: String = section.lines().skip(1).map(|l| format!("{l}\n")).collect();
        let named =
            body.parse::<toml::Table>().ok().and_then(|t| t.get("name")?.as_str().map(str::to_string));
        if header != "[[bin]]" || named.as_deref() == Some(bin) {
            out.push_str(section);
        }
        section.clear();
    };
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with('[') {
            flush(&mut section);
        }
        section.push_str(line);
    }
    flush(&mut section);
    out
}

/// Replaces the `path` of dependency `name`, written `name = { path = "old" }` under
/// `[dependencies]` or `path = "old"` under `[dependencies.name]`; the rest is kept as written.
fn repoint(text: &str, name: &str, old: &str, new: &str) -> String {
    let mut section = String::new();
    let mut out = String::new();
    let mut done = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            section = trimmed.trim_matches(|c| c == '[' || c == ']').trim().to_string();
        }
        let names_it = (section == "dependencies"
            && trimmed.strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with('=')))
            || (section == format!("dependencies.{name}") && trimmed.starts_with("path"));
        if names_it && !done {
            for quote in ['"', '\''] {
                let quoted = format!("{quote}{old}{quote}");
                if line.contains(&quoted) {
                    out += &line.replacen(&quoted, &format!("{quote}{new}{quote}"), 1);
                    done = true;
                    break;
                }
            }
            if done {
                continue;
            }
        }
        out += line;
    }
    out
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// A relative path with `/` between its parts, on every system.
fn slashed(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::{inside, repoint};
    use std::path::Path;

    #[test]
    fn keeps_only_the_binary_built() {
        let text = "[project]\nname = \"q\"\n\n[[bin]]\nname = \"Colleen\"\npath = \"Colleen.hsy\"\n\n[[bin]]\nname = \"Grace\"  # kept\npath = \"Grace.hsy\"\n";
        assert_eq!(
            super::keep_bin(text, "Grace"),
            "[project]\nname = \"q\"\n\n[[bin]]\nname = \"Grace\"  # kept\npath = \"Grace.hsy\"\n"
        );
        assert_eq!(super::keep_bin("[project]\nname = \"q\"\n", "q"), "[project]\nname = \"q\"\n");
    }

    #[test]
    fn places_only_what_is_inside_the_package() {
        let at = |base: &str, path: &str| inside(Path::new(base), Path::new(path));
        assert_eq!(at("app", "app/src/main.hsy").as_deref(), Some("src/main.hsy"));
        assert_eq!(at("app", "app/src/../data/./x.bin").as_deref(), Some("data/x.bin"));
        assert_eq!(at("", "tool.hsy").as_deref(), Some("tool.hsy"));
        assert_eq!(at("app", "app/../secret.txt"), None);
        assert_eq!(at("", "../secret.txt"), None);
        assert_eq!(at("app", "/etc/passwd"), None);
        assert_eq!(at("app", "app"), None);
    }

    #[test]
    fn repoints_inline_and_table_forms() {
        let text = "[project]\nname = \"app\"\n\n[dependencies]\nmath = { path = \"../math\" }  # local\ntext = { git = \"x\" }\n\n[dependencies.util]\npath = '../../util'\n";
        let once = repoint(text, "math", "../math", "deps/math");
        let both = repoint(&once, "util", "../../util", "deps/util");
        assert_eq!(
            both,
            "[project]\nname = \"app\"\n\n[dependencies]\nmath = { path = \"deps/math\" }  # local\ntext = { git = \"x\" }\n\n[dependencies.util]\npath = 'deps/util'\n"
        );
    }
}
