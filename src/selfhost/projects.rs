//! The self-hosted loader on projects: `load <folder>` against `project_dump`, on projects
//! written for the test, damaged copies of their manifests, and a Git dependency.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Rng, build_selfhost, first_difference, mutate, project_dump};

/// The files of the projects, each at its path.
const FILES: &[(&str, &str)] = &[
    // A project with local modules and the standard library.
    ("basic/hesychia.toml", "[project]\nname = \"basic\"\nversion = \"1.2.3\"\n"),
    ("basic/src/main.hsy", "import tools.text\nimport io\n\nmanaged fn main():\n    pass\n"),
    ("basic/src/tools/text.hsy", "import helper\n\nmanual fn shout() -> i32:\n    return 1\n"),
    ("basic/src/helper.hsy", "manual fn help() -> i32:\n    return 2\n"),
    // Path dependencies, one reached from two places, and C libraries named twice.
    (
        "deps/app/hesychia.toml",
        "[project]\nname = \"app\"\n\n[dependencies]\nutil = { path = \"../util\" }  # shared\nlib = { path = '../lib' }\n\n[settings]\nlinks = [\"m\", \"z\"]\n",
    ),
    (
        "deps/app/src/main.hsy",
        "import lib\nimport lib.extra\nfrom util.thing import one\n\nmanaged fn main():\n    pass\n",
    ),
    (
        "deps/lib/hesychia.toml",
        "[project]\nname = \"lib\"\n\n[dependencies]\nutil = { path = \"../util\" }\n\n[settings]\nlinks = [\"z\", \"curl\"]\n",
    ),
    ("deps/lib/src/lib.hsy", "import extra\nimport util.thing\n\nmanual fn top() -> i32:\n    return 1\n"),
    (
        "deps/lib/src/extra.hsy",
        "import json\n\n@derive(Equal, Show)\nmanual struct Extra:\n    x: i32\n\nmanual fn text() -> str:\n    return embed(\"../notes.txt\")\n",
    ),
    ("deps/lib/notes.txt", "notes of lib\n"),
    ("deps/util/hesychia.toml", "[project]\nname = \"util\"\n"),
    ("deps/util/src/thing.hsy", "manual fn one() -> i32:\n    return 1\n"),
    // A dependency named like a local module, one with no `lib.hsy`, one with no manifest.
    (
        "deps/clash/hesychia.toml",
        "[project]\nname = \"clash\"\n\n[dependencies]\nlib = { path = \"../lib\" }\n",
    ),
    ("deps/clash/src/main.hsy", "import lib\n"),
    ("deps/clash/src/lib.hsy", "manual fn mine() -> i32:\n    return 1\n"),
    (
        "deps/nolib/hesychia.toml",
        "[project]\nname = \"nolib\"\n\n[dependencies]\nutil = { path = \"../util\" }\n",
    ),
    ("deps/nolib/src/main.hsy", "import util\n"),
    (
        "deps/orphan/hesychia.toml",
        "[project]\nname = \"orphan\"\n\n[dependencies]\ngone = { path = \"../nowhere\" }\n",
    ),
    ("deps/orphan/src/main.hsy", "managed fn main():\n    pass\n"),
    // One name from two places.
    (
        "deps/twice/hesychia.toml",
        "[project]\nname = \"twice\"\n\n[dependencies]\nlib = { path = \"../lib\" }\nutil = { path = \"../basic_util\" }\n",
    ),
    ("deps/twice/src/main.hsy", "managed fn main():\n    pass\n"),
    ("deps/basic_util/hesychia.toml", "[project]\nname = \"util\"\n"),
    // Dependencies written as tables of their own, and a lock beside the manifest.
    (
        "deps/tables/hesychia.toml",
        "[project]\nname = \"tables\"\n\n[dependencies.util]\npath = \"../util\"\n\n[[bin]]\nname = \"one\"\npath = \"src/main.hsy\"\n\n[[bin]]\nname = \"two\"\npath = \"src/two.hsy\"\n",
    ),
    ("deps/tables/hesychia.lock", "# a lock\n"),
    ("deps/tables/src/main.hsy", "import util.thing\n"),
    ("deps/tables/src/two.hsy", "import util.thing\n"),
    // Settings, and binaries of their own.
    (
        "settings/hesychia.toml",
        "[project]\nname = \"settings\"\nversion = 2\n\n[settings]\nheap_threshold = 4096\ntargets = [\"x86_64-linux\", \"aarch64-macos\", \"x86_64-windows\", \"riscv64-linux-musl\", \"aarch64-linux-gnu\"]\nlinks = [\":libcurl.so.4\", \"stdc++\", \"gtk-3\"]\n\n[[bin]]\nname = \"first\"\npath = \"src/first.hsy\"\n\n[[bin]]\nname = \"second.app\"\npath = \"tools/./second.hsy\"\n",
    ),
    ("settings/src/first.hsy", "import second_helper\n\nmanaged fn main():\n    pass\n"),
    ("settings/src/second_helper.hsy", "manual fn h() -> i32:\n    return 1\n"),
    ("settings/tools/second.hsy", "import missing_here\n"),
    // A project whose `src/main.hsy` is missing.
    ("empty/hesychia.toml", "[project]\nname = \"empty\"\n"),
    // Manifests that are refused.
    ("bad/no_project/hesychia.toml", "[package]\nname = \"x\"\n"),
    ("bad/project_text/hesychia.toml", "project = \"x\"\n"),
    ("bad/no_name/hesychia.toml", "[project]\nversion = \"1\"\n"),
    ("bad/syntax/hesychia.toml", "[project\nname = \"x\"\n"),
    ("bad/dep_text/hesychia.toml", "[project]\nname = \"x\"\n[dependencies]\nlib = \"1.0\"\n"),
    ("bad/dep_empty/hesychia.toml", "[project]\nname = \"x\"\n[dependencies]\nlib = { version = \"1\" }\n"),
    (
        "bad/dep_refs/hesychia.toml",
        "[project]\nname = \"x\"\n[dependencies]\nlib = { git = \"u\", tag = \"a\", rev = \"b\" }\n",
    ),
    ("bad/heap_negative/hesychia.toml", "[project]\nname = \"x\"\n[settings]\nheap_threshold = -1\n"),
    ("bad/heap_text/hesychia.toml", "[project]\nname = \"x\"\n[settings]\nheap_threshold = \"4k\"\n"),
    ("bad/targets_text/hesychia.toml", "[project]\nname = \"x\"\n[settings]\ntargets = \"x86_64-linux\"\n"),
    ("bad/target_unknown/hesychia.toml", "[project]\nname = \"x\"\n[settings]\ntargets = [\"mips-linux\"]\n"),
    (
        "bad/target_msvc/hesychia.toml",
        "[project]\nname = \"x\"\n[settings]\ntargets = [\"x86_64-windows-msvc\"]\n",
    ),
    (
        "bad/target_macos_env/hesychia.toml",
        "[project]\nname = \"x\"\n[settings]\ntargets = [\"aarch64-macos-gnu\"]\n",
    ),
    ("bad/link_flag/hesychia.toml", "[project]\nname = \"x\"\n[settings]\nlinks = [\"-lfoo\"]\n"),
    ("bad/link_path/hesychia.toml", "[project]\nname = \"x\"\n[settings]\nlinks = [\"lib/foo\"]\n"),
    ("bad/bin_hidden/hesychia.toml", "[project]\nname = \"x\"\n[[bin]]\nname = \".x\"\npath = \"a.hsy\"\n"),
    (
        "bad/bin_twice/hesychia.toml",
        "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\npath = \"a.hsy\"\n[[bin]]\nname = \"a\"\npath = \"a.hsy\"\n",
    ),
    ("bad/bin_twice/a.hsy", "managed fn main():\n    pass\n"),
    (
        "bad/bin_outside/hesychia.toml",
        "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\npath = \"../a.hsy\"\n",
    ),
    ("bad/bin_dot/hesychia.toml", "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\npath = \"./a.hsy\"\n"),
    ("bad/bin_text_file/hesychia.toml", "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\npath = \"a.txt\"\n"),
    (
        "bad/bin_missing/hesychia.toml",
        "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\npath = \"gone.hsy\"\n",
    ),
    ("bad/bin_no_path/hesychia.toml", "[project]\nname = \"x\"\n[[bin]]\nname = \"a\"\n"),
    ("bad/bin_table/hesychia.toml", "[project]\nname = \"x\"\n[bin]\nname = \"a\"\n"),
    ("bad/bin_space/hesychia.toml", "[project]\nname = \"x\"\n[[bin]]\nname = \"a b\"\npath = \"a.hsy\"\n"),
    (
        "unicode/hesychia.toml",
        "[project]\nname = \"été\"\n[[bin]]\nname = \"été-1\"\npath = \"src/main.hsy\"\n",
    ),
    ("unicode/src/main.hsy", "managed fn main():\n    pass\n"),
    // No manifest anywhere up: a folder of its own.
    ("loose/main.hsy", "managed fn main():\n    pass\n"),
];

/// The folders `load` runs on: each is a project, a folder inside one, or neither.
const PROJECTS: &[&str] = &[
    "basic",
    "basic/src/tools",
    "deps/app",
    "deps/lib",
    "deps/clash",
    "deps/nolib",
    "deps/orphan",
    "deps/twice",
    "deps/tables",
    "settings",
    "empty",
    "bad/no_project",
    "bad/project_text",
    "bad/no_name",
    "bad/syntax",
    "bad/dep_text",
    "bad/dep_empty",
    "bad/dep_refs",
    "bad/heap_negative",
    "bad/heap_text",
    "bad/targets_text",
    "bad/target_unknown",
    "bad/target_msvc",
    "bad/target_macos_env",
    "bad/link_flag",
    "bad/link_path",
    "bad/bin_hidden",
    "bad/bin_twice",
    "bad/bin_outside",
    "bad/bin_dot",
    "bad/bin_text_file",
    "bad/bin_missing",
    "bad/bin_no_path",
    "bad/bin_table",
    "bad/bin_space",
    "unicode",
];

/// Damaged copies of each project's manifest.
const MANIFEST_MUTANTS: usize = 12;

/// Pieces that matter to a manifest.
const MANIFEST_PIECES: &[&str] = &[
    "=", "\"", "'", "[", "]", "[[", "{", "}", ",", ".", "\n", "#", "-", "0", "1", "path", "name", "bin",
    "git", "tag", "../", "settings", "links", "targets", "é", " ",
];

#[test]
fn project_loader_matches_rust() {
    let binary = build_selfhost("load");
    let scratch = std::env::temp_dir().join(format!("hsy-selfhost-projects-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    for (path, text) in FILES {
        write(&scratch.join(path), text);
    }
    let mut cases: Vec<PathBuf> = PROJECTS.iter().map(|p| scratch.join(p)).collect();
    cases.push(scratch.join("loose"));
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for project in PROJECTS {
        let Ok(manifest) = fs::read_to_string(scratch.join(project).join("hesychia.toml")) else { continue };
        for m in 0..MANIFEST_MUTANTS {
            let copy = scratch.join(format!("{project}-mutant{m}"));
            copy_dir(&scratch.join(project), &copy);
            write(&copy.join("hesychia.toml"), &mutate(&manifest, MANIFEST_PIECES, &mut rng));
            cases.push(copy);
        }
    }
    let failures: Vec<String> = cases.iter().filter_map(|dir| compare(&binary, dir)).collect();
    let _ = fs::remove_dir_all(&scratch);
    assert!(
        failures.is_empty(),
        "{} of {} projects differ:\n\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n\n")
    );
}

/// A project with a Git dependency, from a repository on disk: fetched with no lock, which both
/// loaders then write the same, and again with the lock.
#[test]
fn git_dependency_matches_rust() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let binary = build_selfhost("load");
    let scratch = std::env::temp_dir().join(format!("hsy-selfhost-git-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    let repo = scratch.join("repo");
    write(&repo.join("hesychia.toml"), "[project]\nname = \"remote\"\n");
    write(&repo.join("src/lib.hsy"), "manual fn far() -> i32:\n    return 1\n");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.name=hsy", "-c", "user.email=hsy@example.com"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(status.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&status.stderr));
    };
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "first"]);
    git(&["tag", "v1"]);
    write(
        &repo.join("src/lib.hsy"),
        "manual fn far() -> i32:\n    return 2\nmanual fn near() -> i32:\n    return 3\n",
    );
    git(&["commit", "--quiet", "-am", "second"]);
    let url = repo.display().to_string();
    let mut failures = Vec::new();
    for (name, reference) in [("tagged", "tag = \"v1\""), ("default", ""), ("missing", "tag = \"v9\"")] {
        let project = scratch.join(name);
        let separator = if reference.is_empty() { "" } else { ", " };
        write(
            &project.join("hesychia.toml"),
            &format!(
                "[project]\nname = \"{name}\"\n\n[dependencies]\nremote = {{ git = '{url}'{separator}{reference} }}\n"
            ),
        );
        write(&project.join("src/main.hsy"), "import remote\n");
        let state = |project: &Path| {
            let _ = fs::remove_dir_all(project.join(".hesychia"));
            let _ = fs::remove_file(project.join("hesychia.lock"));
        };
        // Without a lock, then with the one each wrote.
        state(&project);
        let expected = project_dump::dump(&project);
        let expected_lock = fs::read_to_string(project.join("hesychia.lock")).ok();
        state(&project);
        let output = Command::new(&binary).arg(&project).output().expect("selfhost binary runs");
        let actual = String::from_utf8_lossy(&output.stdout).to_string();
        let actual_lock = fs::read_to_string(project.join("hesychia.lock")).ok();
        if let Some(diff) = first_difference(&expected, &actual) {
            failures.push(format!("{name}: {diff}"));
        }
        if expected_lock != actual_lock {
            failures.push(format!(
                "{name}: the locks differ\n  rust:     {expected_lock:?}\n  selfhost: {actual_lock:?}"
            ));
        }
        if let Some(failure) = compare(&binary, &project) {
            failures.push(format!("{name}, locked: {failure}"));
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// What differs between the two loaders on `dir`, if anything.
fn compare(binary: &Path, dir: &Path) -> Option<String> {
    let expected = project_dump::dump(dir);
    let output = Command::new(binary).arg(dir).output().expect("selfhost binary runs");
    if !output.status.success() {
        return Some(format!(
            "{}: selfhost load stopped\n{}",
            dir.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let actual = String::from_utf8_lossy(&output.stdout);
    first_difference(&expected, &actual).map(|diff| format!("{}: {diff}", dir.display()))
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("folder made");
    fs::write(path, text).expect("file written");
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("folder made");
    for entry in fs::read_dir(from).expect("folder read").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("file copied");
        }
    }
}
