//! `dossier://` (on Windows `http://dossier.localhost/`): decrypted files for the web view,
//! straight from memory. Paths: `/doc/<id>/file`, `/doc/<id>/thumb`, `/doc/<id>/view`,
//! `/cand/<id>/thumb`. Nothing is served while the vault is locked.

use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, UriSchemeContext, UriSchemeResponder};

use crate::AppState;

/// The app's own pages may `fetch` these bytes (PDF editor, docx preview); no other origin may.
/// `img` tags need no CORS header at all.
fn app_origin(origin: Option<&str>) -> Option<&str> {
    const APP: &[&str] = &["http://tauri.localhost", "https://tauri.localhost", "tauri://localhost"];
    // `pnpm dev:app` serves the UI from Vite (`devUrl` in tauri.conf.json): debug builds only.
    const DEV: &[&str] = if cfg!(debug_assertions) { &["http://localhost:1440"] } else { &[] };
    origin.filter(|o| APP.contains(o) || DEV.contains(o))
}

fn reply(status: StatusCode, mime: &str, origin: Option<&str>, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut r = Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Cache-Control", "no-store")
        .header("Vary", "Origin")
        .header("X-Content-Type-Options", "nosniff");
    if let Some(o) = app_origin(origin) {
        r = r.header("Access-Control-Allow-Origin", o);
    }
    r.body(body).unwrap_or_default()
}

fn fonts_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into())).join("Fonts")
}

pub fn handle<R: tauri::Runtime>(ctx: UriSchemeContext<'_, R>, req: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let path = req.uri().path().to_string();
    let origin = req.headers().get("origin").and_then(|v| v.to_str().ok()).map(String::from);
    let reply = move |status, mime: &str, body| reply(status, mime, origin.as_deref(), body);
    std::thread::spawn(move || {
        let st = app.state::<AppState>();
        let vault = st.session.read().ok().and_then(|s| s.as_ref().map(|s| s.vault.clone()));
        let Some(v) = vault else {
            responder.respond(reply(StatusCode::LOCKED, "text/plain", b"locked".to_vec()));
            return;
        };
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let result = match parts.as_slice() {
            ["doc", id, what] => dossier_core::docs::blob_names(&v, id).and_then(|(blob, thumb, view, mime)| {
                let (name, mime) = match *what {
                    "file" => (Some(blob), mime),
                    "thumb" => (thumb, "image/jpeg".into()),
                    "view" => (view.or(Some(blob)), "image/jpeg".into()),
                    _ => (None, String::new()),
                };
                let name = name.ok_or_else(|| dossier_core::Error::NotFound(path.clone()))?;
                Ok((v.blobs.get(&name)?.to_vec(), mime))
            }),
            ["doc", id, "v", ver] => ver
                .parse::<i64>()
                .map_err(|_| dossier_core::Error::NotFound(path.clone()))
                .and_then(|ver| dossier_core::files::version_blob(&v, id, ver))
                .and_then(|b| Ok((v.blobs.get(&b)?.to_vec(), "application/octet-stream".to_string()))),
            // A Windows font that covers Thai and Latin, for text the PDF editor writes.
            ["font", "thai"] => std::fs::read(fonts_dir().join("LeelawUI.ttf"))
                .or_else(|_| std::fs::read(fonts_dir().join("tahoma.ttf")))
                .map(|b| (b, "font/ttf".to_string()))
                .map_err(dossier_core::Error::Io),
            ["cand", id, "thumb"] => dossier_core::inbox::thumb_name(&v, id).and_then(|n| {
                let n = n.ok_or_else(|| dossier_core::Error::NotFound(path.clone()))?;
                Ok((v.blobs.get(&n)?.to_vec(), "image/jpeg".to_string()))
            }),
            // An Inbox file is not in the vault yet: read the original where it lies.
            ["cand", id, "file"] => dossier_core::inbox::get(&v, id).and_then(|(c, _)| Ok((std::fs::read(&c.path)?, dossier_core::extract::mime_of(&c.ext).to_string()))),
            _ => Err(dossier_core::Error::NotFound(path.clone())),
        };
        responder.respond(match result {
            Ok((bytes, mime)) => reply(StatusCode::OK, &mime, bytes),
            Err(_) => reply(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec()),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_may_read_across_origins() {
        let acao = |o: Option<&str>| reply(StatusCode::OK, "image/jpeg", o, vec![]).headers().get("Access-Control-Allow-Origin").map(|v| v.to_str().unwrap().to_string());
        assert_eq!(acao(Some("http://tauri.localhost")).as_deref(), Some("http://tauri.localhost"));
        assert_eq!(acao(Some("http://localhost:1440")).as_deref(), cfg!(debug_assertions).then_some("http://localhost:1440"));
        for bad in [None, Some("null"), Some("http://evil.com"), Some("http://tauri.localhost.evil.com"), Some("http://localhost:1441")] {
            assert_eq!(acao(bad), None, "{bad:?}");
        }
    }
}
