//! Delegation scopes: which documents an MCP token may see.

/// A document is in scope when it has at least one of `tags_any` (or that list is empty)
/// AND its type is one of `types_any` (or that list is empty).
pub fn allows<T: AsRef<str>>(tags_any: &[T], types_any: &[T], doc_tags: &[T], doc_type: &str) -> bool {
    let tag_ok = tags_any.is_empty() || doc_tags.iter().any(|t| tags_any.iter().any(|s| s.as_ref() == t.as_ref()));
    let type_ok = types_any.is_empty() || types_any.iter().any(|s| s.as_ref() == doc_type);
    tag_ok && type_ok
}

#[cfg(kani)]
mod proofs {
    use super::allows;

    const NAMES: [&str; 3] = ["tax", "id", "travel"];

    /// The names whose bit is set in `mask`, in a fixed array (no heap), and how many there are.
    fn subset(mask: u8) -> ([&'static str; 3], usize) {
        let mut out = [""; 3];
        let mut n = 0;
        for (i, name) in NAMES.iter().enumerate() {
            if mask & (1 << i) != 0 {
                out[n] = name;
                n += 1;
            }
        }
        (out, n)
    }

    /// P7: no leak. Over every combination of scope tags, scope types, document tags and
    /// document type from a 3-name universe: a document without any scope tag is never
    /// allowed by a tag-limited scope; a document of another type is never allowed by a
    /// type-limited scope; an empty scope allows everything; and adding a limit never shows more.
    #[kani::proof]
    #[kani::unwind(8)]
    #[kani::solver(cadical)]
    fn p7_scope_never_leaks() {
        let (st, sy, dt): (u8, u8, u8) = (kani::any(), kani::any(), kani::any());
        kani::assume(st < 8 && sy < 8 && dt < 8);
        let ty: usize = kani::any();
        kani::assume(ty < 3);
        let ((a, na), (b, nb), (c, nc)) = (subset(st), subset(sy), subset(dt));
        let (stags, stypes, dtags, dtype) = (&a[..na], &b[..nb], &c[..nc], NAMES[ty]);
        let ok = allows(stags, stypes, dtags, dtype);
        if st != 0 && st & dt == 0 {
            assert!(!ok);
        }
        if sy != 0 && sy & (1 << ty) == 0 {
            assert!(!ok);
        }
        let none: [&str; 0] = [];
        assert!(allows(&none, &none, dtags, dtype));
        // Narrowing: a scope with a type limit allows no more than the same scope without it.
        if ok {
            assert!(allows(stags, &none, dtags, dtype));
        }
        kani::cover!(ok && st != 0 && sy != 0, "a limited scope allows a matching document");
    }
}
