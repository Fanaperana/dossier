//! The AI client must talk only to the loopback address it was given: no proxy from the
//! environment (HTTP_PROXY / ALL_PROXY) and no redirects (tested in `ai.rs`). Its own test binary, because it sets
//! process environment variables.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use dossier_core::ai::{Ai, AiConfig};

/// A loopback HTTP server that answers every request with `reply` and counts the requests.
fn server(reply: String) -> (u16, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            h.fetch_add(1, Ordering::SeqCst);
            // Read the whole request (headers, then Content-Length bytes) before answering: closing
            // a socket with unread data makes Windows reset the connection, which the client reports
            // as "not running".
            let mut req = Vec::new();
            let mut buf = [0u8; 8192];
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req);
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text[..end]
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                        .unwrap_or(0);
                    if req.len() >= end + 4 + len {
                        break;
                    }
                }
            }
            let _ = s.write_all(reply.as_bytes());
            let _ = s.flush();
        }
    });
    (port, hits)
}

fn ok_json(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

#[test]
fn ai_ignores_proxy_env() {
    let embed = r#"{"embeddings":[[0.5,0.25]]}"#;
    let (proxy, proxy_hits) = server(ok_json(embed));
    // Point every proxy variable at the fake proxy, and clear the exclusions.
    let p = format!("http://127.0.0.1:{proxy}");
    // SAFETY: this test binary has a single test, so no other thread reads the environment.
    unsafe {
        for k in ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
            std::env::set_var(k, &p);
        }
        std::env::remove_var("NO_PROXY");
        std::env::remove_var("no_proxy");
    }

    // Direct to the configured address, never through the proxy.
    let (ollama, ollama_hits) = server(ok_json(embed));
    let ai = Ai::new(AiConfig { url: format!("http://127.0.0.1:{ollama}"), backend: Some("ollama".into()), ..Default::default() }).unwrap();
    let v = ai.embed("passport", true);
    assert_eq!(proxy_hits.load(Ordering::SeqCst), 0, "the AI request went through HTTP_PROXY");
    assert_eq!(ollama_hits.load(Ordering::SeqCst), 1);
    assert_eq!(v.unwrap(), vec![0.5, 0.25]);

}
