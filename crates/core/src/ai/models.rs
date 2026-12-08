//! The model registry and model files of the built-in AI.
//!
//! Models live in the app's local data folder (`models/`), never inside a vault. Every file is
//! pinned in `models.json` (repository, commit, size, SHA-256). Downloads go to huggingface.co
//! only (and its own download hosts it redirects to), only when the user starts one; they
//! resume after an interruption and are checked by size and SHA-256 before use. A model file
//! the user already has can be imported (copied and checked) or linked (checked and used where
//! it is, for large files on another drive).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::error::{Error, Result};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelFile {
    /// `model`, `mmproj` (vision projector) or `tokenizer`.
    pub kind: String,
    pub repo: String,
    pub revision: String,
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    /// `vision`, `brain`, `embed`.
    pub roles: Vec<String>,
    pub license: String,
    pub min_ram_gb: f32,
    pub min_vram_gb: f32,
    pub n_ctx: u32,
    #[serde(default)]
    pub cpu_moe: Option<u32>,
    /// Vision models: the most tokens one image may become (memory and time per image).
    #[serde(default)]
    pub image_max_tokens: Option<u32>,
    pub notes: String,
    pub files: Vec<ModelFile>,
}

impl ModelEntry {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    pub fn file(&self, kind: &str) -> Option<&ModelFile> {
        self.files.iter().find(|f| f.kind == kind)
    }
}

#[derive(Deserialize)]
struct Registry {
    models: Vec<ModelEntry>,
}

pub fn registry() -> &'static [ModelEntry] {
    static R: OnceLock<Vec<ModelEntry>> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str::<Registry>(include_str!("models.json")).map(|r| r.models).unwrap_or_default())
}

pub fn get(id: &str) -> Option<&'static ModelEntry> {
    registry().iter().find(|m| m.id == id)
}

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Set the models folder (the app's local data folder + `models`). Without it:
/// `DOSSIER_MODELS_DIR`, else `<local data>/io.sparsecore.dossier/models` (the same folder the app uses).
pub fn set_dir(dir: PathBuf) {
    if let Ok(mut d) = DIR.lock() {
        *d = Some(dir);
    }
}

pub fn dir() -> PathBuf {
    if let Some(d) = DIR.lock().ok().and_then(|d| d.clone()) {
        return d;
    }
    if let Some(d) = std::env::var_os("DOSSIER_MODELS_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("io.sparsecore.dossier").join("models")
}

fn links_path() -> PathBuf {
    dir().join("links.json")
}

/// Linked files: `<model id>/<kind>` -> a checked file elsewhere on this PC.
fn links() -> BTreeMap<String, PathBuf> {
    std::fs::read_to_string(links_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_links(l: &BTreeMap<String, PathBuf>) -> Result<()> {
    std::fs::create_dir_all(dir())?;
    std::fs::write(links_path(), serde_json::to_string_pretty(l)?)?;
    Ok(())
}

fn own_path(m: &ModelEntry, f: &ModelFile) -> PathBuf {
    dir().join(&m.id).join(&f.path)
}

/// Where a model file is, if it is installed (downloaded, imported or linked) with the right size.
pub fn file_path(m: &ModelEntry, kind: &str) -> Option<PathBuf> {
    let f = m.file(kind)?;
    let ok = |p: &Path| std::fs::metadata(p).is_ok_and(|md| md.len() == f.size);
    let own = own_path(m, f);
    if ok(&own) {
        return Some(own);
    }
    links().get(&format!("{}/{}", m.id, f.kind)).filter(|p| ok(p)).cloned()
}

pub fn installed(m: &ModelEntry) -> bool {
    m.files.iter().all(|f| file_path(m, &f.kind).is_some())
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub roles: Vec<String>,
    pub license: String,
    pub notes: String,
    pub size: u64,
    pub min_ram_gb: f32,
    pub min_vram_gb: f32,
    pub installed: bool,
    /// Bytes already on disk (finished files and partial downloads).
    pub have: u64,
    /// Some files are used where they are (linked), not copied.
    pub linked: bool,
}

pub fn list() -> Vec<ModelInfo> {
    let links = links();
    registry()
        .iter()
        .map(|m| {
            let have = m
                .files
                .iter()
                .map(|f| match file_path(m, &f.kind) {
                    Some(_) => f.size,
                    None => std::fs::metadata(part_path(&own_path(m, f))).map(|md| md.len()).unwrap_or(0),
                })
                .sum();
            ModelInfo {
                id: m.id.clone(),
                name: m.name.clone(),
                roles: m.roles.clone(),
                license: m.license.clone(),
                notes: m.notes.clone(),
                size: m.size(),
                min_ram_gb: m.min_ram_gb,
                min_vram_gb: m.min_vram_gb,
                installed: installed(m),
                have,
                linked: m.files.iter().any(|f| links.contains_key(&format!("{}/{}", m.id, f.kind)) && !own_path(m, f).exists()),
            }
        })
        .collect()
}

fn part_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(".part");
    PathBuf::from(s)
}

/// SHA-256 of a file, hex.
pub fn sha256_file(p: &Path, cancel: &AtomicBool) -> Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 4 << 20];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Invalid("cancelled".into()));
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Hosts a model download may be served from: Hugging Face and its own download hosts.
pub fn allowed_host(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // No user info or port tricks: the host is everything up to the first slash.
    if host.contains('@') || host.contains(':') {
        return false;
    }
    let host = host.to_ascii_lowercase();
    host == "huggingface.co" || host.ends_with(".huggingface.co") || host.ends_with(".hf.co")
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        // Redirects are followed by hand, so each hop's host can be checked.
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent("dossier-model-download")
        .build()
        .into()
}

/// Download progress of one model: bytes on disk and the total.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

/// Download every missing file of a model. Resumes partial files; checks size and SHA-256.
pub fn download(id: &str, cancel: &AtomicBool, progress: Progress) -> Result<()> {
    let m = get(id).ok_or_else(|| Error::NotFound(format!("model {id}")))?;
    let total = m.size();
    let mut before = 0u64;
    for f in &m.files {
        if file_path(m, &f.kind).is_some() {
            before += f.size;
            progress(before, total);
            continue;
        }
        let url = format!("https://huggingface.co/{}/resolve/{}/{}", f.repo, f.revision, f.path);
        let dest = own_path(m, f);
        let base = before;
        download_file(&url, &dest, f, cancel, &mut |n| progress(base + n, total))?;
        before += f.size;
    }
    progress(total, total);
    Ok(())
}

fn download_file(url: &str, dest: &Path, f: &ModelFile, cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<()> {
    let fail = |e: String| Error::Invalid(format!("download of {} failed: {e}", f.path));
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = part_path(dest);
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > f.size {
        std::fs::remove_file(&part)?;
        have = 0;
    }
    let agent = agent();
    let mut tries = 0;
    while have < f.size {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Invalid("download cancelled".into()));
        }
        // Follow redirects by hand: every hop must stay on an allowed host.
        let mut target = url.to_string();
        let mut resp = None;
        for _ in 0..6 {
            if !allowed_host(&target) {
                return Err(fail(format!("refused to download from {}", target.split('/').take(3).collect::<Vec<_>>().join("/"))));
            }
            let mut req = agent.get(&target);
            if have > 0 {
                req = req.header("Range", &format!("bytes={have}-"));
            }
            let r = req.call().map_err(|e| fail(e.to_string()))?;
            let status = r.status().as_u16();
            if (300..400).contains(&status) {
                let loc = r.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| fail("redirect without a location".into()))?;
                target = if loc.starts_with('/') { format!("https://{}{loc}", target.trim_start_matches("https://").split('/').next().unwrap_or_default()) } else { loc.to_string() };
                continue;
            }
            resp = Some(r);
            break;
        }
        let Some(mut resp) = resp else { return Err(fail("too many redirects".into())) };
        let status = resp.status().as_u16();
        if status == 416 && have > 0 {
            // The server has no more bytes: the part file is complete or wrong; the check decides.
            break;
        }
        if status != 200 && status != 206 {
            return Err(fail(format!("the server answered {status}")));
        }
        if status == 200 && have > 0 {
            // No range support: start over.
            have = 0;
        }
        let mut out = std::fs::OpenOptions::new().create(true).write(true).append(have > 0).truncate(have == 0).open(&part)?;
        let mut body = resp.body_mut().with_config().limit(f.size + 1).reader();
        let mut buf = vec![0u8; 1 << 20];
        let r: std::io::Result<()> = (|| {
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return Ok(());
                }
                let n = body.read(&mut buf)?;
                if n == 0 {
                    return Ok(());
                }
                out.write_all(&buf[..n])?;
                have += n as u64;
                progress(have);
            }
        })();
        out.flush()?;
        drop(out);
        if let Err(e) = r {
            tries += 1;
            if tries > 5 {
                return Err(fail(e.to_string()));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Invalid("download cancelled".into()));
    }
    verify_into_place(&part, dest, f, cancel)
}

/// Check a finished file and move it into place; a file that fails the check is removed.
fn verify_into_place(part: &Path, dest: &Path, f: &ModelFile, cancel: &AtomicBool) -> Result<()> {
    let size = std::fs::metadata(part)?.len();
    if size != f.size {
        let _ = std::fs::remove_file(part);
        return Err(Error::Invalid(format!("{} has {size} bytes, expected {}: removed, try again", f.path, f.size)));
    }
    let sha = sha256_file(part, cancel)?;
    if sha != f.sha256 {
        let _ = std::fs::remove_file(part);
        return Err(Error::Invalid(format!("{} failed its SHA-256 check: removed, try again", f.path)));
    }
    std::fs::rename(part, dest)?;
    Ok(())
}

/// Which registry file is this? Matched by size, then SHA-256.
fn identify(p: &Path, cancel: &AtomicBool) -> Result<(&'static ModelEntry, &'static ModelFile)> {
    let size = std::fs::metadata(p)?.len();
    let candidates: Vec<(&ModelEntry, &ModelFile)> = registry().iter().flat_map(|m| m.files.iter().map(move |f| (m, f))).filter(|(_, f)| f.size == size).collect();
    if candidates.is_empty() {
        return Err(Error::Invalid("this file is not one of the models Dossier knows (its size matches none)".into()));
    }
    let sha = sha256_file(p, cancel)?;
    candidates.into_iter().find(|(_, f)| f.sha256 == sha).ok_or_else(|| Error::Invalid("this file is not one of the models Dossier knows (its SHA-256 matches none)".into()))
}

/// Import a model file the user has: copied into the models folder after its check.
/// Returns the model id.
pub fn import(p: &Path, cancel: &AtomicBool) -> Result<String> {
    let (m, f) = identify(p, cancel)?;
    let dest = own_path(m, f);
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = part_path(&dest);
    std::fs::copy(p, &part)?;
    verify_into_place(&part, &dest, f, cancel)?;
    Ok(m.id.clone())
}

/// Use a model file where it is (checked first), e.g. a 22 GB file on another drive.
/// Returns the model id.
pub fn link(p: &Path, cancel: &AtomicBool) -> Result<String> {
    let (m, f) = identify(p, cancel)?;
    let abs = std::fs::canonicalize(p)?;
    let abs = PathBuf::from(abs.display().to_string().trim_start_matches(r"\\?\"));
    let mut l = links();
    l.insert(format!("{}/{}", m.id, f.kind), abs);
    save_links(&l)?;
    Ok(m.id.clone())
}

/// Remove a model: its downloaded files and partial downloads are deleted; linked files are
/// only forgotten (they belong to the user).
pub fn delete(id: &str) -> Result<()> {
    let m = get(id).ok_or_else(|| Error::NotFound(format!("model {id}")))?;
    for f in &m.files {
        let p = own_path(m, f);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(part_path(&p));
    }
    let _ = std::fs::remove_dir(dir().join(&m.id));
    let mut l = links();
    let before = l.len();
    l.retain(|k, _| !k.starts_with(&format!("{id}/")));
    if l.len() != before {
        save_links(&l)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_is_complete_and_pinned() {
        let r = registry();
        assert!(r.len() >= 3);
        for m in r {
            assert!(!m.files.is_empty() && !m.roles.is_empty(), "{}", m.id);
            for f in &m.files {
                assert_eq!(f.revision.len(), 40, "{} {}: pin a full commit", m.id, f.path);
                assert_eq!(f.sha256.len(), 64, "{} {}", m.id, f.path);
                assert!(f.size > 0);
            }
        }
        for role in ["vision", "brain", "embed"] {
            assert!(r.iter().any(|m| m.roles.iter().any(|x| x == role)), "no {role} model");
        }
        let vl = get("qwen3-vl-8b-instruct").unwrap();
        assert!(vl.file("model").is_some() && vl.file("mmproj").is_some());
        let e = get("qwen3-embedding-0.6b").unwrap();
        assert!(e.file("tokenizer").is_some());
    }

    #[test]
    fn downloads_only_go_to_hugging_face() {
        assert!(allowed_host("https://huggingface.co/Qwen/x/resolve/abc/f.gguf"));
        assert!(allowed_host("https://cdn-lfs.huggingface.co/repos/x"));
        assert!(allowed_host("https://cas-bridge.xethub.hf.co/xet-bridge-us/x"));
        assert!(!allowed_host("http://huggingface.co/x"));
        assert!(!allowed_host("https://huggingface.co.evil.com/x"));
        assert!(!allowed_host("https://evil.com/huggingface.co"));
        assert!(!allowed_host("https://huggingface.co@evil.com/x"));
        assert!(!allowed_host("https://evilhf.co/x"));
        assert!(!allowed_host("https://huggingface.co:8443/x"));
    }

    #[test]
    fn a_file_that_fails_its_check_is_removed_and_a_good_one_is_used() {
        let tmp = tempfile::tempdir().unwrap();
        let data = b"not really a model".to_vec();
        let f = ModelFile { kind: "model".into(), repo: "x/y".into(), revision: "0".repeat(40), path: "m.gguf".into(), size: data.len() as u64, sha256: hex::encode(sha2::Sha256::digest(&data)) };
        let no = AtomicBool::new(false);
        let (part, dest) = (tmp.path().join("m.gguf.part"), tmp.path().join("m.gguf"));
        std::fs::write(&part, b"not really a modeL").unwrap();
        assert!(verify_into_place(&part, &dest, &f, &no).is_err());
        assert!(!part.exists() && !dest.exists());
        std::fs::write(&part, &data).unwrap();
        verify_into_place(&part, &dest, &f, &no).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), data);
        // A file of another size is refused before any hashing.
        std::fs::write(&part, b"short").unwrap();
        assert!(verify_into_place(&part, &dest.with_extension("2"), &f, &no).unwrap_err().to_string().contains("expected"));
    }

    #[test]
    fn unknown_files_are_not_imported() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("random.gguf");
        std::fs::write(&p, b"GGUF but not a known model").unwrap();
        assert!(identify(&p, &AtomicBool::new(false)).is_err());
    }
}
