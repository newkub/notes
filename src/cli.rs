//! Non-interactive subcommands for `cli-notes`.
//!
//! All commands go through the `NotesOps` port (`NotesUseCase`) so the CLI
//! and the TUI share the same storage layer.

use std::path::{Path, PathBuf};

use cli_notes::adapters::notes::NoteStore;
use cli_notes::application::notes::NotesUseCase;
use cli_notes::application::paths;
use serde_json::{json, Value};

/// Result of dispatching CLI args.
pub enum Outcome {
    /// Launch the interactive TUI with this data dir.
    Interactive(PathBuf),
    /// Command finished; exit 0.
    Done,
}

/// Parsed global flags + positional args.
struct Args {
    data_dir: Option<PathBuf>,
    json: bool,
    out: Option<PathBuf>,
    positional: Vec<String>,
}

/// Parse argv (after the binary name). `--data-dir`/`--out` accept `=v` or
/// a following value; `--json` is a flag. Unknown `--*` → usage error.
fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data_dir: None,
        json: false,
        out: None,
        positional: vec![],
    };
    let mut i = 0;
    while i < args.len() {
        let s = &args[i];
        if let Some(v) = s.strip_prefix("--data-dir=") {
            a.data_dir = Some(PathBuf::from(v));
        } else if s == "--data-dir" {
            i += 1;
            a.data_dir = args.get(i).map(PathBuf::from);
            if a.data_dir.is_none() {
                return Err("--data-dir needs a value".into());
            }
        } else if let Some(v) = s.strip_prefix("--out=") {
            a.out = Some(PathBuf::from(v));
        } else if s == "--out" {
            i += 1;
            a.out = args.get(i).map(PathBuf::from);
            if a.out.is_none() {
                return Err("--out needs a value".into());
            }
        } else if s == "--json" {
            a.json = true;
        } else if let Some(v) = s.strip_prefix("--") {
            return Err(format!("unknown flag --{v}"));
        } else {
            a.positional.push(s.clone());
        }
        i += 1;
    }
    Ok(a)
}

/// Dispatch argv → TUI launch or a subcommand. Errors are usage errors.
pub fn dispatch(args: Vec<String>) -> Result<Outcome, String> {
    let a = parse(&args)?;
    let dir = paths::data_dir(a.data_dir.as_deref());
    let uc = NotesUseCase::new(NoteStore::load(&dir));

    let Some(cmd) = a.positional.first().map(String::as_str) else {
        return Ok(Outcome::Interactive(dir));
    };
    let rest = &a.positional[1..];

    match cmd {
        "tui" => Ok(Outcome::Interactive(dir)),
        "help" | "--help" | "-h" => {
            print_usage();
            Ok(Outcome::Done)
        }
        "list" => {
            no_args(rest)?;
            cmd_list(&uc, a.json);
            Ok(Outcome::Done)
        }
        "new" => {
            let name = one_arg(rest, "new <name>")?;
            cmd_new(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "read" => {
            let name = one_arg(rest, "read <name>")?;
            cmd_read(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "search" => {
            let query = one_arg(rest, "search <query>")?;
            cmd_search(&uc, query, a.json);
            Ok(Outcome::Done)
        }
        "delete" => {
            let name = one_arg(rest, "delete <name>")?;
            cmd_delete(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "export" => {
            let name = one_arg(rest, "export <name>")?;
            cmd_export(&uc, &dir, name, a.out.as_deref(), a.json)?;
            Ok(Outcome::Done)
        }
        other => Err(format!(
            "unknown command '{other}' — try `cli-notes help`"
        )),
    }
}

fn print_usage() {
    println!(
        "cli-notes — markdown notes CLI + TUI\n\
         \n\
         USAGE:\n\
         \x20   cli-notes [tui] [--data-dir <dir>]   interactive TUI (default)\n\
         \x20   cli-notes <cmd> [args] [--json] [--data-dir <dir>]\n\
         \n\
         COMMANDS:\n\
         \x20   list                      list notes (name, size)\n\
         \x20   new <name>                create a note\n\
         \x20   read <name>               print note content\n\
         \x20   search <query>            substring search (name + body)\n\
         \x20   delete <name>             delete a note\n\
         \x20   export <name> [--out f]   write note to <dir>/exports/ or --out\n\
         \n\
         FLAGS:\n\
         \x20   --data-dir <dir>          data dir (env CLI_NOTES_HOME, default ~/cli-notes)\n\
         \x20   --json                    machine-readable output\n\
         \x20   --out <file>              export destination (export only)\n\
         \n\
         Notes live in <data-dir>/notes/*.md."
    );
}

fn no_args(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("unexpected argument '{}'", args[0]))
    }
}

fn one_arg<'a>(args: &'a [String], usage: &str) -> Result<&'a str, String> {
    match args {
        [name] => Ok(name.as_str()),
        [] => Err(format!("missing argument — usage: cli-notes {usage}")),
        _ => Err(format!("too many arguments — usage: cli-notes {usage}")),
    }
}

/// Resolve `<name>` to a note path or return a usage-style error.
fn find_note(
    uc: &NotesUseCase<NoteStore>,
    name: &str,
) -> Result<(String, PathBuf), String> {
    let rows = uc.list();
    let want = name.trim().to_lowercase();
    let want = want.strip_suffix(".md").unwrap_or(&want).to_string();
    rows.into_iter()
        .find(|(n, _, _)| n.to_lowercase() == want)
        .map(|(n, p, _)| (n, p))
        .ok_or_else(|| format!("note not found: {name}"))
}

fn cmd_list(uc: &NotesUseCase<NoteStore>, json: bool) {
    let rows = uc.list();
    if json {
        let v: Vec<Value> = rows
            .iter()
            .map(|(n, p, s)| json!({"name": n, "path": p, "size": s}))
            .collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return;
    }
    if rows.is_empty() {
        println!("(no notes)");
        return;
    }
    for (name, _, size) in &rows {
        println!("{name}\t{}", cli_notes::domain::format_size(*size));
    }
}

fn cmd_new(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let valid = cli_notes::application::validate::name(name).map_err(|e| format!("{e}: {name}"))?;
    let path = uc.create(&valid);
    if json {
        println!("{}", json!({"name": valid, "path": path}).to_string());
    } else {
        println!("created {}", path.display());
    }
    Ok(())
}

fn cmd_read(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    let body = uc.read(&path);
    if json {
        println!("{}", json!({"name": name, "content": body}).to_string());
    } else {
        print!("{body}");
        if !body.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

fn cmd_search(uc: &NotesUseCase<NoteStore>, query: &str, json: bool) {
    let hits = uc.search(query, 200);
    if json {
        let v: Vec<Value> = hits
            .iter()
            .map(|h| json!({"note": h.name, "line": h.line, "text": h.text, "path": h.path}))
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
            println!("{}\t(title match)", h.name);
        } else {
            println!("{}:{}\t{}", h.name, h.line, h.text);
        }
    }
}

fn cmd_delete(uc: &NotesUseCase<NoteStore>, name: &str, json: bool) -> Result<(), String> {
    let (_, path) = find_note(uc, name)?;
    uc.delete(&path).map_err(|e| format!("delete failed: {e}"))?;
    if json {
        println!("{}", json!({"deleted": name}).to_string());
    } else {
        println!("deleted {name}");
    }
    Ok(())
}

fn cmd_export(
    uc: &NotesUseCase<NoteStore>,
    data_dir: &Path,
    name: &str,
    out: Option<&Path>,
    json: bool,
) -> Result<(), String> {
    let (note_name, path) = find_note(uc, name)?;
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
