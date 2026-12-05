//! `sync` — commit + push the notes directory when it lives inside a git
//! repo. Uses the `git` CLI via `std::process` (no libgit2 dependency).

use std::path::Path;
use std::process::Command;

/// Run `git -C <dir> <args>`; returns `(ok, combined output)`.
fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    match Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
    {
        Ok(out) => {
            let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&out.stderr));
            (out.status.success(), s.trim().to_string())
        }
        Err(e) => (false, format!("git not found: {e}")),
    }
}

/// Sync `<notes_dir>`: `git add -A`, commit `"notes: sync"` when the index
/// changed, then `git push`. `auto` is accepted for forward compatibility
/// (sync never prompts). Returns a human-readable report.
pub fn run(notes_dir: &Path, _auto: bool) -> Result<String, String> {
    if !notes_dir.is_dir() {
        return Err(format!("notes dir not found: {}", notes_dir.display()));
    }
    let (inside, _) = git(notes_dir, &["rev-parse", "--is-inside-work-tree"]);
    if !inside {
        return Err(format!(
            "{} is not inside a git repository",
            notes_dir.display()
        ));
    }

    let mut report = String::new();
    let (ok, out) = git(notes_dir, &["add", "-A"]);
    if !ok {
        return Err(format!("git add failed: {out}"));
    }
    report.push_str("staged all changes\n");

    // `git diff --cached --quiet` exits 0 when there is nothing staged.
    let staged = Command::new("git")
        .arg("-C")
        .arg(notes_dir)
        .args(["diff", "--cached", "--quiet"])
        .status()
        .map(|s| !s.success())
        .unwrap_or(false);
    if staged {
        let (ok, out) = git(notes_dir, &["commit", "-m", "notes: sync"]);
        if !ok {
            return Err(format!("git commit failed: {out}"));
        }
        report.push_str("committed \"notes: sync\"\n");
    } else {
        report.push_str("nothing to commit\n");
    }

    let (ok, out) = git(notes_dir, &["push"]);
    if ok {
        report.push_str("pushed\n");
    } else {
        report.push_str(&format!("push failed: {out}\n"));
    }
    Ok(report.trim_end().to_string())
}
