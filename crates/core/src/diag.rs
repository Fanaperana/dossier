//! Local diagnostics: a small in-memory ring buffer of recent error messages, scrubbed of
//! anything personal, for Settings → About → "Copy diagnostics". Nothing here is written to
//! disk or sent anywhere; the buffer is gone when the app ends.

use std::collections::VecDeque;
use std::sync::Mutex;

/// How many recent errors are kept.
pub const CAPACITY: usize = 30;
/// Longest message kept (in characters), after scrubbing.
const MAX_CHARS: usize = 240;

#[derive(Clone, Debug, serde::Serialize, PartialEq)]
pub struct ErrorEntry {
    /// RFC 3339, UTC.
    pub at: String,
    /// Where it was seen: `command`, `worker`, `read`, `ai`.
    pub source: String,
    /// The scrubbed message.
    pub message: String,
    /// How many times in a row the same message came.
    pub repeats: u32,
}

static ERRORS: Mutex<VecDeque<ErrorEntry>> = Mutex::new(VecDeque::new());

/// Keep an error message (scrubbed). The same message twice in a row counts up instead of
/// filling the buffer.
pub fn record(source: &str, message: &str) {
    if let Ok(mut q) = ERRORS.lock() {
        push(&mut q, source, message);
    }
}

fn push(q: &mut VecDeque<ErrorEntry>, source: &str, message: &str) {
    let message = scrub(message);
    if message.is_empty() {
        return;
    }
    if let Some(last) = q.back_mut()
        && last.source == source
        && last.message == message
    {
        last.repeats += 1;
        last.at = crate::now();
        return;
    }
    if q.len() == CAPACITY {
        q.pop_front();
    }
    q.push_back(ErrorEntry { at: crate::now(), source: source.into(), message, repeats: 1 });
}

/// The kept errors, oldest first.
pub fn recent() -> Vec<ErrorEntry> {
    ERRORS.lock().map(|q| q.iter().cloned().collect()).unwrap_or_default()
}

/// The vault part of the diagnostics: format versions and counts only (no names, titles,
/// paths or text).
pub fn vault_lines(v: &crate::Vault) -> crate::Result<Vec<String>> {
    let kf_format = crate::keyfile::KeyFile::load(v.dir()).map(|k| k.format).unwrap_or(0);
    let conn = v.conn()?;
    let n = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(-1);
    let schema = crate::db::schema_version(&conn)?;
    Ok(vec![
        format!("Vault format: vault.json {kf_format} (this app: {}), index schema {schema} (this app: {})", crate::keyfile::FORMAT, crate::db::SCHEMA_VERSION),
        format!(
            "Counts: documents {}, file versions {}, pages {}, links {}, tags {}, packs {} ({} own), access tokens {} ({} active), sources {}",
            n("SELECT count(*) FROM documents"),
            n("SELECT count(*) FROM doc_versions"),
            n("SELECT count(*) FROM pages"),
            n("SELECT count(*) FROM links"),
            n("SELECT count(*) FROM tags"),
            n("SELECT count(*) FROM packs"),
            n("SELECT count(*) FROM packs WHERE builtin = 0"),
            n("SELECT count(*) FROM tokens"),
            n("SELECT count(*) FROM tokens WHERE revoked = 0"),
            n("SELECT count(*) FROM sources"),
        ),
        format!(
            "Inbox: queued {}, waiting {}, errors {}, not documents {}, ignored {}, imported {}",
            n("SELECT count(*) FROM candidates WHERE state = 'queued'"),
            n("SELECT count(*) FROM candidates WHERE state = 'pending'"),
            n("SELECT count(*) FROM candidates WHERE state = 'error'"),
            n("SELECT count(*) FROM candidates WHERE state = 'not_doc'"),
            n("SELECT count(*) FROM candidates WHERE state = 'ignored'"),
            n("SELECT count(*) FROM candidates WHERE state = 'imported'"),
        ),
        format!(
            "AI state of documents: done {}, pending {}, failed {}, without embedding {}",
            n("SELECT count(*) FROM documents WHERE ai_state = 'done'"),
            n("SELECT count(*) FROM documents WHERE ai_state = 'pending'"),
            n("SELECT count(*) FROM documents WHERE ai_state = 'failed'"),
            n("SELECT count(*) FROM documents WHERE embedding IS NULL"),
        ),
    ])
}

/// The kept errors as lines, oldest first.
pub fn error_lines() -> Vec<String> {
    recent().into_iter().map(|e| format!("{} [{}] {}{}", e.at, e.source, e.message, if e.repeats > 1 { format!(" (x{})", e.repeats) } else { String::new() })).collect()
}

/// Remove what could identify a person or a document from an error message:
/// - file paths (Windows, UNC, Unix, `~`) become `[path]` plus the file's extension, so a
///   user name in `C:\Users\…` or a file name never shows;
/// - quoted text (`'…'`, `"…"`, `` `…` ``) becomes `[text]` (it can be a title or a field value);
/// - delegation tokens (`dsk_…`), e-mail addresses, URLs with user info or a query, long hex,
///   base32 or base64 runs (keys, hashes, recovery keys) and every run of 4 or more digits
///   (document numbers, dates of birth, account numbers) are replaced;
/// - control characters become spaces and the result is cut to 240 characters.
///
/// Errors from the core never hold document text (`error.rs`), but messages from the OS,
/// SQLite, PDF and AI libraries can hold paths and fragments of input: this is the net.
pub fn scrub(input: &str) -> String {
    let flat: String = input.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let quoted = scrub_quotes(&flat);
    let words = scrub_words(&quoted.split(' ').collect::<Vec<_>>());
    let out = words.join(" ");
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() > MAX_CHARS {
        let cut: String = out.chars().take(MAX_CHARS).collect();
        return format!("{cut}…");
    }
    out
}

fn scrub_quotes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let close = match c {
            '"' => Some('"'),
            '`' => Some('`'),
            '“' => Some('”'),
            '«' => Some('»'),
            // An apostrophe inside a word ("can't", "Driver's") is not a quote.
            '\'' if out.chars().last().is_none_or(|p| !p.is_alphanumeric()) => Some('\''),
            _ => None,
        };
        match close {
            Some(end) if chars.clone().any(|x| x == end) => {
                for x in chars.by_ref() {
                    if x == end {
                        break;
                    }
                }
                out.push_str("[text]");
            }
            _ => out.push(c),
        }
    }
    out
}

/// Scrub word by word. A path can hold spaces (`C:\Users\Jane\My Taxes\w2.pdf`): after a word
/// that starts a path, the next words belong to it until one ends with a file extension or with
/// `:`, `,`, `;` or `)`, or the next starts with `(`; together they become one `[path]`.
fn scrub_words(words: &[&str]) -> Vec<String> {
    let ends_path = |w: &str| w.ends_with([':', ',', ';', ')']) || ext_of(w.trim_end_matches(['.', ':', ',', ';', ')'])).is_some();
    let mut out = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let core = w.trim_start_matches(['(', '[', '{', '<', ',', ';']).trim_end_matches([')', ']', '}', '>', ',', ';', ':', '.']);
        if !core.is_empty() && !core.contains("://") && is_pathish(core) {
            let mut j = i;
            while !ends_path(words[j]) && j + 1 < words.len() && !words[j + 1].starts_with('(') && !words[j + 1].is_empty() {
                j += 1;
            }
            out.push(scrub_word(&words[i..=j].join(" ")));
            i = j + 1;
        } else {
            out.push(scrub_word(w));
            i += 1;
        }
    }
    out
}

/// The extension of the last part of a path, if it looks like one (1 to 5 letters and digits).
fn ext_of(p: &str) -> Option<String> {
    let name = p.rsplit(['\\', '/']).next().unwrap_or(p);
    let (stem, ext) = name.rsplit_once('.')?;
    let ok = !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) && ext.chars().any(|c| c.is_ascii_alphabetic());
    ok.then(|| ext.to_ascii_lowercase())
}

fn is_pathish(w: &str) -> bool {
    let b = w.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    if !w.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    drive || w.starts_with("\\\\") || w.starts_with("~/") || w.starts_with("~\\") || w.starts_with("file:") || (w.starts_with('/') && w.len() > 1) || w.contains('\\') || w.matches('/').count() >= 2 && !w.contains("://")
}

fn scrub_word(w: &str) -> String {
    if w.is_empty() {
        return String::new();
    }
    // Keep the punctuation around a word (": (x), …") and judge the core.
    let start = w.find(|c: char| !matches!(c, '(' | '[' | '{' | '<' | ',' | ';')).unwrap_or(w.len());
    let end = w.rfind(|c: char| !matches!(c, ')' | ']' | '}' | '>' | ',' | ';' | ':' | '.')).map(|i| i + w[i..].chars().next().map_or(1, char::len_utf8)).unwrap_or(start);
    if start >= end {
        return w.to_string();
    }
    let (pre, core, post) = (&w[..start], &w[start..end], &w[end..]);
    let lower = core.to_ascii_lowercase();
    let replaced = if lower.starts_with("dsk_") {
        "[token]".to_string()
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        // A URL: keep scheme and host (no user info, port kept), drop path and query.
        let rest = &core[core.find("://").map_or(0, |i| i + 3)..];
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.rsplit('@').next().unwrap_or(host);
        format!("{}://{}{}", &lower[..lower.find("://").unwrap_or(0)], host, if rest.len() > host.len() { "/…" } else { "" })
    } else if is_pathish(core) {
        match ext_of(core.trim_end_matches(['\\', '/'])) {
            Some(e) => format!("[path].{e}"),
            None => "[path]".into(),
        }
    } else if core.contains('@') && core.contains('.') && !core.starts_with('@') {
        "[email]".into()
    } else if looks_secret(core) {
        "[key]".into()
    } else if lower.starts_with("0x") && core.len() <= 10 && core[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        // An OS error code (HRESULT) identifies no one and helps most.
        core.to_string()
    } else {
        digits(core)
    };
    format!("{pre}{replaced}{post}")
}

/// Long runs that look like keys, hashes or encoded data: 20+ characters of hex, base32 or
/// base64 with digits mixed in, or a dashed recovery key.
fn looks_secret(w: &str) -> bool {
    let n = w.chars().count();
    let alnum = w.chars().filter(|c| c.is_ascii_alphanumeric()).count();
    let digits = w.chars().filter(char::is_ascii_digit).count();
    let enc = w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '='));
    enc && n >= 20 && digits >= 3 && alnum * 10 >= n * 8
}

/// Runs of 4 or more digits (with `-`, `.` or `/` inside, as in dates and account numbers),
/// also after letters (`X1234567`), become `[number]`. Shorter numbers (a page count, an HTTP
/// status) stay.
fn digits(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let mut j = i;
            let mut count = 0;
            while j < cs.len() && (cs[j].is_ascii_digit() || (matches!(cs[j], '-' | '.' | '/') && j + 1 < cs.len() && cs[j + 1].is_ascii_digit())) {
                count += usize::from(cs[j].is_ascii_digit());
                j += 1;
            }
            if count >= 4 {
                out.push_str("[number]");
            } else {
                out.extend(&cs[i..j]);
            }
            i = j;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_lose_the_user_and_the_file_name() {
        assert_eq!(scrub(r"file error: cannot open C:\Users\jane.doe\Documents\Passport Jane.pdf"), "file error: cannot open [path].pdf");
        // Paths with spaces: the whole path goes, up to its extension or the punctuation after it.
        assert_eq!(scrub(r"cannot read C:\Users\Somchai\My Taxes\w2.pdf: denied"), "cannot read [path].pdf: denied");
        assert_eq!(scrub(r"cannot open C:\Users\Somchai\My Taxes (os error 5)"), "cannot open [path] (os error 5)");
        assert_eq!(scrub(r"in C:\Users\Somchai\Tax Folder, retry"), "in [path], retry");
        assert_eq!(scrub("no vault at /home/alice/Dossier/Personal"), "no vault at [path]");
        assert_eq!(scrub("no vault at /Users/bob/Library/x.json"), "no vault at [path].json");
        assert_eq!(scrub(r"share \\NAS\family\scan.jpg gone"), "share [path].jpg gone");
        assert_eq!(scrub("see ~/Documents/a.txt"), "see [path].txt");
        assert_eq!(scrub("open file:///C:/Users/x/a.pdf"), "open [path].pdf");
        assert_eq!(scrub("relative a/b/c.docx failed"), "relative [path].docx failed");
    }

    #[test]
    fn quoted_text_tokens_keys_and_numbers_are_removed() {
        assert_eq!(scrub(r#"no document named "Passport of Jane Doe""#), "no document named [text]");
        assert_eq!(scrub("tag 'family-secret' exists"), "tag [text] exists");
        assert_eq!(scrub("Driver's licence can't be read"), "Driver's licence can't be read");
        assert_eq!(scrub("bad token dsk_8f3kq0aZ19xxQ"), "bad token [token]");
        assert_eq!(scrub("contact jane.doe@example.com"), "contact [email]");
        assert_eq!(scrub("key ABCD2-EFGH3-JKMN4-PQRS5-TVWX6-YZ012"), "key [key]");
        assert_eq!(scrub("blob 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08 missing"), "blob [key] missing");
        assert_eq!(scrub("passport X1234567 expired 2030-03-01"), "passport X[number] expired [number]");
        assert_eq!(scrub("account 1234 5678 9012"), "account [number] [number] [number]");
        assert_eq!(scrub("WinRT error 0x80070005"), "WinRT error 0x80070005");
        assert_eq!(scrub("born 01/02/1990"), "born [number]");
        // Short numbers stay: they help and identify no one.
        assert_eq!(scrub("HTTP 404 after 3 tries, v1.2.3"), "HTTP 404 after 3 tries, v1.2.3");
        assert_eq!(scrub("page 12 of 40"), "page 12 of 40");
    }

    #[test]
    fn urls_keep_only_the_host() {
        assert_eq!(scrub("GET https://user:pw@huggingface.co/a/b?token=x failed"), "GET https://huggingface.co/… failed");
        assert_eq!(scrub("Ollama at http://127.0.0.1:11434 is not running"), "Ollama at http://127.0.0.1:11434 is not running");
    }

    #[test]
    fn vault_lines_hold_counts_only() {
        let (dir, v) = crate::vault::test_vault();
        crate::docs::insert_for_test(&v, "Passport JANESECRETDOE X7654321", "passport");
        let text = vault_lines(&v).unwrap().join("
");
        assert!(text.contains("documents 1"), "{text}");
        assert!(text.contains(&format!("index schema {}", crate::db::SCHEMA_VERSION)), "{text}");
        assert!(!text.contains("JANESECRETDOE") && !text.contains("7654321") && !text.contains("Test"), "{text}");
        let d = dir.path().display().to_string();
        assert!(!text.contains(&d), "{text}");
    }

    #[test]
    fn control_characters_and_length() {
        assert_eq!(scrub("line one\nline two\t end"), "line one line two end");
        let long = "word ".repeat(200);
        let s = scrub(&long);
        assert!(s.chars().count() <= MAX_CHARS + 1 && s.ends_with('…'));
        assert_eq!(scrub("   "), "");
    }

    #[test]
    fn the_ring_keeps_the_last_errors_and_counts_repeats() {
        // A local ring: the global one is shared with other tests running at the same time.
        let mut q = VecDeque::new();
        for i in 0..(CAPACITY + 5) {
            push(&mut q, "worker", &format!("error number {i}"));
        }
        assert_eq!(q.len(), CAPACITY);
        assert_eq!(q[0].message, "error number 5");
        push(&mut q, "worker", "same");
        push(&mut q, "worker", "same");
        assert_eq!(q.back().unwrap().repeats, 2);
        push(&mut q, "command", r"cannot open C:\Users\jane\a.pdf");
        assert_eq!(q.back().unwrap().message, "cannot open [path].pdf");
        record("test", "kept in the global ring");
        assert!(recent().iter().any(|e| e.source == "test"));
    }
}
