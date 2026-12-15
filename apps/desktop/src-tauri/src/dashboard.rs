//! Browser dashboard: the open vault in the user's own browser.
//!
//! "Im Browser öffnen" (`open_dashboard`) starts a small HTTP server on
//! 127.0.0.1 (a random port, never another interface) and opens the link
//! `http://127.0.0.1:<port>/#<token>` in the system browser. The page (`../dashboard/`, plain
//! HTML/JS, served from the binary) lists the items like the app – without
//! secrets – and fetches a secret only when the user reveals or copies it,
//! exactly like the app's own webview (`secrets::list_entries`, `reveal`,
//! `copy_secret_with`, `item_totp`).
//!
//! Who may ask:
//! * every `/api/` request carries the session token (`Authorization:
//!   Bearer`, 256 random bits, compared in constant time). It sits in the
//!   link's fragment, which the browser never sends; the page moves it into
//!   `sessionStorage` and removes it from the address bar. A custom header
//!   also keeps other web pages out: they cannot send it cross-origin
//!   without a CORS preflight, which is never allowed.
//! * The token belongs to one unlock (the lock epoch it was made in): after
//!   a lock or vault switch every request is `unauthorized` and the user
//!   opens a fresh link from the app.
//! * `Host` must be exactly `127.0.0.1:<port>` (DNS rebinding), a present
//!   `Origin` must be the dashboard's own.
//! * Responses: `no-store`, a strict CSP (scripts and styles only from the
//!   dashboard itself), no framing, no referrer.
//!
//! Desktop only. The server runs until the app quits; with the vault locked
//! it answers `locked` / `unauthorized` and holds nothing.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::commands::{run, CmdResult, Shared};
use crate::error::{AppError, AppResult};
use crate::secrets::{self, SecretField};
use crate::state::Core;
use crate::wipe::Wiped;

const INDEX_HTML: &str = include_str!("../dashboard/index.html");
const APP_JS: &str = include_str!("../dashboard/app.js");
const APP_CSS: &str = include_str!("../dashboard/app.css");
const ICON_SVG: &str = include_str!("../../../../assets/keystead.svg");

/// Request line + headers.
const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 8 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
/// Connections handled at once (a browser opens a few; anything beyond is
/// closed right away).
const MAX_CONNECTIONS: usize = 16;

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

struct Session {
    token: Zeroizing<String>,
    /// `Core::lock_epoch` when the token was made: a lock invalidates it.
    epoch: u64,
    /// The vault the link was made for (the API's "page vault").
    vault_id: String,
}

struct Dashboard {
    port: u16,
    core: Arc<Core>,
    session: Mutex<Option<Session>>,
    connections: AtomicUsize,
}

static DASHBOARD: OnceLock<Arc<Dashboard>> = OnceLock::new();

/// `open_dashboard` → `null`: opens the dashboard in the system browser
/// (starts the server on first use). The link with its token goes from here
/// straight to the browser – never through the webview. `locked` without an
/// open vault.
#[tauri::command]
pub async fn open_dashboard(core: Shared<'_>) -> CmdResult<()> {
    run(&core, true, |c| {
        let url = Zeroizing::new(link(c)?);
        open::that_detached(url.as_str()).map_err(|e| AppError::io(format!("browser: {e}")))
    })
    .await
}

fn link(core: &Arc<Core>) -> AppResult<String> {
    // Under the state lock: the epoch belongs to the vault that is open now.
    let (epoch, vault_id) = {
        let st = core.state();
        let vault_id = st.vault()?.id().to_owned();
        (core.lock_epoch(), vault_id)
    };
    let dashboard = match DASHBOARD.get() {
        Some(d) => Arc::clone(d),
        None => {
            let started = start(Arc::clone(core))?;
            Arc::clone(DASHBOARD.get_or_init(|| started))
        }
    };
    let mut session = lock(&dashboard.session);
    // One token per unlock: a second click keeps open tabs working.
    if session
        .as_ref()
        .is_none_or(|s| s.epoch != epoch || s.vault_id != vault_id)
    {
        *session = Some(Session {
            token: new_token()?,
            epoch,
            vault_id,
        });
    }
    let token = &session.as_ref().expect("just set").token;
    Ok(format!(
        "http://127.0.0.1:{}/#{}",
        dashboard.port,
        token.as_str()
    ))
}

fn new_token() -> AppResult<Zeroizing<String>> {
    let bytes = Zeroizing::new(keystead_core::crypto::random_array::<32>()?);
    Ok(Zeroizing::new(
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes.as_slice()),
    ))
}

fn start(core: Arc<Core>) -> AppResult<Arc<Dashboard>> {
    let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| AppError::io(format!("dashboard bind: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::io(format!("dashboard addr: {e}")))?
        .port();
    let dashboard = Arc::new(Dashboard {
        port,
        core,
        session: Mutex::new(None),
        connections: AtomicUsize::new(0),
    });
    let server = Arc::clone(&dashboard);
    std::thread::Builder::new()
        .name("keystead-dashboard".into())
        .spawn(move || serve(&server, listener))
        .map_err(|e| AppError::io(format!("dashboard thread: {e}")))?;
    Ok(dashboard)
}

fn serve(dashboard: &Arc<Dashboard>, listener: TcpListener) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if dashboard.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            dashboard.connections.fetch_sub(1, Ordering::SeqCst);
            continue; // dropped = closed
        }
        let d = Arc::clone(dashboard);
        let spawned = std::thread::Builder::new()
            .name("keystead-dashboard-conn".into())
            .spawn(move || {
                let _ = handle(&d, stream);
                d.connections.fetch_sub(1, Ordering::SeqCst);
            });
        if spawned.is_err() {
            dashboard.connections.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Zeroizing<Vec<u8>>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Zeroizing<Vec<u8>>,
}

impl Response {
    fn static_file(content_type: &'static str, body: &str) -> Response {
        Response {
            status: 200,
            content_type,
            body: Zeroizing::new(body.as_bytes().to_vec()),
        }
    }

    fn json(status: u16, value: &Value) -> Response {
        Response {
            status,
            content_type: "application/json; charset=utf-8",
            body: Zeroizing::new(serde_json::to_vec(value).unwrap_or_default()),
        }
    }

    fn error(status: u16, code: &str) -> Response {
        Response::json(status, &json!({ "error": code }))
    }
}

fn handle(dashboard: &Dashboard, stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let response = match read_request(&mut reader) {
        Ok(Some(request)) => respond(dashboard, &request),
        Ok(None) => return Ok(()), // closed before a request (a preconnect)
        Err(status) => Response::error(status, "bad_request"),
    };
    write_response(stream, &response)
}

/// `Err(status)` for a malformed or too large request.
fn read_request(reader: &mut impl BufRead) -> Result<Option<Request>, u16> {
    let mut head = Vec::new();
    loop {
        let start = head.len();
        let n = reader
            .by_ref()
            .take((MAX_HEAD_BYTES + 1 - head.len()) as u64)
            .read_until(b'\n', &mut head)
            .map_err(|_| 400u16)?;
        if n == 0 {
            return if head.is_empty() { Ok(None) } else { Err(400) };
        }
        if head.len() > MAX_HEAD_BYTES {
            return Err(431);
        }
        if head[start..] == *b"\r\n" || head[start..] == *b"\n" {
            break;
        }
    }
    let text = std::str::from_utf8(&head).map_err(|_| 400u16)?;
    let mut lines = text.lines();
    let mut first = lines.next().ok_or(400u16)?.split(' ');
    let (Some(method), Some(target), Some(version)) = (first.next(), first.next(), first.next())
    else {
        return Err(400);
    };
    if !version.starts_with("HTTP/1.") {
        return Err(400);
    }
    let headers: Vec<(String, String)> = lines
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, v)| v.parse::<usize>().map_err(|_| 400u16))
        .transpose()?
        .unwrap_or(0);
    if length > MAX_BODY_BYTES {
        return Err(413);
    }
    if headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("transfer-encoding"))
    {
        return Err(400);
    }
    let mut body = Zeroizing::new(vec![0u8; length]);
    reader.read_exact(&mut body).map_err(|_| 400u16)?;
    let path = target.split(['?', '#']).next().unwrap_or("/").to_owned();
    Ok(Some(Request {
        method: method.to_owned(),
        path,
        headers,
        body,
    }))
}

fn write_response(mut stream: TcpStream, response: &Response) -> std::io::Result<()> {
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        421 => "Misdirected Request",
        423 => "Locked",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
Cache-Control: no-store\r\nPragma: no-cache\r\nContent-Security-Policy: {CSP}\r\n\
X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n\
Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Resource-Policy: same-origin\r\n\
Connection: close\r\n\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

fn respond(dashboard: &Dashboard, request: &Request) -> Response {
    // DNS rebinding: only the address the link names.
    let host = format!("127.0.0.1:{}", dashboard.port);
    if request.header("host") != Some(host.as_str()) {
        return Response::error(421, "wrong_host");
    }
    if let Some(origin) = request.header("origin") {
        if origin != format!("http://{host}") {
            return Response::error(403, "wrong_origin");
        }
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => Response::static_file("text/html; charset=utf-8", INDEX_HTML),
        ("GET", "/app.js") => Response::static_file("text/javascript; charset=utf-8", APP_JS),
        ("GET", "/app.css") => Response::static_file("text/css; charset=utf-8", APP_CSS),
        ("GET", "/icon.svg") => Response::static_file("image/svg+xml", ICON_SVG),
        (_, path) if path.starts_with("/api/") => api(dashboard, request),
        ("GET", _) => Response::error(404, "not_found"),
        _ => Response::error(405, "method_not_allowed"),
    }
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FieldRequest {
    item_id: String,
    field: SecretField,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemRequest {
    item_id: String,
}

/// The session's vault id if the request carries its token.
fn authorized(dashboard: &Dashboard, request: &Request) -> Result<String, Response> {
    let given = request
        .header("authorization")
        .and_then(|h| h.strip_prefix("Bearer "))
        .unwrap_or("");
    let session = lock(&dashboard.session);
    let Some(session) = session.as_ref() else {
        return Err(Response::error(401, "unauthorized"));
    };
    if !same_bytes(given.as_bytes(), session.token.as_bytes()) {
        return Err(Response::error(401, "unauthorized"));
    }
    // Locked or switched since the link was made: a fresh link is needed.
    if session.epoch != dashboard.core.lock_epoch() {
        return Err(Response::error(401, "expired"));
    }
    Ok(session.vault_id.clone())
}

/// Constant-time comparison (the length is not secret).
fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn api(dashboard: &Dashboard, request: &Request) -> Response {
    let vault_id = match authorized(dashboard, request) {
        Ok(id) => id,
        Err(response) => return response,
    };
    let page = Some(vault_id.as_str());
    let core = &dashboard.core;
    let result = match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/vault") => core.state().page_vault(page).map(|v| {
            let mut folders = v.folders().to_vec();
            folders.sort_by_cached_key(|f| (f.name.to_lowercase(), f.id.clone()));
            json!({
                "name": v.name(),
                "folders": folders,
                "items": Wiped(secrets::list_entries(v)),
            })
        }),
        ("POST", "/api/reveal") => body::<FieldRequest>(request).and_then(|r| {
            core.touch_activity();
            let value = secrets::reveal(core, page, &r.item_id, r.field)?;
            Ok(json!({ "value": value.as_str() }))
        }),
        ("POST", "/api/copy") => body::<FieldRequest>(request).and_then(|r| {
            core.touch_activity();
            secrets::copy_secret_with(core, page, &r.item_id, r.field, |text, epoch| {
                core.copy_to_clipboard_since(text, true, Some(epoch))
            })?;
            Ok(json!(null))
        }),
        ("POST", "/api/totp") => body::<ItemRequest>(request).and_then(|r| {
            let code = secrets::item_totp(core, page, &r.item_id)?;
            Ok(serde_json::to_value(Wiped(code)).unwrap_or(Value::Null))
        }),
        _ => return Response::error(404, "not_found"),
    };
    match result {
        Ok(value) => Response::json(200, &value),
        Err(err) => {
            let code = String::from(err);
            let status = if code.starts_with("locked") { 423 } else { 400 };
            Response::error(status, &code)
        }
    }
}

fn body<T: for<'de> Deserialize<'de>>(request: &Request) -> AppResult<T> {
    if request
        .header("content-type")
        .is_none_or(|t| !t.starts_with("application/json"))
    {
        return Err(AppError::invalid("content-type"));
    }
    serde_json::from_slice(&request.body).map_err(|_| AppError::invalid("body"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> Result<Option<Request>, u16> {
        read_request(&mut BufReader::new(raw.as_bytes()))
    }

    #[test]
    fn requests_are_parsed_with_limits() {
        let r = parse("GET /app.js?x=1 HTTP/1.1\r\nHost: 127.0.0.1:5\r\n\r\n")
            .unwrap()
            .unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str()), ("GET", "/app.js"));
        assert_eq!(r.header("HOST"), Some("127.0.0.1:5"));

        let r = parse(
            "POST /api/reveal HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}",
        )
        .unwrap()
        .unwrap();
        assert_eq!(&r.body[..], b"{}");

        assert!(parse("").unwrap().is_none());
        assert_eq!(parse("garbage\r\n\r\n").err(), Some(400));
        let big = format!(
            "GET / HTTP/1.1\r\nX: {}\r\n\r\n",
            "a".repeat(MAX_HEAD_BYTES)
        );
        assert_eq!(parse(&big).err(), Some(431));
        let long_body = format!(
            "POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_BYTES + 1
        );
        assert_eq!(parse(&long_body).err(), Some(413));
        assert_eq!(
            parse("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n").err(),
            Some(400)
        );
    }

    /// One request over a real socket: (status, body).
    fn http(port: u16, raw: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(raw.as_bytes()).unwrap();
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        let status = out[9..12].parse().unwrap();
        let body = out
            .split_once("\r\n\r\n")
            .map(|(_, b)| b.to_owned())
            .unwrap_or_default();
        (status, body)
    }

    #[test]
    fn serves_the_vault_only_with_the_token_and_until_the_lock() {
        use keystead_core::model::{ItemType, VaultItem};
        use keystead_core::settings::Settings;

        let dir = tempfile::tempdir().unwrap();
        let core =
            crate::state::test_support::core_with_open_vault(dir.path(), Settings::default());
        let id = core
            .mutate(|v| {
                let mut item = VaultItem::new(ItemType::Login, "Forum");
                if let Some(l) = item.login.as_mut() {
                    l.username = "max".into();
                    l.password = "hunter2-secret".into();
                }
                v.save_item(item).map(|i| i.id)
            })
            .unwrap();
        let d = start(Arc::clone(&core)).unwrap();
        *lock(&d.session) = Some(Session {
            token: Zeroizing::new("tok".into()),
            epoch: core.lock_epoch(),
            vault_id: core.read(|v| v.id().to_owned()).unwrap(),
        });
        let port = d.port;
        let host = format!("Host: 127.0.0.1:{port}");
        let get = |path: &str, extra: &str| {
            http(
                port,
                &format!("GET {path} HTTP/1.1\r\n{host}\r\n{extra}\r\n"),
            )
        };
        let auth = "Authorization: Bearer tok\r\n";

        // The page itself needs no token; the API does.
        let (status, body) = get("/", "");
        assert_eq!(status, 200);
        assert!(body.contains("/app.js"));
        assert_eq!(get("/api/vault", "").0, 401);
        assert_eq!(get("/api/vault", "Authorization: Bearer tok2\r\n").0, 401);
        // Another host name (DNS rebinding) or another origin.
        let (status, _) = http(
            port,
            &format!("GET /api/vault HTTP/1.1\r\nHost: evil.example:{port}\r\n{auth}\r\n"),
        );
        assert_eq!(status, 421);
        assert_eq!(
            get(
                "/api/vault",
                &format!("{auth}Origin: https://evil.example\r\n")
            )
            .0,
            403
        );

        // The list: names, no secrets.
        let (status, body) = get("/api/vault", auth);
        assert_eq!(status, 200);
        assert!(
            body.contains("Forum") && body.contains("\"name\":\"Test\""),
            "{body}"
        );
        assert!(!body.contains("hunter2-secret"));

        // A secret on request (JSON only).
        let reveal = format!(r#"{{"itemId":"{id}","field":"password"}}"#);
        let post = |path: &str, content_type: &str, body: &str| {
            http(
                port,
                &format!(
                    "POST {path} HTTP/1.1\r\n{host}\r\n{auth}Content-Type: {content_type}\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                ),
            )
        };
        let (status, body) = post("/api/reveal", "application/json", &reveal);
        assert_eq!(
            (status, body.as_str()),
            (200, r#"{"value":"hunter2-secret"}"#)
        );
        assert_eq!(
            post("/api/reveal", "text/plain", &reveal).0,
            400,
            "a form post from another page"
        );
        let (status, body) = post(
            "/api/reveal",
            "application/json",
            r#"{"itemId":"nope","field":"password"}"#,
        );
        assert_eq!(status, 400);
        assert!(body.contains("not_found"), "{body}");

        // After a lock the link is dead – also once the vault is open again.
        core.lock(None);
        let (status, body) = get("/api/vault", auth);
        assert_eq!(status, 401);
        assert!(body.contains("expired"), "{body}");
    }

    #[test]
    fn tokens_compare_in_full() {
        assert!(same_bytes(b"abc", b"abc"));
        assert!(!same_bytes(b"abc", b"abd"));
        assert!(!same_bytes(b"abc", b"ab"));
        assert!(!same_bytes(b"", b"a"));
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_eq!(a.len(), 43, "256 bits, base64url");
        assert_ne!(a.as_str(), b.as_str());
    }
}
