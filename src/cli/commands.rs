//! Subcommand handlers — thin wrappers over `NotesUseCase` + helpers.

use std::path::{Path, PathBuf};

use cli_notes::adapters::notes::NoteStore;
use cli_notes::application::notes::NotesUseCase;
use cli_notes::application::{crypto, paths, sync, templates};
use cli_notes::presentation::serve;
use serde_json::{json, Value};

/// Resolve `<name>` to a note row or return a usage-style error.
pub fn find_note(
    uc: &NotesUseCase<NoteStore>,
    name: &str,
) -> Result<(String, PathBuf), String> {
    uc.find(name)
        .map(|(n, p, _)| (n, p))
        .ok_or_else(|| format!("note not found: {name}"))
}

/// `true`-error when the note is locked (encrypted).
fn ensure_unlocked(uc: &NotesUseCase<NoteStore>, path: &Path) -> Result<(), String> {
    if uc.is_locked(path) {
        Err("note is locked — run `cli-notes unlock <name>` first".into())
    } else {
        Ok(())
    }
}

/// Exactly one positional arg.
pub fn one_arg<'a>(args: &'a [String], usage: &str) -> Result<&'a str, String> {
    match args {
        [name] => Ok(name.as_str()),
        [] => Err(format!("missing argument — usage: cli-notes {usage}")),
        _ => Err(format!("too many arguments — usage: cli-notes {usage}")),
    }
}

fn no_args(args: &[String], usage: &str) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("unexpected argument '{}' — usage: cli-notes {usage}", args[0]))
    }
}

/// `list [--tag t]`.
pub fn cmd_list(
    uc: &NotesUseCase<NoteStore>,
    args: &[String],
    tags: &[String],
    json: bool,
) -> Result<(), String> {
    no_args(args, "list [--tag t]")?;
    let want: Vec<String> = tags.iter().map(|t| t.to_lowercase()).collect();
    let mut rows = uc.list();
    if !want.is_empty() {
        rows.retain(|(_, p, _)| {
            let have: Vec<String> = uc
                .tags_of(p)
                .iter()
                .map(|t| t.to_lowercase())
                .collect();
            want.iter().all(|w| have.contains(w))
        });
    }
    if json {
        let v: Vec<Value> = rows
            .iter()
            .map(|(n, p, s)| {
                json!({"name": n, "path": p, "size": s, "tags": uc.tags_of(p)})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return Ok(());
    }
    if rows.is_empty() {
        println!("(no notes)");
        return Ok(());
    }
    for (name, path, size) in &rows {
        let tag = uc.tags_of(path);
        let suffix = if tag.is_empty() {
            String::new()
        } else {
            format!("\t[{}]", tag.join(", "))
        };
        println!("{name}\t{}{}", cli_notes::domain::format_size(*size), suffix);
    }
    Ok(())
}

/// `new <name> [--tag t]… [--tpl t]`.
pub fn cmd_new(
    uc: &NotesUseCase<NoteStore>,
    data_dir: &Path,
    name: &str,
    tags: &[String],
    tpl: Option<&str>,
    json: bool,
) -> Result<(), String> {
    let valid =
        cli_notes::application::validate::name(name).map_err(|e| format!("{e}: {name}"))?;
    if uc.exists(&valid) {
        return Err(format!("note already exists: {valid}"));
    }
    let path = uc.create(&valid);

    // Template body replaces the `# <name>` seed when present.
    let mut used_tpl = None;
    if let Some(t) = tpl {
        match templates::content_for(data_dir, t) {
            Some(content) => {
                uc.write(&path, &content)
                    .map_err(|e| format!("template write failed: {e}"))?;
                used_tpl = Some(t.to_string());
            }
            None => return Err(format!("template not found: {t}")),
        }
    }
    if !tags.is_empty() {
        uc.set_tags(&path, tags)
            .map_err(|e| format!("tag write failed: {e}"))?;
    }

    if json {
        println!(
            "{}",
            json!({"name": valid, "path": path, "tags": tags, "template": used_tpl})
                .to_string()
        );
    } else {
        let extra = used_tpl
            .map(|t| format!(" (template {t})"))
            .unwrap_or_default();
        println!("created {}{extra}", path.display());
    }
    Ok(())
}

/// `read <name>`.
pub fn cmd_read(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    ensure_unlocked(uc, &path)?;
    let body = uc.read(&path);
    if json {
        println!(
            "{}",
            json!({"name": name, "content": body, "tags": uc.tags_of(&path)}).to_string()
        );
    } else {
        print!("{body}");
        if !body.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

/// `append <name> <text…>` — remaining positionals join with spaces.
pub fn cmd_append(
    uc: &NotesUseCase<NoteStore>,
    args: &[String],
    json: bool,
) -> Result<(), String> {
    let (name, text) = match args {
        [name, rest @ ..] => {
            if rest.is_empty() {
                return Err(format!(
                    "missing text — usage: cli-notes append {name} <text>"
                ));
            }
            (name.as_str(), rest.join(" "))
        }
        [] => return Err("missing arguments — usage: cli-notes append <name> <text>".into()),
    };
    let (_, path) = find_note(uc, name)?;
    ensure_unlocked(uc, &path)?;
    uc.append(&path, &text)
        .map_err(|e| format!("append failed: {e}"))?;
    if json {
        println!("{}", json!({"appended": name, "bytes": text.len()}).to_string());
    } else {
        println!("appended to {name}");
    }
    Ok(())
}

/// `edit <name>` — open in `$VISUAL`/`$EDITOR`; falls back to printing path.
pub fn cmd_edit(uc: &NotesUseCase<NoteStore>, name: &str) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    ensure_unlocked(uc, &path)?;
    let editor = std::env::var("VISUAL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("EDITOR").ok().filter(|v| !v.trim().is_empty()));
    let Some(editor) = editor else {
        println!("{}", path.display());
        return Ok(());
    };
    let status = open_in_editor(&editor, &path);
    match status {
        Ok(()) => Ok(()),
        Err(e) => Err(format!("editor failed: {e}")),
    }
}

/// Spawn `$EDITOR <path>` through the platform shell so editor strings with
/// arguments (e.g. `code --wait`) work.
#[cfg(windows)]
fn open_in_editor(editor: &str, path: &Path) -> std::io::Result<()> {
    std::process::Command::new("cmd")
        .args(["/C", editor])
        .arg(path)
        .status()
        .map(|_| ())
}

/// Spawn `$EDITOR <path>` via `sh -c` on unix.
#[cfg(not(windows))]
fn open_in_editor(editor: &str, path: &Path) -> std::io::Result<()> {
    // `sh -c '<editor> "$@"' sh <path>` — editor string may contain args.
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("{editor} \"$@\""))
        .arg("sh")
        .arg(path)
        .status()
        .map(|_| ())
}

/// `search <query>`.
pub fn cmd_search(uc: &NotesUseCase<NoteStore>, query: &str, json: bool) {
    let hits = uc.search(query, 200);
    if json {
        let v: Vec<Value> = hits
            .iter()
            .map(|h| {
                json!({
                    "note": h.name,
                    "line": h.line,
                    "text": h.text,
                    "path": h.path,
                    "score": h.kind.score(),
                    "match": h.kind.as_str(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return;
    }
    if hits.is_empty() {
        println!("(no matches)");
        return;
    }
    for h in &hits {
        if h.line == 0 {
            println!("{}\t({} match)", h.name, h.kind.as_str());
        } else {
            println!("{}:{}\t{}", h.name, h.line, h.text);
        }
    }
}

/// `delete <name>`.
pub fn cmd_delete(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    uc.delete(&path).map_err(|e| format!("delete failed: {e}"))?;
    if json {
        println!("{}", json!({"deleted": name}).to_string());
    } else {
        println!("deleted {name}");
    }
    Ok(())
}

/// `export <name> [--out f]`.
pub fn cmd_export(
    uc: &NotesUseCase<NoteStore>,
    data_dir: &Path,
    name: &str,
    out: Option<&Path>,
    json: bool,
) -> Result<(), String> {
    let (note_name, path) = find_note(uc, name)?;
    ensure_unlocked(uc, &path)?;
    let dest = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| paths::exports_dir(data_dir).join(format!("{note_name}.md")));
    uc.export(&path, &dest)
        .map_err(|e| format!("export failed: {e}"))?;
    if json {
        println!("{}", json!({"name": note_name, "out": dest}).to_string());
    } else {
        println!("exported {} → {}", note_name, dest.display());
    }
    Ok(())
}

/// Prompt for a passphrase (hidden input); empty → error.
fn prompt_passphrase(confirm: bool) -> Result<String, String> {
    let pass = rpassword::prompt_password("Passphrase: ").map_err(|e| e.to_string())?;
    if pass.is_empty() {
        return Err("empty passphrase".into());
    }
    if confirm {
        let again = rpassword::prompt_password("Confirm passphrase: ")
            .map_err(|e| e.to_string())?;
        if pass != again {
            return Err("passphrases do not match".into());
        }
    }
    Ok(pass)
}

/// `lock <name>` — encrypt note content in place (marker + base64 age).
pub fn cmd_lock(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    if uc.is_locked(&path) {
        return Err(format!("note already locked: {name}"));
    }
    let plain = uc.read_bytes(&path).map_err(|e| format!("read failed: {e}"))?;
    let pass = prompt_passphrase(true)?;
    let locked = crypto::lock_bytes(&plain, &pass)?;
    uc.write_bytes(&path, &locked)
        .map_err(|e| format!("lock failed: {e}"))?;
    if json {
        println!("{}", json!({"locked": name}).to_string());
    } else {
        println!("locked {name}");
    }
    Ok(())
}

/// `unlock <name>` — decrypt a locked note in place.
pub fn cmd_unlock(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    if !uc.is_locked(&path) {
        return Err(format!("note is not locked: {name}"));
    }
    let data = uc.read_bytes(&path).map_err(|e| format!("read failed: {e}"))?;
    let pass = prompt_passphrase(false)?;
    let plain = crypto::unlock_bytes(&data, &pass)?;
    uc.write_bytes(&path, &plain)
        .map_err(|e| format!("unlock failed: {e}"))?;
    if json {
        println!("{}", json!({"unlocked": name}).to_string());
    } else {
        println!("unlocked {name}");
    }
    Ok(())
}

/// `serve [--port N]` — blocking HTML server.
pub fn cmd_serve(data_dir: &Path, port: Option<u16>, _json: bool) -> Result<(), String> {
    serve::run(data_dir, port.unwrap_or(serve::DEFAULT_PORT))
}

/// `sync [--auto]` — git add/commit/push the notes dir.
pub fn cmd_sync(data_dir: &Path, auto: bool, json: bool) -> Result<(), String> {
    let notes = paths::notes_dir(data_dir);
    let report = sync::run(&notes, auto)?;
    if json {
        println!("{}", json!({"dir": notes, "report": report}).to_string());
    } else {
        println!("{report}");
    }
    Ok(())
}
