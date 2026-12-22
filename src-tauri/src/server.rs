//! Zero-dependency loopback HTTP server for headless UI mode, `--screenshot`, and Playwright tests.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use adt_tauri_host::bind_loopback_port;

use crate::handlers::{AppState, handle_api_json};

const EMBEDDED_HTML: &str = include_str!("../../ui/dist/index.html");

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0u128, |d| d.as_nanos());
    let pid = u128::from(std::process::id());
    format!("{nanos:032x}{pid:032x}")
}

fn inject_token_meta(html: &str, token: &str) -> String {
    let meta = format!(r#"<meta name="sw-token" content="{token}" />"#);
    if let Some(idx) = html.find("</head>") {
        return format!("{}{meta}\n{}", &html[..idx], &html[idx..]);
    }
    format!("{meta}\n{html}")
}

fn write_http(mut stream: TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(stream: TcpStream, state: &AppState, token: &str) {
    let Ok(reader_stream) = stream.try_clone() else { return };
    let mut reader = BufReader::new(reader_stream);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).is_err() || req_line.is_empty() {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1];

    let mut content_len = 0usize;
    let mut req_token = String::new();
    loop {
        let mut hline = String::new();
        if reader.read_line(&mut hline).is_err() || hline.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = hline.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("x-sanewindows-token") {
                req_token = v.trim().to_string();
            }
        }
    }

    let mut body = String::new();
    if content_len > 0 && content_len <= 4 * 1024 * 1024 {
        let mut buf = vec![0u8; content_len];
        if reader.read_exact(&mut buf).is_ok() {
            body = String::from_utf8_lossy(&buf).to_string();
        }
    }

    if path == "/" || path == "/index.html" {
        let page = inject_token_meta(EMBEDDED_HTML, token);
        write_http(stream, "200 OK", "text/html; charset=utf-8", page.as_bytes());
        return;
    }

    if path.starts_with("/api/") {
        if method == "POST" && req_token != token {
            write_http(stream, "403 Forbidden", "application/json; charset=utf-8", br#"{"ok":false,"error":"Invalid token"}"#);
            return;
        }
        let json = handle_api_json(state, method, path, &body);
        write_http(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    write_http(stream, "404 Not Found", "text/plain", b"Not Found");
}

pub fn serve_headless(state: AppState, preferred_port: Option<u16>) -> Result<(), String> {
    let listener = bind_loopback_port(preferred_port).map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let token = generate_token();
    println!("SELF_TEST_OK http://{addr}/");
    let _ = std::io::stdout().flush();
    run_accept_loop(listener, state, token);
    Ok(())
}

pub fn run_accept_loop(listener: TcpListener, state: AppState, token: String) {
    for stream in listener.incoming().flatten() {
        let st = state.clone();
        let tok = token.clone();
        thread::spawn(move || handle_client(stream, &st, &tok));
    }
}
