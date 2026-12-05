//! Grounding: a date, number or country the AI returns must be supported by the text read
//! from the file. The model sometimes fills a gap with a plausible value ("renew every March"
//! became "expires 31 Mar 2026"; a Thai file name became "country: Thailand"). Values the
//! text does not support are dropped, and the guess loses confidence so it is reviewed.
//!
//! The check is on the extracted text only (not the file name). When the text is too thin to
//! judge (a photo the OCR could not read), or the vision model read a script the OCR text does
//! not have (Thai on a photo: Windows OCR may have no Thai), the values are kept as they are.

use std::collections::HashSet;

use crate::model::Guess;

/// Below this many letters and digits the text cannot vouch for anything.
const MIN_ALNUM: usize = 40;
/// Confidence of a guess that had values dropped: low enough that it is never filed on its own.
pub const LOW_CONFIDENCE: f64 = 0.5;

pub(crate) type Ymd = (i32, u8, u8);

/// What a text supports: the dates printed in it, the months printed with a year, its number
/// groups, a folded copy for document numbers, and the countries it names.
pub(crate) struct Evidence {
    dates: HashSet<Ymd>,
    months: HashSet<(i32, u8)>,
    numbers: Vec<String>,
    folded: String,
    countries: HashSet<&'static str>,
}

/// Can this text be used to judge the AI's values?
pub fn reliable(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphanumeric()).take(MIN_ALNUM).count() >= MIN_ALNUM
}

/// Did the model read writing that is not in the text? True when its holder, issuer, summary
/// or fields hold a few letters of a script the text lacks. (Not the title: it may echo the
/// file name, which the model also sees.)
fn read_beyond_text(g: &Guess, text: &str) -> bool {
    let scripts = |s: &str| {
        let mut n: std::collections::HashMap<&'static [&'static str], usize> = std::collections::HashMap::new();
        s.chars().map(script_countries).filter(|c| !c.is_empty()).for_each(|c| *n.entry(c).or_default() += 1);
        n
    };
    let said = [g.holder.as_deref(), g.issuer.as_deref(), Some(g.summary.as_str())].into_iter().flatten().chain(g.fields.values().map(String::as_str)).collect::<Vec<_>>().join(" ");
    let in_text = scripts(text);
    scripts(&said).into_iter().any(|(s, n)| n >= 4 && in_text.get(s).copied().unwrap_or(0) < 4)
}

/// Check a guess against the text and drop what it does not support. Returns the names of
/// the dropped values (empty when everything is supported or the text cannot judge).
/// `saw_image`: the model was given the page image, so it may have read more than the text.
pub fn ground(g: &mut Guess, text: &str, saw_image: bool) -> Vec<String> {
    if !reliable(text) || (saw_image && read_beyond_text(g, text)) {
        return vec![];
    }
    let ev = Evidence::of(text);
    let mut dropped = Vec::new();
    for (name, slot) in [("issue_date", &mut g.issue_date), ("expiry_date", &mut g.expiry_date)] {
        if slot.as_deref().is_some_and(|d| !ev.supports_date_str(d)) {
            *slot = None;
            dropped.push(name.to_string());
        }
    }
    if g.country.as_deref().is_some_and(|c| !ev.countries.contains(c)) {
        g.country = None;
        dropped.push("country".into());
    }
    if g.doc_number.as_deref().is_some_and(|n| !ev.supports_doc_number(n)) {
        g.doc_number = None;
        dropped.push("doc_number".into());
    }
    let before: Vec<String> = g.fields.keys().cloned().collect();
    g.fields.retain(|_, v| ev.supports_value(v));
    dropped.extend(before.into_iter().filter(|k| !g.fields.contains_key(k)).map(|k| format!("field {k}")));
    // A summary that states a date the file does not have would repeat the invented fact.
    if !g.summary.is_empty() && !ev.supports_value(&g.summary) {
        g.summary.clear();
        dropped.push("summary".into());
    }
    if !dropped.is_empty() {
        g.confidence = g.confidence.min(LOW_CONFIDENCE);
    }
    dropped
}

impl Evidence {
    pub fn of(text: &str) -> Evidence {
        let text = normalize_digits(text);
        let (dates, months) = dates_in(&text);
        Evidence { dates, months, numbers: number_groups(&text).into_iter().map(|(n, _)| n).collect(), folded: fold(&text), countries: countries_in(&text) }
    }

    /// An ISO (or printed) date is supported when it is printed in the text in any form, or
    /// when its month and year are printed and the day is the first or last of that month
    /// ("valid until 03/2026" read as 2026-03-31).
    pub fn supports_date_str(&self, s: &str) -> bool {
        dossier_pure::dates::parse(s).is_some_and(|d| self.supports_date((d.year, d.month, d.day)))
    }

    pub(crate) fn supports_date(&self, d: Ymd) -> bool {
        self.dates.contains(&d) || (self.months.contains(&(d.0, d.1)) && (d.2 == 1 || d.2 == dossier_pure::dates::days_in_month(d.0, d.1)))
    }

    /// A document number is supported when it appears in the text once spaces, dashes and
    /// case are ignored (and letters OCR mixes up with digits are folded).
    pub fn supports_doc_number(&self, n: &str) -> bool {
        let f = fold(&normalize_digits(n));
        !f.is_empty() && self.folded.contains(&f)
    }

    /// A free value (a field or a sentence): every date in it must be supported, and every
    /// number of 3 or more digits must be one the text prints.
    pub fn supports_value(&self, v: &str) -> bool {
        let v = normalize_digits(v);
        let (dates, _) = dates_in(&v);
        if !dates.iter().all(|d| self.supports_date(*d)) {
            return false;
        }
        // Numbers that are parts of the value's own (supported) dates are not checked again.
        // (Thai dates print the Buddhist-era year: 2570 for 2027.)
        let date_parts: HashSet<String> = dates.iter().flat_map(|d| [d.0.to_string(), (d.0 + 543).to_string(), format!("{:02}", d.1), format!("{:02}", d.2), d.1.to_string(), d.2.to_string()]).collect();
        number_groups(&v).iter().filter(|(n, parts)| n.len() >= 3 && !parts.iter().all(|p| date_parts.contains(p))).all(|(n, _)| self.has_number(n))
    }

    pub(crate) fn has_number(&self, n: &str) -> bool {
        self.numbers.iter().any(|t| t.contains(n) || (t.len() >= 2 && n.starts_with(t.as_str()) && n[t.len()..].bytes().all(|b| b == b'0')))
    }
}

/// Thai, Arabic-Indic and full-width digits as ASCII.
pub(crate) fn normalize_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c as u32 {
            0x0E50..=0x0E59 => char::from(b'0' + (c as u32 - 0x0E50) as u8),
            0x0660..=0x0669 => char::from(b'0' + (c as u32 - 0x0660) as u8),
            0x06F0..=0x06F9 => char::from(b'0' + (c as u32 - 0x06F0) as u8),
            0xFF10..=0xFF19 => char::from(b'0' + (c as u32 - 0xFF10) as u8),
            _ => c,
        })
        .collect()
}

/// Letters and digits only, lower case, with the letters OCR confuses with digits folded.
fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'o' => '0',
            'i' | 'l' => '1',
            's' => '5',
            'b' => '8',
            'z' => '2',
            c => c,
        })
        .collect()
}

/// Runs of digits, joined across single `,` `.` or `'` between digits ("84,250.00" -> "8425000").
/// Each group also keeps its pieces ("84", "250", "00").
pub(crate) fn number_groups(s: &str) -> Vec<(String, Vec<String>)> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let (mut cur, mut parts, mut piece) = (String::new(), Vec::new(), String::new());
    for (i, c) in chars.iter().enumerate() {
        if c.is_ascii_digit() {
            cur.push(*c);
            piece.push(*c);
        } else if matches!(c, ',' | '.' | '\'') && !cur.is_empty() && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
            parts.push(std::mem::take(&mut piece));
        } else if !cur.is_empty() {
            parts.push(std::mem::take(&mut piece));
            out.push((std::mem::take(&mut cur), std::mem::take(&mut parts)));
        }
    }
    if !cur.is_empty() {
        parts.push(piece);
        out.push((cur, parts));
    }
    out
}

/// Thai month names and abbreviations, longest first, as month numbers.
const THAI_MONTHS: &[(&str, &str)] = &[
    ("มกราคม", "01"),
    ("กุมภาพันธ์", "02"),
    ("มีนาคม", "03"),
    ("เมษายน", "04"),
    ("พฤษภาคม", "05"),
    ("มิถุนายน", "06"),
    ("กรกฎาคม", "07"),
    ("สิงหาคม", "08"),
    ("กันยายน", "09"),
    ("ตุลาคม", "10"),
    ("พฤศจิกายน", "11"),
    ("ธันวาคม", "12"),
    ("ม.ค.", "01"),
    ("ก.พ.", "02"),
    ("มี.ค.", "03"),
    ("เม.ย.", "04"),
    ("พ.ค.", "05"),
    ("มิ.ย.", "06"),
    ("ก.ค.", "07"),
    ("ส.ค.", "08"),
    ("ก.ย.", "09"),
    ("ต.ค.", "10"),
    ("พ.ย.", "11"),
    ("ธ.ค.", "12"),
];

/// Every full date and every month-with-year printed in a text.
pub(crate) fn dates_in(text: &str) -> (HashSet<Ymd>, HashSet<(i32, u8)>) {
    let mut t = text.to_string();
    if t.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)) {
        for (name, num) in THAI_MONTHS {
            t = t.replace(name, &format!(" {num} "));
        }
    }
    let tokens: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    let parse = |s: &str| dossier_pure::dates::parse(s).map(|d| (d.year, d.month, d.day));
    let mut dates = HashSet::new();
    let mut months = HashSet::new();
    // Tokens that are part of a full date: their month is a day's month, not "valid until 03/2026".
    let mut in_date = vec![false; tokens.len()];
    for i in 0..tokens.len() {
        if let Some(w) = tokens.get(i..i + 3) {
            let found = parse(&w.join(" "));
            // Two-digit years: 12/20/26 or 20 DEC 26.
            if found.is_none() && w[2].len() == 2 && w[2].bytes().all(|b| b.is_ascii_digit()) && w[0].len() <= 2 {
                for century in ["20", "19"] {
                    if let Some(d) = parse(&format!("{} {} {century}{}", w[0], w[1], w[2])) {
                        dates.insert(d);
                        in_date[i..i + 3].fill(true);
                    }
                }
            }
            if let Some(d) = found {
                dates.insert(d);
                in_date[i..i + 3].fill(true);
            }
        }
        // Compact 20310314 or 14032031.
        let tok = tokens[i];
        if tok.len() == 8 && tok.bytes().all(|b| b.is_ascii_digit()) {
            for s in [format!("{}-{}-{}", &tok[..4], &tok[4..6], &tok[6..]), format!("{}-{}-{}", &tok[4..], &tok[2..4], &tok[..2])] {
                if let Some(d) = parse(&s) {
                    dates.insert(d);
                }
            }
        }
    }
    for i in 0..tokens.len() {
        if let Some(w) = tokens.get(i..i + 2)
            && !in_date[i]
            && !in_date[i + 1]
        {
            // "March 2026", "03/2026", "2026-03".
            let m = if w[1].len() == 4 { parse(&format!("1 {} {}", w[0], w[1])) } else if w[0].len() == 4 { parse(&format!("{} {} 1", w[0], w[1])) } else { None };
            if let Some(d) = m {
                months.insert((d.0, d.1));
            }
        }
    }
    (dates, months)
}

/// Words that are country codes in upper case but ordinary words too often to count.
const CODE_WORDS: &[&str] = &["IN", "IT", "IS", "AT", "BE", "TO", "NO", "ME", "MY", "AS", "AM", "AN", "OR", "SO", "DO", "GO", "BY", "ID", "PE", "AD", "AI", "AL", "AR", "BD", "CO", "MA", "MD", "MS", "NE", "PA", "PS", "SA", "SE", "SH", "TV", "VA", "CC", "FM", "GA", "LA", "MO", "NA", "NC", "PR", "SC", "SD", "TN", "VI", "WS"];

/// Words and names (lower case) that point to one country, beyond its English name.
const NAMED: &[(&str, &str)] = &[
    ("thai", "TH"), ("bangkok", "TH"), ("chiang mai", "TH"), ("phuket", "TH"), ("pattaya", "TH"), ("kasikorn", "TH"), ("baht", "TH"),
    ("american", "US"), ("u.s.", "US"), ("internal revenue service", "US"), ("social security", "US"), ("department of state", "US"),
    ("british", "GB"), ("hmrc", "GB"), ("london", "GB"), ("great britain", "GB"), ("england", "GB"), ("scotland", "GB"), ("wales", "GB"),
    ("german", "DE"), ("deutschland", "DE"), ("berlin", "DE"), ("french", "FR"), ("république française", "FR"), ("paris", "FR"),
    ("japanese", "JP"), ("tokyo", "JP"), ("chinese", "CN"), ("beijing", "CN"), ("shanghai", "CN"), ("korean", "KR"), ("seoul", "KR"),
    ("indian", "IN"), ("canadian", "CA"), ("canada", "CA"), ("australian", "AU"), ("mexican", "MX"), ("méxico", "MX"), ("italian", "IT"), ("italia", "IT"),
    ("spanish", "ES"), ("españa", "ES"), ("dutch", "NL"), ("nederland", "NL"), ("swiss", "CH"), ("schweiz", "CH"), ("suisse", "CH"), ("österreich", "AT"),
    ("swedish", "SE"), ("sverige", "SE"), ("norwegian", "NO"), ("norge", "NO"), ("danish", "DK"), ("danmark", "DK"), ("polish", "PL"), ("polska", "PL"),
    ("filipino", "PH"), ("philippine", "PH"), ("vietnamese", "VN"), ("việt nam", "VN"), ("malaysian", "MY"), ("kuala lumpur", "MY"), ("singapore", "SG"),
    ("indonesian", "ID"), ("jakarta", "ID"), ("irish", "IE"), ("éire", "IE"), ("brazilian", "BR"), ("brasil", "BR"), ("russian", "RU"), ("ukrainian", "UA"),
    ("lao", "LA"), ("laos", "LA"), ("cambodian", "KH"), ("khmer", "KH"), ("burmese", "MM"), ("myanmar", "MM"), ("hong kong", "HK"), ("taiwan", "TW"),
    ("new zealand", "NZ"), ("south africa", "ZA"), ("turkish", "TR"), ("türkiye", "TR"), ("emirates", "AE"), ("dubai", "AE"),
];

/// ISO 4217 codes that belong to one country.
const CURRENCIES: &[(&str, &str)] = &[
    ("USD", "US"), ("THB", "TH"), ("GBP", "GB"), ("JPY", "JP"), ("CNY", "CN"), ("RMB", "CN"), ("KRW", "KR"), ("INR", "IN"), ("CAD", "CA"), ("AUD", "AU"),
    ("SGD", "SG"), ("MYR", "MY"), ("PHP", "PH"), ("VND", "VN"), ("IDR", "ID"), ("CHF", "CH"), ("SEK", "SE"), ("NOK", "NO"), ("DKK", "DK"), ("PLN", "PL"),
    ("MXN", "MX"), ("BRL", "BR"), ("RUB", "RU"), ("HKD", "HK"), ("TWD", "TW"), ("NZD", "NZ"), ("ZAR", "ZA"), ("AED", "AE"), ("LAK", "LA"), ("KHR", "KH"),
];

const US_STATES: &[(&str, &str)] = &[
    ("alabama", "AL"), ("alaska", "AK"), ("arizona", "AZ"), ("arkansas", "AR"), ("california", "CA"), ("colorado", "CO"), ("connecticut", "CT"), ("delaware", "DE"),
    ("florida", "FL"), ("georgia", "GA"), ("hawaii", "HI"), ("idaho", "ID"), ("illinois", "IL"), ("indiana", "IN"), ("iowa", "IA"), ("kansas", "KS"),
    ("kentucky", "KY"), ("louisiana", "LA"), ("maine", "ME"), ("maryland", "MD"), ("massachusetts", "MA"), ("michigan", "MI"), ("minnesota", "MN"),
    ("mississippi", "MS"), ("missouri", "MO"), ("montana", "MT"), ("nebraska", "NE"), ("nevada", "NV"), ("new hampshire", "NH"), ("new jersey", "NJ"),
    ("new mexico", "NM"), ("new york", "NY"), ("north carolina", "NC"), ("north dakota", "ND"), ("ohio", "OH"), ("oklahoma", "OK"), ("oregon", "OR"),
    ("pennsylvania", "PA"), ("rhode island", "RI"), ("south carolina", "SC"), ("south dakota", "SD"), ("tennessee", "TN"), ("texas", "TX"), ("utah", "UT"),
    ("vermont", "VT"), ("virginia", "VA"), ("washington", "WA"), ("west virginia", "WV"), ("wisconsin", "WI"), ("wyoming", "WY"), ("district of columbia", "DC"),
];

/// Scripts that point to the countries that write them (at least a few letters are needed).
fn script_countries(c: char) -> &'static [&'static str] {
    match c as u32 {
        0x0E00..=0x0E7F => &["TH"],
        0x0E80..=0x0EFF => &["LA"],
        0x1780..=0x17FF => &["KH"],
        0x1000..=0x109F => &["MM"],
        0xAC00..=0xD7AF | 0x1100..=0x11FF => &["KR", "KP"],
        0x3040..=0x30FF => &["JP"],
        0x4E00..=0x9FFF => &["CN", "TW", "HK", "MO", "SG", "JP"],
        0x10A0..=0x10FF => &["GE"],
        0x0530..=0x058F => &["AM"],
        0x0590..=0x05FF => &["IL"],
        0x0370..=0x03FF => &["GR", "CY"],
        0x0400..=0x04FF => &["RU", "UA", "BY", "BG", "RS", "MK", "KZ", "KG", "MN", "ME", "BA", "TJ"],
        0x0600..=0x06FF => &["SA", "AE", "EG", "IQ", "JO", "KW", "LB", "LY", "MA", "OM", "QA", "SY", "TN", "YE", "DZ", "BH", "SD", "IR", "AF", "PK"],
        0x0900..=0x097F => &["IN", "NP"],
        0x0980..=0x09FF => &["BD", "IN"],
        0x0B80..=0x0BFF => &["IN", "LK", "SG"],
        0x0D80..=0x0DFF => &["LK"],
        0x1200..=0x137F => &["ET", "ER"],
        _ => &[],
    }
}

fn countries_in(text: &str) -> HashSet<&'static str> {
    let mut out = HashSet::new();
    // Scripts: count letters per script group.
    let mut counts: std::collections::HashMap<&'static [&'static str], usize> = std::collections::HashMap::new();
    for c in text.chars() {
        let s = script_countries(c);
        if !s.is_empty() {
            *counts.entry(s).or_default() += 1;
        }
    }
    for (s, n) in counts {
        if n >= 4 {
            out.extend(s.iter().copied());
        }
    }
    let lower = format!(" {} ", text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "));
    let has_word = |w: &str| {
        lower.match_indices(w).any(|(i, _)| {
            let before = lower[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = lower[i + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            before && after
        })
    };
    for c in crate::countries::all() {
        if has_word(&c.name.to_lowercase()) {
            out.insert(c.code);
        }
    }
    for (w, code) in NAMED {
        if has_word(w) {
            out.insert(code);
        }
    }
    for alias in ["usa", "united states of america", "america", "uk", "korea", "russia", "vietnam", "ประเทศไทย"] {
        if has_word(alias)
            && let Some(code) = crate::countries::to_alpha2(alias)
        {
            out.insert(code);
        }
    }
    // Upper-case codes as whole words: alpha-3 (USA, THA), alpha-2 (TH), currencies (USD).
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    for (i, w) in words.iter().enumerate() {
        if !w.chars().all(|c| c.is_ascii_uppercase()) {
            continue;
        }
        if w.len() == 3 {
            if let Some(c) = crate::countries::all().iter().find(|c| c.alpha3 == *w) {
                out.insert(c.code);
            }
            if let Some((_, c)) = CURRENCIES.iter().find(|(k, _)| k == w) {
                out.insert(c);
            }
        }
        if w.len() == 2 {
            if !CODE_WORDS.contains(w)
                && let Some(c) = crate::countries::all().iter().find(|c| c.code == *w)
            {
                out.insert(c.code);
            }
            // A US state code followed by a ZIP code: "CA 94105".
            if US_STATES.iter().any(|(_, s)| s == w) && words.get(i + 1).is_some_and(|z| z.len() == 5 && z.bytes().all(|b| b.is_ascii_digit())) {
                out.insert("US");
            }
        }
    }
    if US_STATES.iter().any(|(name, _)| has_word(name)) {
        out.insert("US");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guess() -> Guess {
        Guess { is_document: true, doc_type: "other".into(), confidence: 0.9, source: "ai".into(), ..Default::default() }
    }

    const GYM: &str = "FITLIFE GYM - MEMBERSHIP CARD. Member: Alex Testman. Member no. GM-20417. Joined 14 Feb 2025. \
Membership renews every March. Show this card at the front desk.";
    const RESIDENCE: &str = "CERTIFICATE OF RESIDENCE - Sample Town Office. This certifies that Mali Testdee lives at 12 Sample Road. \
Issued 3 March 2026. Line 1: reference RC-2026-1000. Valid for official use.";

    #[test]
    fn invented_dates_and_countries_are_dropped() {
        let mut g = guess();
        g.expiry_date = Some("2026-03-31".into());
        g.issue_date = Some("2025-02-14".into());
        g.doc_number = Some("GM20417".into());
        g.summary = "Gym membership valid until 31 March 2026.".into();
        let dropped = ground(&mut g, GYM, true);
        assert_eq!(g.expiry_date, None);
        assert_eq!(g.issue_date.as_deref(), Some("2025-02-14"));
        assert_eq!(g.doc_number.as_deref(), Some("GM20417"));
        assert!(g.summary.is_empty());
        assert!(dropped.contains(&"expiry_date".to_string()));
        assert!(g.confidence <= LOW_CONFIDENCE);

        let mut g = guess();
        g.country = Some("TH".into());
        g.expiry_date = Some("2026-12-31".into());
        g.issue_date = Some("2026-03-03".into());
        ground(&mut g, RESIDENCE, false);
        assert_eq!((g.country.as_deref(), g.expiry_date.as_deref(), g.issue_date.as_deref()), (None, None, Some("2026-03-03")));
        // The month of a printed day is not a "valid until" month.
        let mut g = guess();
        g.expiry_date = Some("2026-03-31".into());
        ground(&mut g, RESIDENCE, false);
        assert_eq!(g.expiry_date, None);
    }

    #[test]
    fn printed_values_are_kept() {
        let cases: &[(&str, &str, Option<&str>, Option<&str>)] = &[
            ("PASSPORT UNITED STATES OF AMERICA Date of issue 15 MAR 2021 Date of expiration 14 MAR 2031", "US", Some("2031-03-14"), Some("2021-03-15")),
            ("California DRIVER LICENSE DL D1234567 CLASS C EXP 12/20/2026 ISS 12/18/2021 SACRAMENTO, CA 95814", "US", Some("2026-12-20"), Some("2021-12-18")),
            ("บัตรประจำตัวประชาชน Thai National ID Card วันบัตรหมดอายุ 15 ส.ค. 2570 วันออกบัตร 16 ส.ค. 2561", "TH", Some("2027-08-15"), Some("2018-08-16")),
            ("Form W-2 Wage and Tax Statement 2025 Department of the Treasury Internal Revenue Service ACME CORPORATION CA 94105", "US", None, None),
            ("KASIKORNBANK Statement of Account 01/09/2026 - 30/09/2026 Branch: Chiang Mai Nimman", "TH", None, Some("2026-09-30")),
            ("Membership card valid until 03/2026 for Alex Testman, member since 2024 at the club", "XX", Some("2026-03-31"), None),
        ];
        for (text, country, expiry, issue) in cases {
            let mut g = guess();
            if *country != "XX" {
                g.country = Some(country.to_string());
            }
            g.expiry_date = expiry.map(String::from);
            g.issue_date = issue.map(String::from);
            let dropped = ground(&mut g, text, true);
            assert!(dropped.is_empty(), "{text}: dropped {dropped:?}");
        }
    }

    #[test]
    fn fields_and_numbers() {
        let ev = Evidence::of("Total Amount Due $129.46. Wages 84,250.00. Account No.: xxx-x-x4567-x. Passport No. A12345678. Billing period: 09/20/2026 - 10/19/2026");
        assert!(ev.supports_value("$129.46"));
        assert!(ev.supports_value("84,250"));
        assert!(ev.supports_value("USD 84,250.00"));
        assert!(ev.supports_value("ending 4567"));
        assert!(ev.supports_value("2026-09-20 to 2026-10-19"));
        assert!(ev.supports_value("Class C"));
        assert!(!ev.supports_value("99,000.00"));
        assert!(!ev.supports_value("2027-01-01"));
        assert!(ev.supports_doc_number("A 1234 5678"));
        assert!(ev.supports_doc_number("A1234S678"), "OCR letter/digit mix-ups are folded");
        assert!(!ev.supports_doc_number("B99999999"));
    }

    #[test]
    fn thin_text_is_not_judged() {
        let mut g = guess();
        g.country = Some("TH".into());
        g.expiry_date = Some("2030-01-01".into());
        assert!(ground(&mut g, "ทะเบียน", true).is_empty());
        assert_eq!(g.country.as_deref(), Some("TH"));
        // A Thai house book photo: OCR without Thai read a little Latin noise; the vision model
        // read the Thai the text does not have, so the text cannot judge it.
        let noise = "(VIS. 14) tatmaaL155intJnu 5001-012345-6 99/1 4 Ginua 3 2555 and a few more letters";
        let mut g = guess();
        g.country = Some("TH".into());
        g.issuer = Some("สำนักทะเบียน ท้องถิ่นเทศบาลนครเชียงใหม่".into());
        assert!(ground(&mut g.clone(), noise, true).is_empty());
        // Without the image (a text PDF) the same text does judge it.
        assert_eq!(ground(&mut g, noise, false), vec!["country".to_string()]);
    }
}
