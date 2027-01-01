//! Loopback HTTP/1.1 client for the process-isolated Agent `YoriBrowser`
//! helper's DevTools discovery endpoints (`/json/version`, `/json/list`).
//!
//! Handles Chromium's persistent HTTP/1.1 keep-alive connections cleanly by
//! reading exact `Content-Length` (or chunked) bodies with a bounded timeout.

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use yori_client::cdp_ws::read_http_headers;
use yori_client::{BrowserReply, Client};

/// Parameters for one loopback DevTools HTTP request (`/json/version`, `/json/list`).
pub(super) struct HttpSpec {
    pub(super) call_id: u64,
    pub(super) port: u16,
    pub(super) path: String,
    pub(super) open_url: Option<String>,
}

/// Parameters to finish an intercepted `Target.createTarget` JSON-RPC request.
pub(super) struct TargetCreatedSpec {
    pub(super) cdp_id: u64,
    pub(super) req_id: u64,
    pub(super) port: u16,
    pub(super) before_ids: Vec<String>,
}

/// Fetch one DevTools HTTP endpoint (`/json/version`, `/json/list`, etc.) from
/// `127.0.0.1:<port>` and send the answer back to `call_id`.
pub(super) fn http_get(client: Option<Arc<Client>>, spec: HttpSpec, tasks: &mut Vec<tokio::task::JoinHandle<()>>) {
    let Some(client) = client else { return };
    tasks.push(tokio::spawn(async move {
        let reply = match spec.open_url {
            Some(url) => wait_for_cdp_ready(spec.port, url).await,
            None => fetch_json_reply(spec.port, &spec.path).await,
        };
        super::app_bridge::send_browser_reply(&client, spec.call_id, reply).await;
    }));
}

/// Poll `/json/list` on `port` for a newly created OSR page target and send the
/// `Target.createTarget` JSON-RPC result on `cdp_id`.
pub(super) fn finish_target_created(
    client: Option<Arc<Client>>,
    spec: TargetCreatedSpec,
    tasks: &mut Vec<tokio::task::JoinHandle<()>>,
) {
    let Some(client) = client else { return };
    tasks.push(tokio::spawn(async move {
        let target_id = poll_new_target_id(spec.port, &spec.before_ids).await;
        let msg = match target_id {
            Some(tid) => json!({ "id": spec.req_id, "result": { "targetId": tid } }).to_string(),
            None => json!({
                "id": spec.req_id,
                "error": { "code": -32000, "message": "timed out creating Yori browser pane" }
            })
            .to_string(),
        };
        let _ = client.send_browser_cdp_frame(spec.cdp_id, msg).await;
    }));
}

/// List currently open `"type": "page"` target IDs on `127.0.0.1:<port>`.
pub(super) async fn current_target_ids(port: u16) -> Vec<String> {
    let Ok((200, _, body)) = loopback_http_get(port, "/json/list").await else { return Vec::new() };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&body) else { return Vec::new() };
    items
        .into_iter()
        .filter(|v| v.get("type").and_then(Value::as_str) == Some("page"))
        .filter_map(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
        .collect()
}

async fn wait_for_cdp_ready(port: u16, url: String) -> BrowserReply {
    for _ in 0..600 {
        if let Ok((200, _, body)) = loopback_http_get(port, "/json/version").await
            && body.contains("webSocketDebuggerUrl")
        {
            for _ in 0..120 {
                if !current_target_ids(port).await.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            let ws_path = extract_ws_path(&body);
            return BrowserReply {
                ok: true,
                result_json: json!({ "cdp_port": port, "ws_path": ws_path, "url": url }).to_string(),
                error: String::new(),
            };
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    BrowserReply {
        ok: false,
        result_json: String::new(),
        error: "isolated Agent browser DevTools port did not become ready".into(),
    }
}

fn extract_ws_path(version_json: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(version_json) else { return String::new() };
    let Some(ws) = v.get("webSocketDebuggerUrl").and_then(Value::as_str) else { return String::new() };
    url::Url::parse(ws).ok().map(|u| u.path().to_string()).unwrap_or_default()
}

async fn fetch_json_reply(port: u16, path: &str) -> BrowserReply {
    match loopback_http_get(port, path).await {
        Ok((status, content_type, body)) => BrowserReply {
            ok: true,
            result_json: json!({ "status": status, "content_type": content_type, "body": body }).to_string(),
            error: String::new(),
        },
        Err(why) => BrowserReply { ok: false, result_json: String::new(), error: format!("CDP HTTP {path}: {why}") },
    }
}

async fn poll_new_target_id(port: u16, before_ids: &[String]) -> Option<String> {
    for _ in 0..120 {
        let now = current_target_ids(port).await;
        if let Some(fresh) = now.into_iter().find(|id| !before_ids.contains(id)) {
            return Some(fresh);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    None
}

async fn loopback_http_get(port: u16, path: &str) -> std::io::Result<(u16, String, String)> {
    tokio::time::timeout(Duration::from_secs(3), loopback_http_get_inner(port, path))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "CDP HTTP request timed out"))?
}

async fn loopback_http_get_inner(port: u16, path: &str) -> std::io::Result<(u16, String, String)> {
    let safe_path = if crate::model::browser::agent::is_safe_cdp_path(path) { path } else { "/json/version" };
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let _ = stream.set_nodelay(true);
    let req = format!("GET {safe_path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await?;
    stream.flush().await?;

    let raw_hdr = read_http_headers(&mut stream).await?;
    let status = raw_hdr
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(502);
    let content_type = header_val(&raw_hdr, "content-type").unwrap_or_else(|| "application/json; charset=UTF-8".into());
    // Chromium's DevTools HTTP server keeps HTTP/1.1 connections open even when
    // `Connection: close` is sent, so read exact `Content-Length` bytes instead of EOF.
    let body = read_http_body(&mut stream, &raw_hdr).await?;
    Ok((status, content_type, String::from_utf8_lossy(&body).into_owned()))
}

async fn read_http_body(stream: &mut TcpStream, raw_hdr: &str) -> std::io::Result<Vec<u8>> {
    if let Some(len) = header_val(raw_hdr, "content-length").and_then(|v| v.parse::<usize>().ok()) {
        let mut buf = vec![0u8; len.min(8 * 1024 * 1024)];
        stream.read_exact(&mut buf).await?;
        return Ok(buf);
    }
    if header_val(raw_hdr, "transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        return read_chunked_body(stream).await;
    }
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;
    Ok(buf)
}

async fn read_chunked_body(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line = read_crlf_line(stream).await?;
        let hex = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(hex, 16)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "bad chunk size"))?;
        if size == 0 {
            let _ = read_crlf_line(stream).await;
            return Ok(out);
        }
        let start = out.len();
        out.resize(start + size, 0);
        stream.read_exact(&mut out[start..]).await?;
        let mut crlf = [0u8; 2];
        stream.read_exact(&mut crlf).await?;
    }
}

async fn read_crlf_line(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut line = Vec::new();
    let mut b = [0u8; 1];
    while !line.ends_with(b"\r\n") {
        stream.read_exact(&mut b).await?;
        line.push(b[0]);
        if line.len() > 256 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "chunk header too long"));
        }
    }
    line.truncate(line.len().saturating_sub(2));
    Ok(String::from_utf8_lossy(&line).into_owned())
}

fn header_val(raw_hdr: &str, name_lower: &str) -> Option<String> {
    raw_hdr.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name_lower).then(|| v.trim().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn loopback_http_get_does_not_hang_on_keep_alive_devtools_server() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let _ = read_http_headers(&mut sock).await.unwrap();
            let body = r#"{"webSocketDebuggerUrl":"ws://127.0.0.1:9222/devtools/browser/abc"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n{body}",
                body.len()
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.flush().await.unwrap();
            // Intentionally keep the socket open like Chromium's DevTools HTTP server.
            tokio::time::sleep(Duration::from_secs(10)).await;
        });

        let (status, _, body) = loopback_http_get(port, "/json/version").await.unwrap();
        assert_eq!(status, 200);
        assert_eq!(extract_ws_path(&body), "/devtools/browser/abc");
        srv.abort();
    }
}
