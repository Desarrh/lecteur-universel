//! Lecture et écriture fidèles d'un fichier texte : l'encodage (UTF-8 avec ou sans BOM, UTF-16,
//! Windows-1252) et les fins de ligne d'origine sont retrouvés à l'enregistrement, pour qu'un
//! fichier ouvert puis enregistré sans modification soit identique à l'octet près.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Enc {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Cp1252,
}

impl Enc {
    pub fn label(self) -> &'static str {
        match self {
            Enc::Utf8 => "UTF-8",
            Enc::Utf8Bom => "UTF-8 BOM",
            Enc::Utf16Le => "UTF-16 LE",
            Enc::Utf16Be => "UTF-16 BE",
            Enc::Cp1252 => "Windows-1252",
        }
    }
}

/// Fins de ligne du fichier. `Mixed(true)` : mélange, CRLF majoritaire (enregistré en CRLF).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eol {
    Lf,
    Crlf,
    Mixed(bool),
}

pub struct Doc {
    /// Texte avec des `\n` seulement
    pub text: String,
    pub enc: Enc,
    pub eol: Eol,
}

const CP1252: [(u8, char); 27] = [
    (0x80, '\u{20AC}'), (0x82, '\u{201A}'), (0x83, '\u{0192}'), (0x84, '\u{201E}'), (0x85, '\u{2026}'), (0x86, '\u{2020}'),
    (0x87, '\u{2021}'), (0x88, '\u{02C6}'), (0x89, '\u{2030}'), (0x8A, '\u{0160}'), (0x8B, '\u{2039}'), (0x8C, '\u{0152}'),
    (0x8E, '\u{017D}'), (0x91, '\u{2018}'), (0x92, '\u{2019}'), (0x93, '\u{201C}'), (0x94, '\u{201D}'), (0x95, '\u{2022}'),
    (0x96, '\u{2013}'), (0x97, '\u{2014}'), (0x98, '\u{02DC}'), (0x99, '\u{2122}'), (0x9A, '\u{0161}'), (0x9B, '\u{203A}'),
    (0x9C, '\u{0153}'), (0x9E, '\u{017E}'), (0x9F, '\u{0178}'),
];

fn cp1252_char(b: u8) -> char {
    CP1252.iter().find(|(k, _)| *k == b).map(|(_, c)| *c).unwrap_or(b as char)
}

fn cp1252_byte(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) || [0x81, 0x8D, 0x8F, 0x90, 0x9D].contains(&u) {
        return Some(u as u8);
    }
    CP1252.iter().find(|(_, k)| *k == c).map(|(b, _)| *b)
}

/// Décode les octets d'un fichier. `truncated` : la fin a été coupée (un caractère peut l'être
/// aussi). Renvoie `None` pour un fichier binaire.
pub fn decode(b: &[u8], truncated: bool) -> Option<Doc> {
    let (enc, text) = if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (Enc::Utf8Bom, utf8(r, truncated)?)
    } else if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
        let le = b[0] == 0xFF;
        let body = &b[2..];
        let body = if truncated { &body[..body.len() & !1] } else { body };
        if body.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = body.as_chunks::<2>().0.iter().map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        (if le { Enc::Utf16Le } else { Enc::Utf16Be }, String::from_utf16(&units).ok()?)
    } else if let Some(t) = utf8(b, truncated) {
        (Enc::Utf8, t)
    } else {
        // ni UTF-8 ni UTF-16 : Windows-1252, sauf si cela ressemble à du binaire
        let ctrl = b.iter().filter(|&&c| c < 0x20 && !matches!(c, b'\t' | b'\n' | b'\r' | 0x0C)).count();
        if b.contains(&0) || ctrl * 10 > b.len() {
            return None;
        }
        (Enc::Cp1252, b.iter().map(|&c| cp1252_char(c)).collect())
    };
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    let eol = match (crlf, lf) {
        (0, _) => Eol::Lf,
        (_, 0) => Eol::Crlf,
        _ => Eol::Mixed(crlf >= lf),
    };
    let text = if crlf > 0 { text.replace("\r\n", "\n") } else { text };
    Some(Doc { text, enc, eol })
}

fn utf8(b: &[u8], truncated: bool) -> Option<String> {
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        // fin coupée au milieu d'un caractère : on garde ce qui est entier
        Err(e) if truncated && e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned()),
        Err(_) => None,
    }
}

/// Octets à écrire pour `text` (avec des `\n`) dans l'encodage et les fins de ligne d'origine.
pub fn encode(text: &str, enc: Enc, eol: Eol) -> Result<Vec<u8>, String> {
    let crlf = matches!(eol, Eol::Crlf | Eol::Mixed(true));
    let t;
    let s = if crlf {
        t = text.replace('\n', "\r\n");
        t.as_str()
    } else {
        text
    };
    Ok(match enc {
        Enc::Utf8 => s.as_bytes().to_vec(),
        Enc::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], s.as_bytes()].concat(),
        Enc::Utf16Le => [&[0xFF, 0xFE][..], &s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat(),
        Enc::Utf16Be => [&[0xFE, 0xFF][..], &s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>()].concat(),
        Enc::Cp1252 => {
            let mut v = Vec::with_capacity(s.len());
            for c in s.chars() {
                v.push(cp1252_byte(c).ok_or_else(|| socle::tr!("« {c} » n'existe pas en Windows-1252 : supprimez ou remplacez ce caractère, puis enregistrez", c = c))?);
            }
            v
        }
    })
}

/// Taille et date de modification : sert à voir si le fichier a changé sur le disque.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stamp(Option<std::time::SystemTime>, u64);

pub fn stamp(p: &std::path::Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok()?;
    Some(Stamp(m.modified().ok(), m.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aller_retour(b: &[u8]) {
        let d = decode(b, false).unwrap_or_else(|| panic!("binaire : {b:?}"));
        assert!(!matches!(d.eol, Eol::Mixed(_)));
        assert_eq!(encode(&d.text, d.enc, d.eol).unwrap(), b, "{:?}", d.enc);
    }

    #[test]
    fn octets_identiques() {
        aller_retour(b"");
        aller_retour(b"# Titre\n\nTexte.\n");
        aller_retour(b"# Titre\r\n\r\nTexte sans fin de ligne");
        aller_retour("accents é à ç — œ ✓\n".as_bytes());
        aller_retour(&[&[0xEF, 0xBB, 0xBF][..], "bom é\r\n".as_bytes()].concat());
        aller_retour(&[&[0xFF, 0xFE][..], &"utf16 é ✓\r\nligne".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat());
        aller_retour(&[&[0xFE, 0xFF][..], &"utf16 é\n".encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>()].concat());
        aller_retour(b"caf\xe9 \x80 \x93guillemets\x94 \x81\r\n");
        aller_retour(b"deux\r\r\nretours \r seuls\r\n");
    }

    /// Ouvrir puis enregistrer (même chemin que Ctrl+S : encodage, écriture atomique) sans rien
    /// modifier redonne un fichier identique à l'octet près.
    #[test]
    fn fichier_ouvert_et_reenregistre() {
        let d = std::env::temp_dir().join(format!("viewer-roundtrip-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let cas: [(&str, Vec<u8>); 4] = [
            ("a.md", "# Titre\r\n\r\n- [x] fait\r\n\r\n| a | b |\r\n|---|---|\r\n| é | ✓ |\r\n".as_bytes().to_vec()),
            ("b.md", [&[0xEF, 0xBB, 0xBF][..], "# Avec BOM\n\nTexte sans retour final".as_bytes()].concat()),
            ("c.md", b"# Ancien fichier \xe9t\xe9 \x80\r\n".to_vec()),
            ("d.md", [&[0xFF, 0xFE][..], &"# UTF-16\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat()),
        ];
        for (nom, octets) in cas {
            let p = d.join(nom);
            std::fs::write(&p, &octets).unwrap();
            let doc = decode(&std::fs::read(&p).unwrap(), false).unwrap();
            socle::paths::write_atomic(&p, &encode(&doc.text, doc.enc, doc.eol).unwrap()).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), octets, "{nom}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tous_les_octets_cp1252() {
        let tous: Vec<u8> = (1u8..=255).filter(|b| *b != b'\r').collect();
        // 255 octets dont beaucoup de contrôles : on ne teste que l'aller-retour des caractères
        for b in tous {
            let c = cp1252_char(b);
            assert_eq!(cp1252_byte(c), Some(b), "octet {b:#x}");
        }
    }

    #[test]
    fn types_detectes() {
        assert_eq!(decode(b"abc", false).unwrap().enc, Enc::Utf8);
        assert_eq!(decode(b"caf\xe9", false).unwrap().enc, Enc::Cp1252);
        assert!(decode(&[0, 1, 2, 0, 255, 0], false).is_none());
        assert_eq!(decode(b"a\r\nb\nc\r\n", false).unwrap().eol, Eol::Mixed(true));
        // coupé au milieu d'un « é » (2 octets)
        let coupe = &"aé".as_bytes()[..2];
        assert_eq!(decode(coupe, true).unwrap().text, "a");
        assert!(decode(coupe, false).is_some_and(|d| d.enc == Enc::Cp1252));
    }

    #[test]
    fn cp1252_refuse_ce_qui_n_existe_pas() {
        assert!(encode("ok é", Enc::Cp1252, Eol::Lf).is_ok());
        assert!(encode("✓", Enc::Cp1252, Eol::Lf).is_err());
    }

    #[test]
    fn stamp_change_quand_le_fichier_change() {
        let p = std::env::temp_dir().join(format!("viewer-stamp-{}.txt", std::process::id()));
        std::fs::write(&p, "a").unwrap();
        let a = stamp(&p).unwrap();
        std::fs::write(&p, "ab").unwrap();
        assert_ne!(stamp(&p).unwrap(), a);
        let _ = std::fs::remove_file(&p);
    }
}
