//! `serve` — tiny local HTTP server rendering notes as HTML.
//!
//! - `GET /` — list of notes (links).
//! - `GET /<name>` — rendered markdown (frontmatter stripped, tags shown).
//! - Locked notes render a "locked" notice instead of ciphertext.

use std::path::Path;

use crate::adapters::notes::NoteStore;
use crate::application::notes::NotesUseCase;
use crate::domain::{frontmatter, is_locked_content};

/// Default listen port for `cli-notes serve`.
pub const DEFAULT_PORT: u16 = 8080;

/// Run the server until killed. Blocks forever.
pub fn run(data_dir: &Path, port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let server = tiny_http::Server::http(&addr)
        .map_err(|e| format!("cannot bind {addr}: {e}"))?;
    eprintln!("cli-notes serving on http://{addr} (Ctrl+C to stop)");

    let uc = NotesUseCase::new(NoteStore::load(data_dir));
    for req in server.incoming_requests() {
        let url = req.url().to_string();
        let path = url.split('?').next().unwrap_or("/");
        let (status, body) = route(&uc, path);
        let response = tiny_http::Response::from_string(body)
            .with_status_code(status)
            .with_header(
                tiny_http::Header::from_bytes("Content-Type", "text/html; charset=utf-8")
                    .unwrap_or_else(|_| tiny_http::Header::from_bytes("Content-Type", "text/plain").unwrap()),
            );
        let _ = req.respond(response);
    }
    Ok(())
}

/// Dispatch one request path → `(status, html)`.
fn route(uc: &NotesUseCase<NoteStore>, path: &str) -> (u16, String) {
    match path {
        "/" | "" | "/index.html" => (200, index(uc)),
        p => {
            let name = p.trim_start_matches('/');
            if name.is_empty() || name.contains('/') {
                return (404, page("Not found", "<p>Not found.</p>"));
            }
            let Some((note_name, note_path, _)) = uc.find(&percent_decode(name)) else {
                return (404, page("Not found", "<p>Note not found.</p>"));
            };
            let content = uc.read(&note_path);
            if is_locked_content(&content) {
                return (
                    200,
                    page(
                        &note_name,
                        &format!(
                            "<p>🔒 <code>{}</code> is locked. Unlock it with \
                             <code>cli-notes unlock {}</code>.</p>",
                            esc(&note_name),
                            esc(&note_name)
                        ),
                    ),
                );
            }
            let tags = frontmatter::tags(&content);
            let body_md = strip_frontmatter(&content);
            let html = markdown_to_html(body_md);
            let tag_html = if tags.is_empty() {
                String::new()
            } else {
                format!(
                    "<p class=\"tags\">{}</p>",
                    tags.iter()
                        .map(|t| format!("<code>{}</code>", esc(t)))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            };
            (200, page(&note_name, &format!("{tag_html}<article>{html}</article>")))
        }
    }
}

/// Index page: links to every note.
fn index(uc: &NotesUseCase<NoteStore>) -> String {
    let rows = uc.list();
    let mut items = String::new();
    for (name, _, _) in &rows {
        items.push_str(&format!(
            "<li><a href=\"/{}\">{}</a></li>",
            url_encode(name),
            esc(name)
        ));
    }
    let body = if rows.is_empty() {
        "<p>(no notes)</p>".to_string()
    } else {
        format!("<ul>{items}</ul>")
    };
    page("cli-notes", &body)
}

/// Full HTML document wrapper.
fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><style>\
         body{{font-family:system-ui,sans-serif;max-width:52rem;margin:2rem auto;\
         padding:0 1rem;line-height:1.6;color:#1c1c1c}}\
         a{{color:#0969da}}code{{background:#f0f0f0;padding:.1em .3em;border-radius:4px}}\
         .tags code{{background:#ddf4ff}}article pre{{background:#f6f8fa;padding:1em;\
         overflow-x:auto;border-radius:6px}}article code{{background:#eff1f3}}\
         </style></head><body>{}</body></html>",
        esc(title),
        body
    )
}

/// Markdown → HTML via pulldown-cmark (frontmatter already stripped).
fn markdown_to_html(md: &str) -> String {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_TABLES);
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    opts.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    let parser = pulldown_cmark::Parser::new_ext(md, opts);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// Remove the leading `---` frontmatter block (keeps body only).
fn strip_frontmatter(content: &str) -> &str {
    if !frontmatter::has_frontmatter(content) {
        return content;
    }
    let mut offset = 0usize;
    for (i, line) in content.lines().enumerate().skip(1) {
        if line.trim() == "---" {
            offset = content
                .lines()
                .take(i + 1)
                .map(|l| l.len() + 1)
                .sum::<usize>();
            break;
        }
    }
    &content[offset.min(content.len())..]
}

/// Minimal percent-decoding for URL path segments.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encode a note name for use in `href`.
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// HTML-escape `s`.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
