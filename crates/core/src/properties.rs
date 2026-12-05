//! Property-based tests (proptest) for invariants that need real crypto and a real database.
//! Each property runs on hundreds of random inputs; the numbers refer to `docs/SPEC.md`.

use proptest::prelude::*;

use crate::change::{apply, Actor, Change};
use crate::crypto::{self, Key};

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// P9 confidentiality and integrity: sealed data opens with the right key and AAD, and any
    /// change to one byte of nonce or ciphertext, a different key or a different AAD is refused.
    #[test]
    fn p9_seal_open_and_tamper(msg in proptest::collection::vec(any::<u8>(), 0..512), aad in "[a-z0-9]{0,16}", flip in any::<usize>(), bit in 0u8..8) {
        let k = Key::random();
        let s = crypto::seal(&k, &msg, aad.as_bytes());
        prop_assert_eq!(&crypto::open(&k, &s, aad.as_bytes()).unwrap()[..], &msg[..]);
        let mut bad = s.clone();
        let total = bad.nonce.len() + bad.ct.len();
        let i = flip % total;
        if i < bad.nonce.len() { bad.nonce[i] ^= 1 << bit } else { bad.ct[i - bad.nonce.len()] ^= 1 << bit }
        prop_assert!(crypto::open(&k, &bad, aad.as_bytes()).is_err());
        prop_assert!(crypto::open(&Key::random(), &s, aad.as_bytes()).is_err());
        let other = format!("{}x", aad);
        prop_assert!(crypto::open(&k, &s, other.as_bytes()).is_err());
    }

    /// P10 at rest: a blob round-trips, and its file on disk never contains the plaintext.
    #[test]
    fn p10_blobs_round_trip_and_hide_plaintext(body in proptest::collection::vec(any::<u8>(), 0..256)) {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::blobs::BlobStore::new(dir.path(), &Key::random());
        let mut data = b"SECRET-MARKER-".to_vec();
        data.extend(&body);
        let name = store.put(&data).unwrap();
        prop_assert_eq!(&store.get(&name).unwrap()[..], &data[..]);
        let raw = std::fs::read(dir.path().join("blobs").join(&name[..2]).join(&name)).unwrap();
        prop_assert!(!raw.windows(14).any(|w| w == b"SECRET-MARKER-"));
    }

    /// P11 dates: every real date written the ways documents print it parses back to itself,
    /// including Thai Buddhist-era years.
    #[test]
    fn p11_printed_dates_parse_back(y in 1900i32..=2200, m in 1u8..=12, d in 1u8..=31, style in 0u8..5) {
        prop_assume!(d <= dossier_pure::dates::days_in_month(y, m));
        const MON: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
        let text = match style {
            0 => format!("{y:04}-{m:02}-{d:02}"),
            1 => format!("{d:02} {} {y}", MON[m as usize - 1]),
            2 => format!("{} {d}, {y}", MON[m as usize - 1]),
            3 => format!("{d:02}/{m:02}/{}", y + 543),
            _ => format!("{y}/{m}/{d}"),
        };
        // Buddhist-era years only apply above 2400 (CE 1857+), which holds for this range.
        let got = crate::parse_date(&text).map(|x| (x.year(), u8::from(x.month()), x.day()));
        prop_assert_eq!(got, Some((y, m, d)), "{}", text);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// P12 tags: whatever a person types, stored tags are canonical, unique and sorted.
    #[test]
    fn p12_tags_stored_canonical(tags in proptest::collection::vec("[ #a-zA-Z0-9ก-ฮ-]{0,12}", 0..8)) {
        let (_d, v) = crate::vault::test_vault();
        let id = crate::docs::insert_for_test(&v, "doc", "other");
        apply(&v, &Actor::User, Change::SetTags { id: id.clone(), tags }).unwrap();
        let stored = crate::docs::get(&v, &id).unwrap().doc.tags;
        let mut sorted = stored.clone();
        sorted.sort();
        sorted.dedup();
        prop_assert_eq!(&sorted, &stored);
        for t in &stored {
            prop_assert_eq!(&crate::docs::normalize_tag(t), t);
            prop_assert!(!t.is_empty());
        }
    }

    /// P13 backup round trip: any small vault (documents and a page) restores to the same
    /// documents, text and page, and opens with the same passphrase.
    #[test]
    fn p13_backup_round_trip(texts in proptest::collection::vec("[a-zA-Z ]{1,40}", 0..5), page in "[a-z ]{0,30}") {
        let (_d, v) = crate::vault::test_vault();
        let mut ids = Vec::new();
        for (i, t) in texts.iter().enumerate() {
            ids.push(crate::docs::insert_for_test(&v, &format!("{i} {t}"), "other"));
        }
        ids.sort();
        ids.dedup();
        apply(&v, &Actor::User, Change::SavePage { page: crate::pages::PageInput { title: "P".into(), body: page.clone(), ..Default::default() } }).unwrap();
        let out = tempfile::tempdir().unwrap();
        let file = out.path().join("b.dossier");
        crate::backup::export(&v, &file).unwrap();
        let dest = out.path().join("restored");
        crate::backup::restore(&file, &dest).unwrap();
        let r = crate::Vault::unlock(&dest, "test passphrase").unwrap();
        let mut got: Vec<String> = crate::docs::list(&r, &Default::default()).unwrap().into_iter().map(|d| d.id).collect();
        got.sort();
        prop_assert_eq!(&got, &ids);
        for id in &ids {
            prop_assert_eq!(crate::docs::get(&r, id).unwrap().text, crate::docs::get(&v, id).unwrap().text);
        }
        let pages = crate::pages::list(&r, None).unwrap();
        prop_assert_eq!(pages.len(), 1);
        prop_assert_eq!(crate::pages::get(&r, &pages[0].id).unwrap().body, page);
    }
}
