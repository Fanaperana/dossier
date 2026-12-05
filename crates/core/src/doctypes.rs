//! The document taxonomy. Country-neutral: the country is a separate field (ISO 3166 alpha-2).
//! `proves` lets packs ask for "proof of address" and accept any type that proves it.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct DocType {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    /// Lucide icon name, used by the UI.
    pub icon: &'static str,
    /// Documents of this type usually carry an expiry date.
    pub expires: bool,
    /// What the document can prove: identity, address, income, status, education, ownership.
    pub proves: &'static [&'static str],
    /// Lower-case words that point to this type, in several languages. Used before AI runs.
    pub keywords: &'static [&'static str],
}

macro_rules! t {
    ($id:literal, $label:literal, $group:literal, $icon:literal, $exp:literal, [$($p:literal),*], [$($k:literal),*]) => {
        DocType { id: $id, label: $label, group: $group, icon: $icon, expires: $exp, proves: &[$($p),*], keywords: &[$($k),*] }
    };
}

pub const DOC_TYPES: &[DocType] = &[
    t!("passport", "Passport", "Identity", "book-user", true, ["identity", "nationality"], ["passport", "passeport", "หนังสือเดินทาง", "nationality", "p<"]),
    t!("national_id", "National ID card", "Identity", "id-card", true, ["identity", "address"], ["identity card", "id card", "บัตรประจำตัวประชาชน", "identification number", "carte d'identité", "personalausweis"]),
    t!("drivers_license", "Driver's licence", "Identity", "car-front", true, ["identity", "address"], ["driver license", "driver's license", "driving licence", "ใบอนุญาตขับรถ", "class", "dmv", "permis de conduire"]),
    t!("residence_permit", "Residence permit / green card", "Identity", "house-plus", true, ["identity", "status"], ["permanent resident", "residence permit", "green card", "resident card", "uscis"]),
    t!("visa", "Visa", "Identity", "stamp", true, ["status"], ["visa", "วีซ่า", "entry", "immigration", "non-immigrant"]),
    t!("birth_certificate", "Birth certificate", "Identity", "baby", false, ["identity"], ["birth certificate", "certificate of birth", "สูติบัตร", "date of birth", "place of birth"]),
    t!("marriage_certificate", "Marriage certificate", "Identity", "heart-handshake", false, ["status"], ["marriage", "ทะเบียนสมรส", "spouse", "matrimonio"]),
    t!("divorce_decree", "Divorce decree", "Identity", "split", false, ["status"], ["divorce", "ทะเบียนหย่า", "dissolution"]),
    t!("social_security", "Social security / tax ID card", "Identity", "shield-check", false, ["identity"], ["social security", "ssn", "taxpayer identification", "national insurance", "ประกันสังคม"]),
    t!("household_registration", "Household registration", "Identity", "house", false, ["address", "identity"], ["house registration", "tabien baan", "ทะเบียนบ้าน", "hukou", "household"]),
    t!("name_change", "Name change record", "Identity", "pen-line", false, ["identity"], ["change of name", "name change", "เปลี่ยนชื่อ", "deed poll"]),
    t!("tax_return", "Tax return", "Tax", "landmark", false, ["income"], ["form 1040", "tax return", "ภ.ง.ด", "pnd", "self assessment", "adjusted gross income"]),
    t!("tax_form", "Tax form (W-2, 1099, withholding)", "Tax", "file-spreadsheet", false, ["income"], ["w-2", "1099", "wage and tax statement", "withholding", "50 ทวิ", "หนังสือรับรองการหักภาษี", "p60"]),
    t!("payslip", "Payslip", "Income", "receipt-text", false, ["income"], ["payslip", "pay stub", "earnings statement", "net pay", "gross pay", "สลิปเงินเดือน", "salary"]),
    t!("employment_letter", "Employment letter", "Income", "briefcase-business", false, ["income", "status"], ["employment verification", "to whom it may concern", "employed", "หนังสือรับรองการทำงาน", "offer letter"]),
    t!("work_permit", "Work permit", "Income", "hard-hat", true, ["status"], ["work permit", "ใบอนุญาตทำงาน", "employment authorization", "ead"]),
    t!("bank_statement", "Bank statement", "Finance", "landmark", false, ["address", "income"], ["statement", "account number", "balance", "บัญชี", "รายการเดินบัญชี", "iban", "routing"]),
    t!("bank_book", "Bank passbook", "Finance", "book-open", false, ["address"], ["passbook", "สมุดบัญชี", "savings account"]),
    t!("utility_bill", "Utility bill", "Address", "plug-zap", false, ["address"], ["electricity", "water", "gas", "internet", "invoice", "amount due", "ค่าไฟฟ้า", "ค่าน้ำ", "billing period", "service address"]),
    t!("lease", "Lease / rental agreement", "Address", "key-round", true, ["address"], ["lease", "tenant", "landlord", "rental agreement", "สัญญาเช่า"]),
    t!("property_deed", "Property deed / title", "Property", "map", false, ["ownership", "address"], ["deed", "title", "โฉนด", "parcel", "grantor", "grantee"]),
    t!("vehicle_registration", "Vehicle registration", "Property", "car", true, ["ownership"], ["vehicle registration", "vin", "license plate", "เล่มทะเบียนรถ", "registration certificate"]),
    t!("insurance", "Insurance policy / card", "Finance", "umbrella", true, ["status"], ["insurance", "policy number", "insured", "ประกัน", "premium", "coverage"]),
    t!("loan", "Loan / credit document", "Finance", "hand-coins", false, ["income"], ["loan", "mortgage", "credit", "สินเชื่อ", "principal", "apr"]),
    t!("receipt", "Receipt / invoice", "Finance", "receipt", false, [], ["receipt", "invoice", "ใบเสร็จ", "total", "paid", "vat"]),
    t!("diploma", "Diploma / degree", "Education", "graduation-cap", false, ["education"], ["diploma", "bachelor", "master", "degree", "ปริญญา", "university"]),
    t!("transcript", "Transcript", "Education", "scroll-text", false, ["education"], ["transcript", "gpa", "grade", "credits", "ใบแสดงผลการเรียน"]),
    t!("certificate", "Certificate / licence", "Education", "award", true, ["education"], ["certificate", "certified", "licence", "license", "ใบประกาศ"]),
    t!("medical", "Medical record", "Health", "stethoscope", false, [], ["patient", "diagnosis", "hospital", "clinic", "โรงพยาบาล", "medical"]),
    t!("vaccination", "Vaccination record", "Health", "syringe", false, [], ["vaccine", "vaccination", "immunization", "covid-19", "วัคซีน"]),
    t!("contract", "Contract", "Legal", "file-signature", false, [], ["agreement", "contract", "สัญญา", "parties", "hereby", "terms and conditions"]),
    t!("power_of_attorney", "Power of attorney", "Legal", "gavel", false, [], ["power of attorney", "หนังสือมอบอำนาจ", "attorney-in-fact"]),
    t!("court", "Court / police record", "Legal", "scale", false, [], ["court", "police", "criminal record", "background check", "ศาล"]),
    t!("photo", "ID photo", "Other", "image", false, [], []),
    t!("letter", "Letter", "Other", "mail", false, [], ["dear", "sincerely", "เรียน"]),
    t!("other", "Other", "Other", "file", false, [], []),
];

pub fn get(id: &str) -> Option<&'static DocType> {
    DOC_TYPES.iter().find(|t| t.id == id)
}

/// Normalize an id from the AI or the user to a known type id.
pub fn normalize(id: &str) -> &'static str {
    known(id).unwrap_or("other")
}

/// The known type id for `id` (any case, spaces or `-` for `_`), or `None` if there is none.
pub fn known(id: &str) -> Option<&'static str> {
    let id = id.trim().to_lowercase().replace([' ', '-'], "_");
    get(&id).map(|t| t.id)
}

/// Types that prove a fact, e.g. `"address"`.
pub fn proving(what: &str) -> Vec<&'static str> {
    DOC_TYPES.iter().filter(|t| t.proves.contains(&what)).map(|t| t.id).collect()
}

/// Score how much `text` looks like an official document, 0..1, and the best keyword type.
/// Cheap and language-mixed; AI refines it later.
pub fn keyword_guess(text: &str) -> (f32, Option<&'static str>) {
    let lower = text.to_lowercase();
    let mut best: Option<(&'static str, usize)> = None;
    let mut total = 0usize;
    for t in DOC_TYPES {
        let hits = t.keywords.iter().filter(|k| lower.contains(*k)).count();
        total += hits;
        if hits > 0 && best.is_none_or(|(_, b)| hits > b) {
            best = Some((t.id, hits));
        }
    }
    let words = lower.split_whitespace().count();
    let has_date = lower.chars().filter(|c| c.is_ascii_digit()).count() >= 6;
    let mut score = (total as f32 * 0.18).min(0.7);
    if words >= 15 {
        score += 0.15;
    }
    if has_date {
        score += 0.15;
    }
    (score.min(1.0), best.map(|(id, _)| id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_normalize() {
        let mut ids: Vec<_> = DOC_TYPES.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), DOC_TYPES.len());
        assert_eq!(normalize("Drivers License"), "drivers_license");
        assert_eq!(normalize("spaceship"), "other");
    }

    #[test]
    fn guesses() {
        let (s, t) = keyword_guess("UNITED STATES OF AMERICA PASSPORT Nationality USA Date of birth 01 JAN 1990 P<USADOE<<JOHN");
        assert_eq!(t, Some("passport"));
        assert!(s > 0.5);
        let (s, _) = keyword_guess("");
        assert!(s < 0.1);
        assert!(proving("address").contains(&"utility_bill"));
    }
}
