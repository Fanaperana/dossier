//! Password-protected PDFs. The user types the password once; it is kept in memory only (never on
//! disk, in the database or in the audit log), keyed by the file's hash, for a few minutes, so
//! the worker can render and OCR the pages. The vault stores the original encrypted file.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::params;
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::vault::Vault;

/// Long enough for the worker to read the file and run the AI on it, short enough not to linger.
const KEEP: Duration = Duration::from_secs(15 * 60);

struct Entry {
    hash: [u8; 32],
    password: Zeroizing<String>,
    at: Instant,
}

static PASSWORDS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn hash(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

/// Check that `password` opens this PDF, then keep it in memory for the next reads of the same bytes.
pub fn remember(bytes: &[u8], password: &str) -> Result<()> {
    if password.is_empty() {
        return Err(Error::WrongPassword);
    }
    open_with(bytes, password)?;
    let mut all = PASSWORDS.lock().map_err(|_| Error::Invalid("password store poisoned".into()))?;
    let h = hash(bytes);
    all.retain(|e| e.hash != h && e.at.elapsed() < KEEP);
    all.push(Entry { hash: h, password: Zeroizing::new(password.to_string()), at: Instant::now() });
    Ok(())
}

/// The password the user gave for these bytes, if it is still kept.
pub(crate) fn password_for(bytes: &[u8]) -> Option<Zeroizing<String>> {
    let mut all = PASSWORDS.lock().ok()?;
    all.retain(|e| e.at.elapsed() < KEEP);
    let h = hash(bytes);
    all.iter().find(|e| e.hash == h).map(|e| e.password.clone())
}

/// Drop every kept password (the vault locked).
pub fn forget_all() {
    if let Ok(mut all) = PASSWORDS.lock() {
        all.clear();
    }
}

/// True for a PDF that opens only with a password the user has not given yet.
pub fn needs_password(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"%PDF") || password_for(bytes).is_some() {
        return false;
    }
    if crate::platform::pdfium_available() || cfg!(windows) {
        return matches!(crate::platform::pdf_page_count(bytes, None), Err(Error::NeedsPassword));
    }
    lopdf::Document::load_mem(bytes).is_ok_and(|d| d.is_encrypted()) && pdf_extract::extract_text_from_mem(bytes).is_err()
}

fn open_with(bytes: &[u8], password: &str) -> Result<()> {
    if crate::platform::pdfium_available() || cfg!(windows) {
        return crate::platform::pdf_page_count(bytes, Some(password)).map(|_| ());
    }
    pdf_extract::extract_text_from_mem_encrypted(bytes, password).map(|_| ()).map_err(|_| Error::WrongPassword)
}

/// Queue an Inbox file that could not be read (for example after its password was given).
pub fn retry_candidate(vault: &Vault, id: &str) -> Result<()> {
    let n = vault.conn()?.execute("UPDATE candidates SET state = 'queued', attempts = 0, reason = NULL WHERE id = ?1 AND state = 'error'", [id])?;
    if n == 0 {
        return Err(Error::NotFound(format!("unreadable inbox item {id}")));
    }
    Ok(())
}

/// Read a vault document's file again (text, pages, thumbnail) and queue it for the AI.
/// Values the user typed are kept: the AI fills only what it is allowed to.
pub fn reread_doc(vault: &Vault, id: &str) -> Result<()> {
    let (blob, thumb, _, _) = crate::docs::blob_names(vault, id)?;
    let (ext, file_name): (String, String) = vault.conn()?.query_row("SELECT ext, file_name FROM documents WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let bytes = vault.blobs.get(&blob)?;
    let ex = crate::extract::extract(&bytes, &ext)?;
    let new_thumb = match (thumb, ex.thumb.as_deref()) {
        (Some(t), _) => Some(t),
        (None, Some(t)) => Some(vault.blobs.put(t)?),
        (None, None) => None,
    };
    let conn = vault.conn()?;
    let tx = conn.unchecked_transaction()?;
    // A title and summary the AI wrote while the text could not be read were guessed from nothing
    // ("appears to be encrypted"). Reset them (a title the user typed is locked and kept) so the AI
    // pass on the real text fills them again: it never overwrites a value.
    tx.execute(
        "UPDATE documents SET summary = CASE WHEN text = '' THEN '' ELSE summary END,
         title = CASE WHEN text = '' AND title_locked = 0 THEN ?6 ELSE title END,
         text = ?2, pages = ?3, thumb = ?4, embedding = NULL, ai_state = 'pending', updated_at = ?5 WHERE id = ?1",
        params![id, ex.text, ex.pages, new_thumb, crate::now(), crate::docs::stem(&file_name)],
    )?;
    crate::docs::reindex(&tx, id)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
    use lopdf::{dictionary, Document, Object, Stream};

    pub const PASSWORD: &str = "secret-open-pw";

    /// A one-page fake electricity bill, encrypted with `PASSWORD` (RC4 128-bit, like most bank PDFs).
    pub fn locked_pdf() -> Vec<u8> {
        bill_pdf(true)
    }

    /// The same bill, encrypted or not.
    pub fn bill_pdf(encrypt: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let pages_id = doc.new_object_id();
        let mut content = String::from("BT /F1 22 Tf 60 760 Td 28 TL ");
        for line in ["Northwind Electric Company", "Electricity bill for Alex Testman", "Account 5550-1234 Amount due 84.20 USD", "Statement date October 3 2026"] {
            content.push_str(&format!("({line}) Tj T* "));
        }
        content.push_str("ET");
        let contents = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } }, "Contents" => contents,
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }));
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        let id = Object::string_literal(b"0123456789abcdef".to_vec());
        doc.trailer.set("ID", vec![id.clone(), id]);
        let state = EncryptionState::try_from(EncryptionVersion::V2 { document: &doc, owner_password: "owner-pw", user_password: PASSWORD, key_length: 128, permissions: Permissions::all() }).unwrap();
        if encrypt {
            doc.encrypt(&state).unwrap();
        }
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn a_locked_pdf_reads_only_with_its_password() {
        let pdf = locked_pdf();
        assert!(matches!(crate::extract::extract(&pdf, "pdf"), Err(Error::NeedsPassword)));
        assert!(matches!(remember(&pdf, "guess"), Err(Error::WrongPassword)));
        assert!(matches!(remember(&pdf, ""), Err(Error::WrongPassword)));
        remember(&pdf, PASSWORD).unwrap();
        let ex = crate::extract::extract(&pdf, "pdf").unwrap();
        assert!(ex.text.contains("Northwind Electric"), "{}", ex.text);
        // Another file with the same password is still locked: passwords are kept per file.
        let mut other = pdf.clone();
        other.extend_from_slice(b"\n%other\n");
        assert!(matches!(crate::extract::extract(&other, "pdf"), Err(Error::NeedsPassword)));
    }

    #[test]
    fn a_locked_inbox_file_is_read_after_the_password_and_stored_encrypted() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        let path = src.path().join("bill.pdf");
        let mut pdf = locked_pdf();
        pdf.extend_from_slice(b"\n%inbox-test\n"); // its own hash, so other tests do not unlock it
        std::fs::write(&path, &pdf).unwrap();
        v.conn()
            .unwrap()
            .execute(
                "INSERT INTO candidates(id, path, size, mtime, ext, state, found_at, explicit, attempts, reason) VALUES ('c1', ?1, ?2, 0, 'pdf', 'error', ?3, 0, 1, ?4)",
                params![path.display().to_string(), pdf.len() as i64, crate::now(), Error::NeedsPassword.to_string()],
            )
            .unwrap();
        remember(&pdf, PASSWORD).unwrap();
        crate::change::apply(&v, &crate::change::Actor::User, crate::change::Change::RetryCandidate { id: "c1".into() }).unwrap();
        let (state, attempts): (String, i64) = v.conn().unwrap().query_row("SELECT state, attempts FROM candidates WHERE id = 'c1'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((state.as_str(), attempts), ("queued", 0));
        // The audit log names the action, never the password.
        let log = crate::change::audit_log(&v, 5).unwrap();
        assert_eq!(log[0].action, "inbox.retry");
        assert!(log.iter().all(|e| !e.detail.as_deref().unwrap_or("").contains(PASSWORD)));
        // A row that is not an error cannot be retried.
        assert!(crate::change::apply(&v, &crate::change::Actor::User, crate::change::Change::RetryCandidate { id: "c1".into() }).is_err());
    }

    #[test]
    fn a_locked_vault_document_gets_its_text_after_the_password() {
        let (_d, v) = crate::vault::test_vault();
        let mut pdf = locked_pdf();
        pdf.extend_from_slice(b"\n%doc-test\n");
        let id = crate::docs::insert(
            &v,
            crate::docs::NewDoc {
                file_name: "bill.pdf".into(),
                ext: "pdf".into(),
                mime: "application/pdf".into(),
                bytes: pdf.clone(),
                thumb: None,
                view: None,
                pages: 1,
                text: String::new(),
                source_path: None,
                guess: None,
            },
        )
        .unwrap();
        v.conn().unwrap().execute("UPDATE documents SET summary = 'A locked file.', title = 'Unreadable file' WHERE id = ?1", [&id]).unwrap();
        assert!(crate::change::apply(&v, &crate::change::Actor::User, crate::change::Change::RereadDoc { id: id.clone() }).is_err());
        remember(&pdf, PASSWORD).unwrap();
        crate::change::apply(&v, &crate::change::Actor::User, crate::change::Change::RereadDoc { id: id.clone() }).unwrap();
        let d = crate::docs::get(&v, &id).unwrap();
        assert!(d.text.contains("Northwind Electric"), "{}", d.text);
        assert_eq!(d.summary, "", "the summary guessed without text is cleared for the new AI pass");
        assert_eq!(d.doc.title, "bill", "the title guessed without text goes back to the file name");
        // The vault still holds the encrypted original.
        let (blob, ..) = crate::docs::blob_names(&v, &id).unwrap();
        assert_eq!(&*v.blobs.get(&blob).unwrap(), &pdf[..]);
        assert_eq!(crate::change::audit_log(&v, 1).unwrap()[0].action, "doc.reread");
    }
}
