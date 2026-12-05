//! Expiry status from the number of days until the expiry date.

/// Days before expiry at which a document counts as "expiring".
pub const EXPIRING_DAYS: i64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Expired,
    Expiring,
    Valid,
    NoExpiry,
}

/// `days`: expiry date minus today, or None when the document has no expiry date.
pub fn of_days(days: Option<i64>) -> Status {
    match days {
        None => Status::NoExpiry,
        Some(d) if d < 0 => Status::Expired,
        Some(d) if d <= EXPIRING_DAYS => Status::Expiring,
        Some(_) => Status::Valid,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// P6: every day count has exactly the status of the documented ranges, and later expiry
    /// never gives a worse status (monotone): Expired < Expiring < Valid.
    #[kani::proof]
    #[kani::solver(cadical)]
    fn p6_status_ranges_and_monotone() {
        let a: i64 = kani::any();
        let b: i64 = kani::any();
        let s = of_days(Some(a));
        assert_eq!(s == Status::Expired, a < 0);
        assert_eq!(s == Status::Expiring, (0..=EXPIRING_DAYS).contains(&a));
        assert_eq!(s == Status::Valid, a > EXPIRING_DAYS);
        if a <= b {
            assert!(of_days(Some(a)) <= of_days(Some(b)));
        }
        assert_eq!(of_days(None), Status::NoExpiry);
    }
}
