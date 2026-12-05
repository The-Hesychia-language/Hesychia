//! A project as text, in the format `selfhost/src/load.hsy` writes for a folder: what its
//! manifest says, its packages, then the module graph of each binary, or the error that stops it.

use std::path::Path;

use crate::project::{self, Project};

use super::load_dump;

pub fn dump(dir: &Path) -> String {
    let Some(root) = project::find_root(dir) else {
        return "error no `hesychia.toml` in this folder or above\n".into();
    };
    let project = match Project::open(&root) {
        Ok(project) => project,
        Err(message) => return format!("error {}\n", shown_message(&message)),
    };
    let manifest = project.manifest.as_ref().expect("a project has its manifest");
    let mut out = format!("project {} {}\n", manifest.name, manifest.version);
    if let Some(threshold) = manifest.heap_threshold {
        out += &format!("heap_threshold {threshold}\n");
    }
    for t in &manifest.targets {
        out += &format!("target {} {} {}\n", t.arch, t.os, t.env);
    }
    for link in &project.links {
        out += &format!("link {link}\n");
    }
    for (i, p) in project.packages.iter().enumerate() {
        let folder = p.folder.as_ref().map_or_else(|| "-".to_string(), |f| f.display().to_string());
        out += &format!("package {i} prefix={} root={} folder={folder}\n", p.prefix, p.root.display());
        let mut names: Vec<_> = p.dependencies.iter().collect();
        names.sort();
        for (name, index) in names {
            out += &format!("  dep {name} {index}\n");
        }
    }
    let mut bins: Vec<(String, std::path::PathBuf)> =
        manifest.bins.iter().map(|b| (b.name.clone(), b.path.clone())).collect();
    if bins.is_empty() {
        bins.push((manifest.name.clone(), root.join("src/main.hsy")));
    }
    for (name, path) in &bins {
        out += &format!("binary {name} {}\n", path.display());
        let Ok(text) = std::fs::read_to_string(path) else {
            out += "error the file cannot be read\n";
            continue;
        };
        out += &load_dump::program(&project, path, text, name);
    }
    out
}

/// A project's error as the test compares it: what comes from the system, git or the TOML reader is
/// left out, as each compiler words it its own way.
fn shown_message(message: &str) -> String {
    const TOML_ERROR: &str = "TOML parse error";
    if let Some(at) = message.find(TOML_ERROR) {
        return message[..at + TOML_ERROR.len()].to_string();
    }
    for failure in ["cannot read ", "cannot create ", "cannot fetch dependency "] {
        if let Some(at) = message.find(failure)
            && let Some(end) = message[at..].find(": ")
        {
            return message[..at + end].to_string();
        }
    }
    message.to_string()
}
