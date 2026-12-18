//! Records the commit the `corten` command is built from (`CORTEN_CLI_REV`, empty when it is not
//! known), so it can tell an app that pins another corten, and lists the kit's earlier files
//! (`kit/was/`, `was.rs` in `OUT_DIR`). Standard library only, like the CLI: it reads `.git`
//! itself, or the `.cargo_vcs_info.json` a crates.io package carries.

#![forbid(unsafe_code)]

use std::{
    fs,
    path::{Path, PathBuf},
};

fn main() {
    let dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let rev = vcs_info(&dir).or_else(|| git_head(&dir)).unwrap_or_default();
    println!("cargo:rustc-env=CORTEN_CLI_REV={rev}");
    was(&dir);
}

/// `WAS`: each kit text a copy may have been made from, kept in `kit/was/` under the hash its copies
/// carry (`button.rs.71f206bc167066a1`), as its file's name, that hash and its text, in name order.
/// `kit/was/` keeps every text a kit file has had, its current one too, so a change to a kit file
/// adds a text there and removes none; the current one is `kit/<file>` itself, so its entry is
/// left out here rather than carried twice.
fn was(dir: &Path) {
    let was = dir.join("kit/was");
    println!("cargo:rerun-if-changed={}", was.display());
    let mut files: Vec<PathBuf> =
        fs::read_dir(&was).map(|d| d.filter_map(|e| Some(e.ok()?.path())).collect()).unwrap_or_default();
    files.sort();
    let mut out = String::from("const WAS: &[(&str, &str, &str)] = &[\n");
    for path in files {
        let file = path.file_name().and_then(|n| n.to_str()).expect("a kit file's name is UTF-8");
        let (name, hash) = file.rsplit_once('.').expect("kit/was/<file>.<hash>");
        let current = dir.join("kit").join(name);
        println!("cargo:rerun-if-changed={}", current.display());
        if fs::read(&current).ok() == fs::read(&path).ok() {
            continue;
        }
        out.push_str(&format!("    ({name:?}, {hash:?}, include_str!({:?})),\n", path.display().to_string()));
    }
    out.push_str("];\n");
    let to = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("was.rs");
    fs::write(to, out).expect("write was.rs");
}

/// The `git.sha1` of a published package's `.cargo_vcs_info.json`.
fn vcs_info(dir: &Path) -> Option<String> {
    // Only a file that exists is watched: cargo reruns a script whose watched file is missing.
    let path = dir.join(".cargo_vcs_info.json");
    let text = fs::read_to_string(&path).ok()?;
    println!("cargo:rerun-if-changed={}", path.display());
    let at = text.find("\"sha1\"")?;
    let rest = &text[at + 6..];
    let start = rest.find('"')? + 1;
    let sha = &rest[start..start + rest[start..].find('"')?];
    is_sha(sha).then(|| sha.to_string())
}

/// The commit `HEAD` names in the repository around `dir`: a cargo git checkout or a clone.
fn git_head(dir: &Path) -> Option<String> {
    let dot_git = dir.ancestors().map(|d| d.join(".git")).find(|p| p.exists())?;
    // A worktree's `.git` is a file naming its own directory, which names the shared one.
    let git = if dot_git.is_file() {
        let text = fs::read_to_string(&dot_git).ok()?;
        // A relative one (a submodule, `git worktree add --relative-paths`) is from the file's directory.
        dot_git.parent()?.join(text.strip_prefix("gitdir:")?.trim())
    } else {
        dot_git
    };
    let common = match fs::read_to_string(git.join("commondir")) {
        Ok(rel) => git.join(rel.trim()),
        Err(_) => git.clone(),
    };
    let head = git.join("HEAD");
    println!("cargo:rerun-if-changed={}", head.display());
    let head = fs::read_to_string(head).ok()?;
    let head = head.trim();
    let Some(name) = head.strip_prefix("ref:").map(str::trim) else {
        return is_sha(head).then(|| head.to_string());
    };
    // The directory the branch's loose ref is in, which is watched whether the ref is loose or
    // packed: a commit on a packed branch writes a new loose ref there, and a `git pack-refs`
    // removes one, and neither changes `HEAD` or `packed-refs`.
    for base in [&git, &common] {
        // Its nearest directory that exists: `pack-refs` removes one left empty.
        if let Some(dir) = base.join(name).ancestors().skip(1).find(|dir| dir.is_dir()) {
            println!("cargo:rerun-if-changed={}", dir.display());
        }
    }
    for base in [&git, &common] {
        if let Ok(sha) = fs::read_to_string(base.join(name)) {
            let sha = sha.trim();
            return is_sha(sha).then(|| sha.to_string());
        }
    }
    let packed = common.join("packed-refs");
    let text = fs::read_to_string(&packed).ok()?;
    println!("cargo:rerun-if-changed={}", packed.display());
    text.lines().find_map(|line| {
        let (sha, at) = line.split_once(' ')?;
        (at == name && is_sha(sha)).then(|| sha.to_string())
    })
}

fn is_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}
