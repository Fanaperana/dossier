//! ISO 3166-1 countries (from the pycountry data set): alpha-2, alpha-3 and a common name.

use std::sync::OnceLock;

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Country {
    pub code: &'static str,
    pub alpha3: &'static str,
    pub name: &'static str,
}

pub fn all() -> &'static [Country] {
    static LIST: OnceLock<Vec<Country>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut v: Vec<Country> = include_str!("countries.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, ' ');
                Some(Country { code: p.next()?, alpha3: p.next()?, name: p.next()? })
            })
            .collect();
        v.sort_by_key(|c| c.name);
        v
    })
}

/// Map an alpha-2 code, alpha-3 code or English name (any case) to alpha-2.
pub fn to_alpha2(input: &str) -> Option<&'static str> {
    let s = input.trim();
    let alias = match s.to_lowercase().as_str() {
        "usa" | "united states of america" | "america" | "u.s.a." | "u.s." => "US",
        "uk" | "great britain" | "england" | "britain" => "GB",
        "south korea" | "korea" => "KR",
        "russia" => "RU",
        "vietnam" => "VN",
        "laos" => "LA",
        "ประเทศไทย" | "ไทย" | "siam" => "TH",
        _ => "",
    };
    if !alias.is_empty() {
        return Some(alias);
    }
    all().iter().find(|c| c.code.eq_ignore_ascii_case(s) || c.alpha3.eq_ignore_ascii_case(s) || c.name.eq_ignore_ascii_case(s)).map(|c| c.code)
}

pub fn name(code: &str) -> Option<&'static str> {
    all().iter().find(|c| c.code == code).map(|c| c.name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn lookups() {
        assert_eq!(super::to_alpha2("tha"), Some("TH"));
        assert_eq!(super::to_alpha2("Thailand"), Some("TH"));
        assert_eq!(super::to_alpha2("USA"), Some("US"));
        assert_eq!(super::to_alpha2("Narnia"), None);
        assert!(super::all().len() > 240);
    }
}
