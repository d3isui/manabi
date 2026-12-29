//! Development helper: the Manabi core behind a local HTTP endpoint, so the UI
//! can be worked on (and tested) in an ordinary browser without the desktop shell.
//!
//!   cargo run -p manabi-devserver             progress kept in .dev-data/
//!   cargo run -p manabi-devserver -- --memory throwaway progress
//!
//! POST /api/call   {"cmd": "...", "args": {...}}  -> {"ok": ...} | {"error": "..."}
//! POST /api/clock  {"advance": seconds}           -> moves the server's clock forward
//! GET  /*          files from dist/ (after `npm run build`)
//!
//! It listens on 127.0.0.1 only and is not part of the shipped app.

use manabi_core::{pack::load_packs, App, Store};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Response, Server};

static CLOCK_OFFSET: AtomicI64 = AtomicI64::new(0);

fn now() -> i64 {
    let real = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    real + CLOCK_OFFSET.load(Ordering::Relaxed)
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header")
}

fn json_response(status: u16, body: Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body.to_string())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let memory = std::env::args().any(|a| a == "--memory");
    let port = std::env::var("MANABI_DEV_PORT").unwrap_or_else(|_| "1421".into());

    // Packs are read from disk at start-up, so content edits only need a restart.
    let (packs, problems) = load_packs(&[], Some(&root.join("packs")));
    for p in &problems {
        eprintln!("pack problem: {p}");
    }
    let (store, db) = if memory {
        (Store::open_in_memory()?, "(in memory)".to_string())
    } else {
        let dir = root.join(".dev-data");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("progress.sqlite3");
        (Store::open(&path)?, path.display().to_string())
    };
    let app = App::new(packs, store).with_info(json!({
        "version": format!("{} (dev server)", env!("CARGO_PKG_VERSION")),
        "database": db,
        "pack_dir": root.join("packs").display().to_string(),
        "pack_problems": problems,
    }));

    let dist = root.join("dist");
    let server = Server::http(format!("127.0.0.1:{port}")).map_err(|e| e.to_string())?;
    println!("Manabi dev server on http://127.0.0.1:{port}  (data: {db})");

    for mut req in server.incoming_requests() {
        let url = req.url().split('?').next().unwrap_or("/").to_string();
        let response = match (req.method().clone(), url.as_str()) {
            (Method::Post, "/api/call") | (Method::Post, "/api/clock") => {
                let mut body = String::new();
                let _ = req.as_reader().take(1 << 20).read_to_string(&mut body);
                match serde_json::from_str::<Value>(&body) {
                    Err(e) => json_response(400, json!({ "error": format!("bad request: {e}") })),
                    Ok(v) if url == "/api/clock" => {
                        let by = v.get("advance").and_then(Value::as_i64).unwrap_or(0);
                        CLOCK_OFFSET.fetch_add(by, Ordering::Relaxed);
                        json_response(200, json!({ "ok": now() }))
                    }
                    Ok(v) => {
                        let cmd = v.get("cmd").and_then(Value::as_str).unwrap_or("");
                        let args = v.get("args").cloned().unwrap_or_else(|| json!({}));
                        match app.dispatch_at(cmd, &args, now()) {
                            Ok(out) => json_response(200, json!({ "ok": out })),
                            Err(e) => json_response(400, json!({ "error": e.to_string() })),
                        }
                    }
                }
            }
            (Method::Get, path) => {
                let rel = path.trim_start_matches('/');
                let safe = !rel.split('/').any(|part| part == ".." || part.starts_with('.'));
                let mut file = dist.join(if rel.is_empty() { "index.html" } else { rel });
                if !safe || !file.is_file() {
                    file = dist.join("index.html");
                }
                match std::fs::read(&file) {
                    Ok(bytes) => Response::from_data(bytes)
                        .with_header(header("Content-Type", content_type(&file))),
                    Err(_) => Response::from_data(
                        b"dist/ not found. Run `npm run build`, or use `npm run dev:web`.".to_vec(),
                    )
                    .with_status_code(404),
                }
            }
            _ => json_response(405, json!({ "error": "method not allowed" })),
        };
        let _ = req.respond(response);
    }
    Ok(())
}
