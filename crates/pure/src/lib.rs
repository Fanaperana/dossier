//! The pure rules of Dossier that guard security and data, with no dependencies, so they can
//! be checked by a model checker. `dossier-core` calls these functions; there is no second copy.
//!
//! Each rule has Kani proof harnesses (`cargo kani -p dossier-pure`, see `formal/README.md`)
//! that check a property for **every** input up to a size bound, and ordinary unit tests.
//! The numbered properties (P1, P2, …) are the ones in `docs/SPEC.md`.

pub mod backup;
pub mod dates;
pub mod links;
pub mod net;
pub mod recovery;
pub mod scope;
pub mod status;
pub mod tags;

/// Kani helper: a byte buffer holding one of `prefixes` (chosen symbolically) followed by
/// symbolic bytes from `alphabet`, and its length (0..=N). No heap allocation, so the solver
/// stays fast. Prefixes let a small bound still reach the interesting shapes.
#[cfg(kani)]
pub(crate) fn any_buf<const N: usize>(prefixes: &[&[u8]], alphabet: &[u8]) -> ([u8; N], usize) {
    let mut buf = [0u8; N];
    let k: usize = kani::any();
    kani::assume(k < prefixes.len());
    let p = prefixes[k];
    for (i, x) in buf.iter_mut().enumerate() {
        if i < p.len() {
            *x = p[i];
        } else {
            let a: usize = kani::any();
            kani::assume(a < alphabet.len());
            *x = alphabet[a];
        }
    }
    let len: usize = kani::any();
    kani::assume(len >= p.len().min(N) && len <= N);
    (buf, len)
}

/// Kani helper: the buffer as text. Every prefix and alphabet used in the proofs is ASCII, so
/// the bytes are valid UTF-8; skipping `from_utf8`'s validation keeps the solver fast.
#[cfg(kani)]
pub(crate) fn ascii(b: &[u8]) -> &str {
    assert!(b.is_ascii());
    // SAFETY: checked just above: ASCII is valid UTF-8.
    unsafe { core::str::from_utf8_unchecked(b) }
}
