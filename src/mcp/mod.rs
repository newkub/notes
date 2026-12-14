//! MCP server — JSON-RPC 2.0 over stdio (newline-delimited messages).
//!
//! Same transport shape as `apps/files`' MCP server. Note operations go
//! through the same `NotesUseCase` the CLI uses; the store resolves to
//! the default data dir unless `NOTES_DATA_DIR` is set.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::adapters::notes::NoteStore;
use crate::application::notes::NotesUseCase;
use crate::application::paths;

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Serve MCP on stdin/stdout until EOF. Blocking; returns on stdin close.
pub fn serve() -> std::result::Result<(), String> {
	let stdin = std::io::stdin();
	let mut out = std::io::stdout().lock();
	for line in stdin.lock().lines() {
		let line = line.map_err(|e| format!("stdin: {e}"))?;
		let line = line.trim();
		if line.is_empty() {
			continue;
		}
		match serde_json::from_str::<Value>(line) {
			Ok(req) => handle(&req, &mut out),
			Err(e) => respond_err(&mut out, Value::Null, -32700, &format!("parse error: {e}")),
		}
	}
	Ok(())
}

fn handle(req: &Value, out: &mut impl Write) {
	let id = req.get("id").cloned();
	let method = req.get("method").and_then(Value::as_str).unwrap_or("");
	let Some(id) = id else { return };

	let result = match method {
		"initialize" => Ok(json!({
			"protocolVersion": PROTOCOL_VERSION,
			"capabilities": { "tools": {} },
			"serverInfo": { "name": "notes", "version": env!("CARGO_PKG_VERSION") },
		})),
		"ping" => Ok(json!({})),
		"tools/list" => Ok(json!({ "tools": tools() })),
		"tools/call" => {
			let params = req.get("params").cloned().unwrap_or(Value::Null);
			call_tool(&params)
		}
		_ => {
			respond_err(out, id, -32601, &format!("method not found: {method}"));
			return;
		}
	};
	match result {
		Ok(v) => respond_ok(out, id, v),
		Err(e) => respond_err(out, id, -32602, &e),
	}
}

fn respond_ok(out: &mut impl Write, id: Value, result: Value) {
	let msg = json!({ "jsonrpc": "2.0", "id": id, "result": result });
	let _ = writeln!(out, "{msg}");
	let _ = out.flush();
}

fn respond_err(out: &mut impl Write, id: Value, code: i64, message: &str) {
	let msg = json!({
		"jsonrpc": "2.0",
		"id": id,
		"error": { "code": code, "message": message },
	});
	let _ = writeln!(out, "{msg}");
	let _ = out.flush();
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
	args.get(key)
		.and_then(Value::as_str)
		.ok_or_else(|| format!("missing argument '{key}'"))
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
	args.get(key).and_then(Value::as_str)
}

fn path_arg(args: &Value, key: &str) -> Result<PathBuf, String> {
	let s = str_arg(args, key)?;
	Ok(PathBuf::from(s))
}

fn tool_result(v: Value) -> Value {
	json!({
		"content": [{ "type": "text", "text": v.to_string() }],
	})
}

fn call_tool(params: &Value) -> std::result::Result<Value, String> {
	let name = params
		.get("name")
		.and_then(Value::as_str)
		.ok_or_else(|| "missing tool name".to_string())?;
	let args = params.get("arguments").cloned().unwrap_or(json!({}));
	let dir_arg = opt_str(&args, "data_dir").map(PathBuf::from);
	let dir = paths::data_dir(dir_arg.as_deref());
	let uc = NotesUseCase::new(NoteStore::load(&dir));

	let value = match name {
		"notes_list" => {
			let notes: Vec<Value> = uc
				.list()
				.iter()
				.map(|(name, path, size)| {
					json!({ "name": name, "path": path, "size": size })
				})
				.collect();
			json!({ "notes": notes })
		}
		"notes_read" => {
			let path = path_arg(&args, "path")?;
			let content = uc.read(&path);
			json!({ "path": path, "content": content })
		}
		"notes_create" => {
			let name = str_arg(&args, "name")?;
			let path = uc.create(name);
			json!({ "created": path })
		}
		"notes_write" => {
			let path = path_arg(&args, "path")?;
			let content = str_arg(&args, "content")?;
			uc.write(&path, content).map_err(|e| e.to_string())?;
			json!({ "written": path })
		}
		"notes_append" => {
			let path = path_arg(&args, "path")?;
			let text = str_arg(&args, "text")?;
			uc.append(&path, text).map_err(|e| e.to_string())?;
			json!({ "appended": path })
		}
		"notes_search" => {
			let query = str_arg(&args, "query")?;
			let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
			let hits: Vec<Value> = uc
				.search(query, limit)
				.iter()
				.map(|h| json!({ "hit": format!("{h:?}") }))
				.collect();
			json!({ "hits": hits })
		}
		"notes_delete" => {
			let path = path_arg(&args, "path")?;
			uc.delete(&path).map_err(|e| e.to_string())?;
			json!({ "deleted": path })
		}
		_ => return Err(format!("unknown tool: {name}")),
	};
	Ok(tool_result(value))
}

fn tools() -> Vec<Value> {
	vec![
		json!({"name":"notes_list","description":"List all notes","inputSchema":{"type":"object","properties":{"data_dir":{"type":"string"}}}}),
		json!({"name":"notes_read","description":"Read a note by path","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"data_dir":{"type":"string"}},"required":["path"]}}),
		json!({"name":"notes_create","description":"Create a note by name","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"data_dir":{"type":"string"}},"required":["name"]}}),
		json!({"name":"notes_write","description":"Overwrite a note's content","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"},"data_dir":{"type":"string"}},"required":["path","content"]}}),
		json!({"name":"notes_append","description":"Append text to a note","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"text":{"type":"string"},"data_dir":{"type":"string"}},"required":["path","text"]}}),
		json!({"name":"notes_search","description":"Full-text search across notes","inputSchema":{"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer"},"data_dir":{"type":"string"}},"required":["query"]}}),
		json!({"name":"notes_delete","description":"Delete a note by path","inputSchema":{"type":"object","properties":{"path":{"type":"string"},"data_dir":{"type":"string"}},"required":["path"]}}),
	]
}
