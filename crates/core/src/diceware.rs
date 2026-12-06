//! Diceware passphrases: words drawn uniformly at random from the EFF large wordlist
//! (7,776 words, five dice per word; CC BY 3.0 US, see `assets/wordlists/NOTICE.md`).
//!
//! Each word adds log2(7776) ≈ 12.92 bits of entropy, so 4 words ≈ 51.7 bits, 6 ≈ 77.5 bits and
//! 8 ≈ 103.4 bits. The words come from the operating system's random generator (the same one that
//! makes the vault keys), with rejection sampling so that every word is exactly equally likely.

use std::sync::OnceLock;

use crate::{Error, Result};

const LIST: &str = include_str!("../assets/wordlists/eff_large_wordlist.txt");

/// Number of words in the list (6^5: one word per roll of five dice).
pub const LIST_SIZE: usize = 7776;

/// The fewest and most words a generated passphrase may have.
pub const MIN_WORDS: usize = 4;
pub const MAX_WORDS: usize = 10;

fn words() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| LIST.lines().filter_map(|l| l.split('\t').nth(1)).map(str::trim).filter(|w| !w.is_empty()).collect())
}

/// Entropy in bits of a passphrase of `n` words drawn uniformly from the list.
pub fn bits(n: usize) -> f64 {
    n as f64 * (LIST_SIZE as f64).log2()
}

/// A uniform index in 0..7776. Two random bytes give 0..65536; values from 62,208 (= 8 × 7776) up
/// are thrown away and drawn again, so `v % 7776` is not biased toward small indexes.
fn index() -> usize {
    const LIMIT: u32 = (u16::MAX as u32 + 1) / LIST_SIZE as u32 * LIST_SIZE as u32;
    loop {
        let v = u32::from(u16::from_le_bytes(crate::crypto::random_bytes::<2>()));
        if v < LIMIT {
            return (v % LIST_SIZE as u32) as usize;
        }
    }
}

/// A passphrase of `n` random words separated by spaces.
pub fn generate(n: usize) -> Result<String> {
    if !(MIN_WORDS..=MAX_WORDS).contains(&n) {
        return Err(Error::Invalid(format!("a generated passphrase has {MIN_WORDS} to {MAX_WORDS} words")));
    }
    let list = words();
    Ok((0..n).map(|_| list[index()]).collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_list_is_the_eff_large_wordlist() {
        let w = words();
        assert_eq!(w.len(), LIST_SIZE);
        assert_eq!(w.iter().collect::<HashSet<_>>().len(), LIST_SIZE, "words are unique");
        assert_eq!((w[0], w[LIST_SIZE - 1]), ("abacus", "zoom"));
        assert!(w.iter().all(|x| x.chars().all(|c| c.is_ascii_lowercase() || c == '-')), "plain lower-case words");
    }

    #[test]
    fn generated_passphrases_have_the_asked_number_of_list_words() {
        let set: HashSet<&str> = words().iter().copied().collect();
        for n in [4, 6, 8] {
            let p = generate(n).unwrap();
            let parts: Vec<&str> = p.split(' ').collect();
            assert_eq!(parts.len(), n);
            assert!(parts.iter().all(|w| set.contains(w)), "{p}");
        }
        assert!(generate(3).is_err() && generate(11).is_err());
        assert_ne!(generate(6).unwrap(), generate(6).unwrap(), "two draws of 6 words are (almost surely) different");
    }

    #[test]
    fn entropy_matches_the_list_size() {
        assert!((bits(1) - 12.925).abs() < 0.001);
        assert!((bits(4) - 51.70).abs() < 0.01);
        assert!((bits(6) - 77.55).abs() < 0.01);
        assert!((bits(8) - 103.40).abs() < 0.01);
    }

    /// No bias: over 777,600 draws every word is expected 100 times. The chi-square statistic for
    /// 7,775 degrees of freedom has mean 7,775 and standard deviation about 125; a biased `v % 7776`
    /// without rejection would give the first 3,328 words 9/8 of the draws and a statistic near 30,000.
    #[test]
    fn every_word_is_equally_likely() {
        let draws = 777_600usize;
        let mut counts = vec![0u32; LIST_SIZE];
        for _ in 0..draws {
            counts[index()] += 1;
        }
        let expected = draws as f64 / LIST_SIZE as f64;
        let chi2: f64 = counts.iter().map(|&c| (f64::from(c) - expected).powi(2) / expected).sum();
        assert!(chi2 < 7775.0 + 6.0 * 125.0, "chi-square {chi2:.0} is too high: the draw is biased");
        assert!(counts.iter().all(|&c| c > 0), "every word can be drawn");
    }
}
