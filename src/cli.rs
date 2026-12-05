//! Non-interactive subcommands for `cli-notes`.
//!
//! All commands go through the `NotesOps` port (`NotesUseCase`) so the CLI
//! and the TUI share the same storage layer. Command handlers live in
//! [`commands`].

mod commands;

use std::path::PathBuf;

use cli_notes::adapters::notes::NoteStore;
use cli_notes::application::notes::NotesUseCase;
use cli_notes::application::paths;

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
    /// `--tag` values (repeatable; `new`/`list`).
    tags: Vec<String>,
    /// `--tpl` template name (`new`).
    tpl: Option<String>,
    /// `--port` (`serve`).
    port: Option<u16>,
    /// `--auto` (`sync`).
    auto: bool,
    positional: Vec<String>,
}

/// Parse argv (after the binary name). `--data-dir`/`--out`/`--tpl`/`--port`
/// accept `=v` or a following value; `--tag` is repeatable; `--json`/`--auto`
/// are flags. Unknown `--*` → usage error.
fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        data_dir: None,
        json: false,
        out: None,
        tags: vec![],
        tpl: None,
        port: None,
        auto: false,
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
        } else if let Some(v) = s.strip_prefix("--tag=") {
            a.tags.push(v.to_string());
        } else if s == "--tag" {
            i += 1;
            match args.get(i) {
                Some(v) => a.tags.push(v.clone()),
                None => return Err("--tag needs a value".into()),
            }
        } else if let Some(v) = s.strip_prefix("--tpl=") {
            a.tpl = Some(v.to_string());
        } else if s == "--tpl" {
            i += 1;
            match args.get(i) {
                Some(v) => a.tpl = Some(v.clone()),
                None => return Err("--tpl needs a value".into()),
            }
        } else if let Some(v) = s.strip_prefix("--port=") {
            a.port = Some(parse_port(v)?);
        } else if s == "--port" {
            i += 1;
            match args.get(i).map(|v| parse_port(v)).transpose() {
                Ok(Some(p)) => a.port = Some(p),
                Ok(None) => return Err("--port needs a value".into()),
                Err(e) => return Err(e),
            }
        } else if s == "--json" {
            a.json = true;
        } else if s == "--auto" {
            a.auto = true;
        } else if let Some(v) = s.strip_prefix("--") {
            return Err(format!("unknown flag --{v}"));
        } else {
            a.positional.push(s.clone());
        }
        i += 1;
    }
    Ok(a)
}

fn parse_port(v: &str) -> Result<u16, String> {
    v.parse::<u16>()
        .map_err(|_| format!("invalid --port '{v}' (expected 1-65535)"))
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
            commands::cmd_list(&uc, rest, &a.tags, a.json)?;
            Ok(Outcome::Done)
        }
        "new" => {
            let name = commands::one_arg(rest, "new <name>")?;
            commands::cmd_new(&uc, &dir, name, &a.tags, a.tpl.as_deref(), a.json)?;
            Ok(Outcome::Done)
        }
        "read" => {
            let name = commands::one_arg(rest, "read <name>")?;
            commands::cmd_read(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "append" => {
            commands::cmd_append(&uc, rest, a.json)?;
            Ok(Outcome::Done)
        }
        "edit" => {
            let name = commands::one_arg(rest, "edit <name>")?;
            commands::cmd_edit(&uc, name)?;
            Ok(Outcome::Done)
        }
        "search" => {
            let query = commands::one_arg(rest, "search <query>")?;
            commands::cmd_search(&uc, query, a.json);
            Ok(Outcome::Done)
        }
        "delete" => {
            let name = commands::one_arg(rest, "delete <name>")?;
            commands::cmd_delete(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "export" => {
            let name = commands::one_arg(rest, "export <name>")?;
            commands::cmd_export(&uc, &dir, name, a.out.as_deref(), a.json)?;
            Ok(Outcome::Done)
        }
        "lock" => {
            let name = commands::one_arg(rest, "lock <name>")?;
            commands::cmd_lock(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "unlock" => {
            let name = commands::one_arg(rest, "unlock <name>")?;
            commands::cmd_unlock(&uc, name, a.json)?;
            Ok(Outcome::Done)
        }
        "serve" => {
            commands::cmd_serve(&dir, a.port, a.json)?;
            Ok(Outcome::Done)
        }
        "sync" => {
            commands::cmd_sync(&dir, a.auto, a.json)?;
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
         \x20   list [--tag t]           list notes (name, size)\n\
         \x20   new <name> [--tag t]… [--tpl t]   create a note\n\
         \x20   read <name>              print note content\n\
         \x20   append <name> <text>     append text to a note\n\
         \x20   edit <name>              open note in $EDITOR\n\
         \x20   search <query>           ranked search (name/tag/heading/body)\n\
         \x20   delete <name>            delete a note\n\
         \x20   export <name> [--out f]  write note to <dir>/exports/ or --out\n\
         \x20   lock <name>              encrypt a note with a passphrase\n\
         \x20   unlock <name>            decrypt a locked note\n\
         \x20   serve [--port N]         render notes as HTML (default :8080)\n\
         \x20   sync [--auto]            git add+commit+push the notes dir\n\
         \n\
         FLAGS:\n\
         \x20   --data-dir <dir>         data dir (env CLI_NOTES_HOME, default ~/cli-notes)\n\
         \x20   --json                   machine-readable output\n\
         \x20   --out <file>             export destination (export only)\n\
         \x20   --tag <tag>              filter by frontmatter tag (repeatable)\n\
         \x20   --tpl <name>             template for new (templates/<name>.md)\n\
         \x20   --port <n>               serve listen port\n\
         \x20   --auto                   sync without prompting (reserved)\n\
         \n\
         Notes live in <data-dir>/notes/*.md; tags are frontmatter \
         `tags: [a, b]`; templates in <data-dir>/templates/."
    );
}
