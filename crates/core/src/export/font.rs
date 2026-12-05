//! An embedded Unicode font for text pages: Noto Sans Thai (SIL OFL 1.1, Latin, Latin
//! Extended and Thai; licence in `crates/core/assets/fonts/OFL.txt`). Each PDF gets a subset
//! with only the glyphs it uses, as a Type0/CIDFontType2 font with a ToUnicode map so the text
//! can be copied and searched. Thai is not shaped: marks use the font's own zero-width offsets.

use std::collections::BTreeMap;

use lopdf::{dictionary, Document, Object, ObjectId, Stream};

/// Noto Sans Thai Regular, a static instance of the variable font (wght 400, wdth 100).
pub(super) const NOTO_SANS_THAI: &[u8] = include_bytes!("../../assets/fonts/NotoSansThai-Regular.ttf");

/// Glyphs used by one document, in the order they are first seen.
pub(super) struct TextFont {
    face: ttf_parser::Face<'static>,
    scale: f64,
    remap: subsetter::GlyphRemapper,
    /// New glyph id -> the text it stands for (for ToUnicode) and its width in 1/1000 em.
    used: BTreeMap<u16, (String, f64)>,
}

impl TextFont {
    pub(super) fn new() -> Self {
        let face = ttf_parser::Face::parse(NOTO_SANS_THAI, 0).expect("the bundled font parses");
        let scale = 1000.0 / f64::from(face.units_per_em());
        let mut remap = subsetter::GlyphRemapper::new();
        remap.remap(0);
        Self { face, scale, remap, used: BTreeMap::new() }
    }

    /// The font's glyph for a character; characters it lacks fall back to `?`.
    fn glyph(&self, c: char) -> u16 {
        self.face.glyph_index(c).or_else(|| self.face.glyph_index('?')).map_or(0, |g| g.0)
    }

    pub(super) fn covers(&self, c: char) -> bool {
        self.face.glyph_index(c).is_some()
    }

    /// Advance of a character at `size` points.
    pub(super) fn width(&self, c: char, size: f64) -> f64 {
        let g = ttf_parser::GlyphId(self.glyph(c));
        f64::from(self.face.glyph_hor_advance(g).unwrap_or(0)) * self.scale * size / 1000.0
    }

    /// A line as a hex string of subset glyph ids, for `Tj` with Identity-H.
    pub(super) fn encode(&mut self, line: &str) -> String {
        let mut hex = String::with_capacity(line.len() * 4 + 2);
        hex.push('<');
        for c in line.chars().filter(|c| !c.is_control()) {
            let old = self.glyph(c);
            let new = self.remap.remap(old);
            let w = f64::from(self.face.glyph_hor_advance(ttf_parser::GlyphId(old)).unwrap_or(0)) * self.scale;
            let text = if self.covers(c) { c.to_string() } else { "?".to_string() };
            self.used.entry(new).or_insert((text, w));
            hex.push_str(&format!("{new:04X}"));
        }
        hex.push('>');
        hex
    }

    /// Add the subset font to `doc` and return the font dictionary's id.
    pub(super) fn embed(self, doc: &mut Document) -> Result<ObjectId, String> {
        let data = subsetter::subset(NOTO_SANS_THAI, 0, &self.remap).map_err(|e| format!("font subset failed: {e:?}"))?;
        let f = &self.face;
        let s = self.scale;
        let bbox = f.global_bounding_box();
        let bbox: Vec<Object> = [bbox.x_min, bbox.y_min, bbox.x_max, bbox.y_max].iter().map(|v| Object::Real(f64::from(*v) * s)).collect();
        // A subset tag from the glyph set, as PDF asks for (six capital letters).
        let hash = blake3::hash(&data);
        let tag: String = hash.as_bytes()[..6].iter().map(|b| (b'A' + b % 26) as char).collect();
        let name = format!("{tag}+NotoSansThai-Regular");
        let file_len = data.len() as i64;
        let file = doc.add_object(Stream::new(dictionary! { "Length1" => file_len }, data));
        let descriptor = doc.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => Object::Name(name.clone().into_bytes()), "Flags" => 32,
            "FontBBox" => bbox, "ItalicAngle" => 0, "Ascent" => (f64::from(f.ascender()) * s) as i64,
            "Descent" => (f64::from(f.descender()) * s) as i64, "CapHeight" => (f64::from(f.capital_height().unwrap_or(714)) * s) as i64,
            "StemV" => 80, "FontFile2" => file,
        });
        let widths: Vec<Object> = self.used.iter().flat_map(|(gid, (_, w))| [Object::Integer(i64::from(*gid)), Object::Array(vec![Object::Real(*w)])]).collect();
        let cid = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => Object::Name(name.clone().into_bytes()),
            "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
            "FontDescriptor" => descriptor, "DW" => 0, "W" => widths, "CIDToGIDMap" => "Identity",
        });
        let to_unicode = doc.add_object(Stream::new(dictionary! {}, to_unicode(&self.used).into_bytes()));
        Ok(doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => Object::Name(name.into_bytes()), "Encoding" => "Identity-H",
            "DescendantFonts" => vec![cid.into()], "ToUnicode" => to_unicode,
        }))
    }
}

/// A ToUnicode CMap from subset glyph ids to their text (UTF-16BE).
fn to_unicode(used: &BTreeMap<u16, (String, f64)>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = used.iter().filter(|(g, _)| **g != 0).collect();
    for chunk in entries.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, (text, _)) in chunk {
            let utf16: String = text.encode_utf16().map(|u| format!("{u:04X}")).collect();
            out.push_str(&format!("<{gid:04X}> <{utf16}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}
