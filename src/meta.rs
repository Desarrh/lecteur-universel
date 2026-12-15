//! Suppression des infos cachées d'une image (GPS, appareil, date, logiciel, auteur, commentaires,
//! XMP, IPTC, miniature) **sans recompresser** : on réécrit seulement le conteneur (JPEG, PNG,
//! WebP). Les pixels, le profil de couleur et l'orientation sont gardés. Le fichier produit est
//! relu : on n'annonce « supprimé » que si la relecture ne trouve plus rien.

use std::path::{Path, PathBuf};

/// Ce que contient un fichier comme infos personnelles ou techniques cachées.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Found {
    /// Position GPS (« 48.85660° N, 2.35220° E ») ou simple mention d'une position
    pub gps: Option<String>,
    pub camera: Option<String>,
    pub date: Option<String>,
    pub software: Option<String>,
    pub author: Option<String>,
    /// Autres éléments : clés fixes (`xmp`, `iptc`, `commentaire`, `miniature`, `fabricant`, `texte`, `apres`, `secondaires`)
    pub other: Vec<&'static str>,
    /// Orientation EXIF (1 = normale) : conservée
    pub orientation: u16,
}

impl Found {
    pub fn is_empty(&self) -> bool {
        self.gps.is_none() && self.camera.is_none() && self.date.is_none() && self.software.is_none() && self.author.is_none() && self.other.is_empty()
    }
    fn add(&mut self, k: &'static str) {
        if !self.other.contains(&k) {
            self.other.push(k);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fmt {
    Jpeg,
    Png,
    Webp,
}

pub fn detect(b: &[u8]) -> Option<Fmt> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Fmt::Jpeg)
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(Fmt::Png)
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(Fmt::Webp)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// EXIF (TIFF) : lecture minimale et bornée

struct Tiff<'a> {
    d: &'a [u8],
    le: bool,
}

struct Entry {
    tag: u16,
    typ: u16,
    count: usize,
    /// position des données de la valeur
    at: usize,
}

impl<'a> Tiff<'a> {
    fn new(d: &'a [u8]) -> Option<Tiff<'a>> {
        let le = match d.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Tiff { d, le })
    }
    fn u16(&self, o: usize) -> Option<u16> {
        let b: [u8; 2] = self.d.get(o..o + 2)?.try_into().ok()?;
        Some(if self.le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }
    fn u32(&self, o: usize) -> Option<u32> {
        let b: [u8; 4] = self.d.get(o..o + 4)?.try_into().ok()?;
        Some(if self.le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }
    /// Entrées d'un IFD et décalage de l'IFD suivant
    fn ifd(&self, off: usize) -> Option<(Vec<Entry>, usize)> {
        let n = self.u16(off)? as usize;
        if n > 2000 {
            return None;
        }
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let e = off + 2 + i * 12;
            let (tag, typ, count) = (self.u16(e)?, self.u16(e + 2)?, self.u32(e + 4)? as usize);
            let size = count.checked_mul(match typ {
                1 | 2 | 6 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 11 => 4,
                5 | 10 | 12 => 8,
                _ => 1,
            })?;
            let at = if size <= 4 { e + 8 } else { self.u32(e + 8)? as usize };
            v.push(Entry { tag, typ, count, at });
        }
        Some((v, self.u32(off + 2 + n * 12).unwrap_or(0) as usize))
    }
    fn text(&self, e: &Entry) -> Option<String> {
        if e.typ != 2 || e.count > 4096 {
            return None;
        }
        let s = self.d.get(e.at..e.at.checked_add(e.count)?)?;
        let s = String::from_utf8_lossy(s);
        let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string();
        (!s.is_empty()).then_some(s)
    }
    fn rationals(&self, e: &Entry, n: usize) -> Option<Vec<f64>> {
        if e.typ != 5 || e.count < n {
            return None;
        }
        (0..n)
            .map(|i| {
                let (a, b) = (self.u32(e.at + i * 8)? as f64, self.u32(e.at + i * 8 + 4)? as f64);
                (b != 0.0).then_some(a / b)
            })
            .collect()
    }
}

fn find(v: &[Entry], tag: u16) -> Option<&Entry> {
    v.iter().find(|e| e.tag == tag)
}

fn exif_into(tiff: &[u8], f: &mut Found) {
    let Some(t) = Tiff::new(tiff) else { return };
    let Some(first) = t.u32(4) else { return };
    let Some((ifd0, next)) = t.ifd(first as usize) else { return };
    if let Some(o) = find(&ifd0, 0x0112).and_then(|e| t.u16(e.at)).filter(|o| (1..=8).contains(o)) {
        f.orientation = o;
    }
    let make = find(&ifd0, 0x010F).and_then(|e| t.text(e));
    let model = find(&ifd0, 0x0110).and_then(|e| t.text(e));
    let cam = [make, model].into_iter().flatten().collect::<Vec<_>>().join(" ");
    if !cam.is_empty() {
        f.camera = Some(cam);
    }
    if let Some(s) = find(&ifd0, 0x0131).and_then(|e| t.text(e)) {
        f.software = Some(s);
    }
    if let Some(s) = [0x013B, 0x8298, 0x010E].iter().find_map(|k| find(&ifd0, *k).and_then(|e| t.text(e))) {
        f.author = Some(s);
    }
    if let Some(s) = find(&ifd0, 0x0132).and_then(|e| t.text(e)) {
        f.date = Some(s);
    }
    if next != 0 && t.ifd(next).is_some() {
        f.add("miniature");
    }
    if let Some((ex, _)) = find(&ifd0, 0x8769).and_then(|e| t.u32(e.at)).and_then(|o| t.ifd(o as usize)) {
        if let Some(s) = [0x9003, 0x9004].iter().find_map(|k| find(&ex, *k).and_then(|e| t.text(e))) {
            f.date = Some(s);
        }
        if find(&ex, 0xA431).is_some() || find(&ex, 0xA435).is_some() || find(&ex, 0xA430).is_some() {
            f.author.get_or_insert_with(|| "numéro de série / propriétaire".into());
        }
        if f.camera.is_none() && find(&ex, 0xA434).is_some() {
            f.camera = Some("objectif".into());
        }
        if find(&ex, 0x927C).is_some() {
            f.add("fabricant");
        }
        if find(&ex, 0x9286).is_some() {
            f.add("commentaire");
        }
    }
    if let Some((gps, _)) = find(&ifd0, 0x8825).and_then(|e| t.u32(e.at)).and_then(|o| t.ifd(o as usize)) {
        if !gps.is_empty() {
            let coord = |r: u16, v: u16| -> Option<String> {
                let reference = t.text(find(&gps, r)?)?;
                let x = t.rationals(find(&gps, v)?, 3)?;
                Some(format!("{:.5}° {}", x[0] + x[1] / 60.0 + x[2] / 3600.0, reference))
            };
            f.gps = Some(match (coord(1, 2), coord(3, 4)) {
                (Some(a), Some(b)) => format!("{a}, {b}"),
                _ => "position".into(),
            });
        }
    }
}

/// EXIF minimal ne contenant que l'orientation (TIFF big-endian, 26 octets).
fn exif_orientation(o: u16) -> Vec<u8> {
    let mut v = b"MM\0*\0\0\0\x08\0\x01".to_vec();
    v.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0, 0, 0, 1]);
    v.extend_from_slice(&o.to_be_bytes());
    v.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    v
}

// ---------------------------------------------------------------------------------------------
// JPEG

#[cfg(test)]
const XMP_HDR: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// Segments avant le début du scan : (marqueur, début, fin) ; puis position du scan.
fn jpeg_segments(b: &[u8]) -> Option<(Vec<(u8, usize, usize)>, usize)> {
    let mut segs = Vec::new();
    let mut p = 2;
    loop {
        while *b.get(p)? == 0xFF && *b.get(p + 1)? == 0xFF {
            p += 1;
        }
        if *b.get(p)? != 0xFF {
            return None;
        }
        let m = *b.get(p + 1)?;
        if m == 0xDA {
            return Some((segs, p));
        }
        if m == 0xD9 {
            return Some((segs, p));
        }
        if m == 0x01 || (0xD0..=0xD8).contains(&m) {
            segs.push((m, p, p + 2));
            p += 2;
            continue;
        }
        let len = u16::from_be_bytes([*b.get(p + 2)?, *b.get(p + 3)?]) as usize;
        if len < 2 || p + 2 + len > b.len() {
            return None;
        }
        segs.push((m, p, p + 2 + len));
        p += 2 + len;
    }
}

fn jpeg_payload(b: &[u8], s: (u8, usize, usize)) -> &[u8] {
    &b[s.1 + 4..s.2]
}

/// Faut-il retirer ce segment ? (APP0 JFIF, ICC et Adobe restent)
fn jpeg_retire(b: &[u8], s: (u8, usize, usize)) -> Option<&'static str> {
    let d = jpeg_payload(b, s);
    match s.0 {
        0xE1 if d.starts_with(b"Exif\0\0") => Some("exif"),
        0xE1 if d.starts_with(b"http://ns.adobe.com/") => Some("xmp"),
        0xE1 => Some("fabricant"),
        0xE0 if d.starts_with(b"JFXX") => Some("miniature"),
        0xE2 if d.starts_with(b"ICC_PROFILE\0") => None,
        0xE2 => Some("secondaires"),
        0xED => Some("iptc"),
        0xFE => Some("commentaire"),
        0xE3..=0xEC | 0xEF => Some("fabricant"),
        _ => None,
    }
}

/// Fin de l'image principale (octet après FFD9), dans les données du scan.
fn jpeg_fin(b: &[u8], scan: usize) -> Option<usize> {
    let mut p = scan;
    while p + 1 < b.len() {
        if b[p] == 0xFF && b[p + 1] == 0xD9 {
            return Some(p + 2);
        }
        p += 1;
    }
    None
}

fn jpeg_analyse(b: &[u8]) -> Result<Found, String> {
    let (segs, scan) = jpeg_segments(b).ok_or_else(|| socle::tr!("fichier JPEG illisible").to_string())?;
    let mut f = Found { orientation: 1, ..Default::default() };
    for s in segs {
        match jpeg_retire(b, s) {
            Some("exif") => exif_into(&jpeg_payload(b, s)[6..], &mut f),
            None => {}
            Some(k) => f.add(k),
        }
    }
    if jpeg_fin(b, scan).is_some_and(|e| e < b.len()) {
        f.add("apres");
    }
    Ok(f)
}

fn jpeg_strip(b: &[u8]) -> Result<Vec<u8>, String> {
    let (segs, scan) = jpeg_segments(b).ok_or_else(|| socle::tr!("fichier JPEG illisible").to_string())?;
    let mut f = Found { orientation: 1, ..Default::default() };
    for s in &segs {
        if jpeg_retire(b, *s) == Some("exif") {
            exif_into(&jpeg_payload(b, *s)[6..], &mut f);
        }
    }
    let mut out = vec![0xFF, 0xD8];
    let mut orient_done = f.orientation <= 1;
    let mut put_orient = |out: &mut Vec<u8>| {
        if !orient_done {
            orient_done = true;
            let t = exif_orientation(f.orientation);
            out.extend_from_slice(&[0xFF, 0xE1]);
            out.extend_from_slice(&((2 + 6 + t.len()) as u16).to_be_bytes());
            out.extend_from_slice(b"Exif\0\0");
            out.extend_from_slice(&t);
        }
    };
    for (i, s) in segs.iter().enumerate() {
        if i == 0 && s.0 == 0xD8 {
            continue;
        }
        if s.0 != 0xE0 {
            put_orient(&mut out);
        }
        if jpeg_retire(b, *s).is_none() {
            out.extend_from_slice(&b[s.1..s.2]);
        }
    }
    put_orient(&mut out);
    let end = jpeg_fin(b, scan).unwrap_or(b.len());
    out.extend_from_slice(&b[scan..end]);
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// PNG

fn png_chunks(b: &[u8]) -> Option<Vec<(&[u8], usize, usize)>> {
    let mut v = Vec::new();
    let mut p = 8;
    while p + 12 <= b.len() {
        let len = u32::from_be_bytes(b[p..p + 4].try_into().ok()?) as usize;
        let end = p.checked_add(12)?.checked_add(len)?;
        if end > b.len() {
            return None;
        }
        let t = &b[p + 4..p + 8];
        v.push((t, p, end));
        p = end;
        if t == b"IEND" {
            break;
        }
    }
    Some(v)
}

const PNG_GARDE: [&[u8; 4]; 22] = [
    b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"bKGD", b"hIST", b"pHYs", b"sPLT", b"cICP", b"mDCV", b"cLLI", b"acTL", b"fcTL", b"fdAT", b"oFFs", b"sTER",
];

fn png_analyse(b: &[u8]) -> Result<Found, String> {
    let ch = png_chunks(b).ok_or_else(|| socle::tr!("fichier PNG illisible").to_string())?;
    let mut f = Found { orientation: 1, ..Default::default() };
    for (t, s, e) in &ch {
        let d = &b[s + 8..e - 4];
        match *t {
            b"eXIf" => exif_into(d, &mut f),
            b"tIME" => f.date = Some("date de modification".into()),
            b"tEXt" | b"zTXt" | b"iTXt" => {
                let key = d.split(|c| *c == 0).next().unwrap_or(&[]);
                match key {
                    b"XML:com.adobe.xmp" => f.add("xmp"),
                    b"Software" => f.software = Some(String::from_utf8_lossy(d.get(key.len() + 1..).unwrap_or(&[])).trim().to_string()).filter(|s| !s.is_empty()).or(Some("logiciel".into())),
                    b"Author" | b"Copyright" => f.author = Some("auteur".into()),
                    b"Creation Time" => f.date = Some("date de création".into()),
                    _ => f.add("texte"),
                }
            }
            t if !PNG_GARDE.iter().any(|g| g.as_slice() == t) && t[0].is_ascii_lowercase() => f.add("fabricant"),
            _ => {}
        }
    }
    if ch.last().is_some_and(|(t, _, e)| *t == b"IEND" && *e < b.len()) {
        f.add("apres");
    }
    Ok(f)
}

fn png_chunk(t: &[u8; 4], d: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&(d.len() as u32).to_be_bytes());
    let mut crc = flate2::Crc::new();
    out.extend_from_slice(t);
    crc.update(t);
    out.extend_from_slice(d);
    crc.update(d);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

fn png_strip(b: &[u8]) -> Result<Vec<u8>, String> {
    let ch = png_chunks(b).ok_or_else(|| socle::tr!("fichier PNG illisible").to_string())?;
    let f = png_analyse(b)?;
    let mut out = b[..8].to_vec();
    let mut orient = f.orientation > 1;
    for (t, s, e) in &ch {
        if *t == b"IDAT" && orient {
            orient = false;
            png_chunk(b"eXIf", &exif_orientation(f.orientation), &mut out);
        }
        if PNG_GARDE.iter().any(|g| g.as_slice() == *t) {
            out.extend_from_slice(&b[*s..*e]);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// WebP

fn webp_chunks(b: &[u8]) -> Option<Vec<([u8; 4], usize, usize)>> {
    let mut v = Vec::new();
    let mut p = 12;
    let end = (u32::from_le_bytes(b.get(4..8)?.try_into().ok()?) as usize + 8).min(b.len());
    while p + 8 <= end {
        let t: [u8; 4] = b[p..p + 4].try_into().ok()?;
        let len = u32::from_le_bytes(b[p + 4..p + 8].try_into().ok()?) as usize;
        let e = p.checked_add(8)?.checked_add(len)?.checked_add(len & 1)?;
        if e > end + 1 {
            return None;
        }
        v.push((t, p, e.min(b.len())));
        p = e;
    }
    Some(v)
}

fn webp_analyse(b: &[u8]) -> Result<Found, String> {
    let ch = webp_chunks(b).ok_or_else(|| socle::tr!("fichier WebP illisible").to_string())?;
    let mut f = Found { orientation: 1, ..Default::default() };
    for (t, s, e) in &ch {
        let len = u32::from_le_bytes(b[s + 4..s + 8].try_into().unwrap_or([0; 4])) as usize;
        let d = b.get(s + 8..(s + 8).saturating_add(len).min(*e)).unwrap_or(&[]);
        match t {
            b"EXIF" => exif_into(d.strip_prefix(b"Exif\0\0").unwrap_or(d), &mut f),
            b"XMP " => f.add("xmp"),
            _ => {}
        }
    }
    Ok(f)
}

fn webp_strip(b: &[u8]) -> Result<Vec<u8>, String> {
    let ch = webp_chunks(b).ok_or_else(|| socle::tr!("fichier WebP illisible").to_string())?;
    let f = webp_analyse(b)?;
    let mut out = b[..12].to_vec();
    let orient = f.orientation > 1;
    for (t, s, e) in &ch {
        match t {
            b"EXIF" | b"XMP " => {}
            b"VP8X" => {
                let mut c = b[*s..*e].to_vec();
                if c.len() >= 9 {
                    c[8] &= !0x0C; // EXIF (0x08) et XMP (0x04)
                    if orient {
                        c[8] |= 0x08;
                    }
                }
                out.extend_from_slice(&c);
                if orient {
                    let t = exif_orientation(f.orientation);
                    out.extend_from_slice(b"EXIF");
                    out.extend_from_slice(&(t.len() as u32).to_le_bytes());
                    out.extend_from_slice(&t);
                }
            }
            _ => out.extend_from_slice(&b[*s..*e]),
        }
    }
    let n = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&n.to_le_bytes());
    Ok(out)
}

// ---------------------------------------------------------------------------------------------

/// Ce que contient le fichier ; `Err` pour un format non géré (jamais de faux-semblant).
pub fn analyse(b: &[u8]) -> Result<Found, String> {
    match detect(b) {
        Some(Fmt::Jpeg) => jpeg_analyse(b),
        Some(Fmt::Png) => png_analyse(b),
        Some(Fmt::Webp) => webp_analyse(b),
        None => Err(socle::tr!("format non géré : seuls JPEG, PNG et WebP sont nettoyés sans recompression").to_string()),
    }
}

/// Les mêmes octets sans les infos cachées.
pub fn strip(b: &[u8]) -> Result<Vec<u8>, String> {
    match detect(b) {
        Some(Fmt::Jpeg) => jpeg_strip(b),
        Some(Fmt::Png) => png_strip(b),
        Some(Fmt::Webp) => webp_strip(b),
        None => Err(socle::tr!("format non géré : seuls JPEG, PNG et WebP sont nettoyés sans recompression").to_string()),
    }
}

/// Largeur et hauteur lues dans l'en-tête (le format est deviné sur les octets, pas sur le nom).
fn dimensions(b: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?.into_dimensions().ok()
}

/// Résultat d'un nettoyage de fichier.
#[derive(Debug)]
#[allow(dead_code)]
pub struct Done {
    /// Fichier produit (ou l'original remplacé) ; `None` : rien à supprimer, rien écrit
    pub out: Option<PathBuf>,
    pub before: Found,
}

/// Nettoie `path`. Copie à côté (« nom (sans infos).ext ») ou remplacement de l'original
/// (`sauvegarde` est alors appelée d'abord). Le résultat est écrit dans un fichier temporaire,
/// relu et vérifié (plus aucune info, mêmes dimensions) avant de prendre sa place.
pub fn clean_file(path: &Path, replace: bool, sauvegarde: &dyn Fn(&Path) -> Result<(), String>) -> Result<Done, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > 400 << 20 {
        return Err(socle::tr!("fichier trop gros").to_string());
    }
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    let before = analyse(&b)?;
    if before.is_empty() {
        return Ok(Done { out: None, before });
    }
    let new = strip(&b)?;
    let ext = crate::kind::ext(path);
    let dir = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let target = if replace { path.to_path_buf() } else { crate::kind::free_path(dir, &format!("{stem} ({})", socle::tr!("sans infos")), &ext) };
    let tmp = dir.join(format!(".{}.viewer-tmp", target.file_name().unwrap_or_default().to_string_lossy()));
    std::fs::write(&tmp, &new).map_err(|e| e.to_string())?;
    let verif = (|| {
        let r = std::fs::read(&tmp).map_err(|e| e.to_string())?;
        let after = analyse(&r)?;
        if !after.is_empty() {
            return Err(socle::tr!("des infos restent dans le fichier produit : rien n'a été remplacé").to_string());
        }
        if dimensions(&r) != dimensions(&b) {
            return Err(socle::tr!("le fichier produit n'a pas les mêmes dimensions : rien n'a été remplacé").to_string());
        }
        Ok(())
    })();
    if let Err(e) = verif {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if replace {
        if let Err(e) = sauvegarde(path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(Done { out: Some(target), before })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EXIF de test : appareil, logiciel, date, orientation `o`, GPS (48°51'23.76" N, 2°21'7.92" E) et miniature.
    fn exif_complet(o: u16) -> Vec<u8> {
        let mut t = b"MM\0*\0\0\0\x08".to_vec();
        let ascii = |s: &str| -> Vec<u8> { s.bytes().chain([0]).collect() };
        // IFD0 : 7 entrées à 8 ; données après
        let n = 7u16;
        let ifd0_len = 2 + n as usize * 12 + 4;
        let mut data: Vec<u8> = Vec::new();
        let base = 8 + ifd0_len;
        let (make, model, soft, date) = (ascii("Canon"), ascii("EOS TEST"), ascii("Logiciel secret"), ascii("2024:05:01 12:30:00"));
        let mut entries: Vec<(u16, u16, u32, u32)> = Vec::new();
        let mut put = |data: &mut Vec<u8>, d: &[u8]| -> u32 {
            let off = (base + data.len()) as u32;
            data.extend_from_slice(d);
            off
        };
        entries.push((0x010F, 2, make.len() as u32, put(&mut data, &make)));
        entries.push((0x0110, 2, model.len() as u32, put(&mut data, &model)));
        entries.push((0x0112, 3, 1, (o as u32) << 16));
        entries.push((0x0131, 2, soft.len() as u32, put(&mut data, &soft)));
        entries.push((0x0132, 2, date.len() as u32, put(&mut data, &date)));
        // IFD GPS placé après les données
        let gps_off_slot = entries.len();
        entries.push((0x8825, 4, 1, 0));
        let ex_slot = entries.len();
        entries.push((0x8769, 4, 1, 0));
        entries.sort_by_key(|e| e.0);
        let gps_at = base + data.len();
        let rat = |v: &[(u32, u32)]| -> Vec<u8> { v.iter().flat_map(|(a, b)| a.to_be_bytes().into_iter().chain(b.to_be_bytes())).collect() };
        let mut gps = Vec::new();
        let (lat_off, lon_off) = (gps_at + 2 + 4 * 12 + 4, gps_at + 2 + 4 * 12 + 4 + 24);
        gps.extend_from_slice(&4u16.to_be_bytes());
        for (tag, typ, cnt, val) in [(1u16, 2u16, 2u32, (b'N' as u32) << 24), (2, 5, 3, lat_off as u32), (3, 2, 2, (b'E' as u32) << 24), (4, 5, 3, lon_off as u32)] {
            gps.extend_from_slice(&tag.to_be_bytes());
            gps.extend_from_slice(&typ.to_be_bytes());
            gps.extend_from_slice(&cnt.to_be_bytes());
            gps.extend_from_slice(&val.to_be_bytes());
        }
        gps.extend_from_slice(&[0; 4]);
        gps.extend(rat(&[(48, 1), (51, 1), (2376, 100)]));
        gps.extend(rat(&[(2, 1), (21, 1), (792, 100)]));
        let ex_at = gps_at + gps.len();
        let dto = ascii("2023:12:25 08:00:00");
        let mut ex = Vec::new();
        ex.extend_from_slice(&1u16.to_be_bytes());
        for v in [0x9003u16.to_be_bytes().to_vec(), 2u16.to_be_bytes().to_vec(), (dto.len() as u32).to_be_bytes().to_vec(), ((ex_at + 2 + 12 + 4) as u32).to_be_bytes().to_vec()] {
            ex.extend(v);
        }
        ex.extend_from_slice(&[0; 4]);
        ex.extend(&dto);
        for e in entries.iter_mut() {
            if e.0 == 0x8825 {
                e.3 = gps_at as u32;
            }
            if e.0 == 0x8769 {
                e.3 = ex_at as u32;
            }
        }
        let _ = (gps_off_slot, ex_slot);
        t.extend_from_slice(&n.to_be_bytes());
        for (tag, typ, cnt, val) in entries {
            t.extend_from_slice(&tag.to_be_bytes());
            t.extend_from_slice(&typ.to_be_bytes());
            t.extend_from_slice(&cnt.to_be_bytes());
            if typ == 3 {
                t.extend_from_slice(&(val >> 16).to_be_bytes()[2..]);
                t.extend_from_slice(&[0, 0]);
            } else {
                t.extend_from_slice(&val.to_be_bytes());
            }
        }
        t.extend_from_slice(&[0; 4]);
        t.extend(data);
        t.extend(gps);
        t.extend(ex);
        t
    }

    fn image_test() -> image::RgbImage {
        image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([(x * 6) as u8, (y * 8) as u8, ((x + y) * 3) as u8]))
    }

    fn jpeg_avec_infos(o: u16) -> Vec<u8> {
        let mut base = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut base, 85).encode_image(&image_test()).unwrap();
        assert_eq!(&base[..2], &[0xFF, 0xD8]);
        let mut seg = |m: u8, d: &[u8]| -> Vec<u8> { [&[0xFF, m][..], &((d.len() + 2) as u16).to_be_bytes(), d].concat() };
        let exif = seg(0xE1, &[b"Exif\0\0".as_slice(), &exif_complet(o)].concat());
        let xmp = seg(0xE1, &[XMP_HDR, b"<x:xmpmeta>auteur</x:xmpmeta>"].concat());
        let com = seg(0xFE, b"commentaire prive");
        let iptc = seg(0xED, b"Photoshop 3.0\0iptc");
        let icc = seg(0xE2, &[b"ICC_PROFILE\0\x01\x01".as_slice(), &[7u8; 20]].concat());
        // SOI + (APP0 JFIF déjà ajouté par l'encodeur ? sinon rien) + nos segments + reste
        let mut out = vec![0xFF, 0xD8];
        out.extend(exif);
        out.extend(xmp);
        out.extend(com);
        out.extend(iptc);
        out.extend(icc);
        out.extend_from_slice(&base[2..]);
        out.extend_from_slice(b"donnees ajoutees apres le EOI");
        out
    }

    fn pixels(b: &[u8]) -> Vec<u8> {
        image::load_from_memory(b).unwrap().to_rgba8().into_raw()
    }

    #[test]
    fn jpeg_sans_recompression() {
        let src = jpeg_avec_infos(6);
        let f = analyse(&src).unwrap();
        assert_eq!(f.camera.as_deref(), Some("Canon EOS TEST"), "{f:?}");
        assert_eq!(f.software.as_deref(), Some("Logiciel secret"));
        assert_eq!(f.date.as_deref(), Some("2023:12:25 08:00:00").or(Some("2024:05:01 12:30:00")));
        assert_eq!(f.gps.as_deref(), Some("48.85660° N, 2.35220° E"));
        assert_eq!(f.orientation, 6);
        for k in ["xmp", "iptc", "commentaire", "apres"] {
            assert!(f.other.contains(&k), "{k} : {f:?}");
        }
        let out = strip(&src).unwrap();
        // plus rien, mais l'orientation reste
        let apres = analyse(&out).unwrap();
        assert!(apres.is_empty(), "{apres:?}");
        assert_eq!(apres.orientation, 6);
        // pixels identiques (pas de recompression) et profil de couleur gardé
        assert_eq!(pixels(&out), pixels(&src));
        assert!(out.windows(12).any(|w| w == b"ICC_PROFILE\0"));
        assert!(!out.windows(5).any(|w| w == b"Canon") && !out.windows(7).any(|w| w == b"prive"));
        // les octets de l'image elle-même sont repris tels quels
        let sos = |b: &[u8]| b.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        let eoi = |b: &[u8]| b.windows(2).rposition(|w| w == [0xFF, 0xD9]).unwrap() + 2;
        assert_eq!(&out[sos(&out)..], &src[sos(&src)..src.windows(2).position(|w| w == [0xFF, 0xD9]).unwrap() + 2]);
        let _ = eoi;
    }

    #[test]
    fn jpeg_orientation_normale_pas_de_exif() {
        let out = strip(&jpeg_avec_infos(1)).unwrap();
        assert!(!out.windows(6).any(|w| w == b"Exif\0\0"));
        assert!(analyse(&out).unwrap().is_empty());
    }

    #[test]
    fn png_sans_recompression() {
        let mut base = Vec::new();
        image_test().write_to(&mut std::io::Cursor::new(&mut base), image::ImageFormat::Png).unwrap();
        let ch = png_chunks(&base).unwrap();
        let (idat_at, _, _) = ch.iter().find(|c| c.0 == b"IDAT").map(|c| (c.1, 0, 0)).unwrap();
        let mut src = base[..idat_at].to_vec();
        png_chunk(b"eXIf", &exif_complet(3), &mut src);
        png_chunk(b"tEXt", b"Software\0Outil prive", &mut src);
        png_chunk(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x/>", &mut src);
        png_chunk(b"tIME", &[7, 232, 5, 1, 12, 30, 0], &mut src);
        png_chunk(b"iCCP", b"profil\0\0xx", &mut src);
        src.extend_from_slice(&base[idat_at..]);
        src.extend_from_slice(b"reste");
        let f = analyse(&src).unwrap();
        assert!(f.gps.is_some() && f.camera.is_some() && f.orientation == 3, "{f:?}");
        assert!(f.other.contains(&"xmp") && f.other.contains(&"apres"));
        let out = strip(&src).unwrap();
        let apres = analyse(&out).unwrap();
        assert!(apres.is_empty(), "{apres:?}");
        assert_eq!(apres.orientation, 3);
        assert_eq!(pixels(&out), pixels(&base));
        assert!(out.windows(4).any(|w| w == b"iCCP"));
        // les données de l'image (IDAT) sont reprises octet pour octet
        let idat = |b: &[u8]| png_chunks(b).unwrap().iter().filter(|c| c.0 == b"IDAT").map(|c| b[c.1..c.2].to_vec()).collect::<Vec<_>>();
        assert_eq!(idat(&out), idat(&base));
    }

    #[test]
    fn webp_sans_recompression() {
        let mut base = Vec::new();
        image::DynamicImage::ImageRgb8(image_test()).write_to(&mut std::io::Cursor::new(&mut base), image::ImageFormat::WebP).unwrap();
        // VP8X étendu + EXIF + XMP ajoutés à la main
        let (w, h) = (40u32 - 1, 30u32 - 1);
        let mut vp8x = vec![0u8; 10];
        vp8x[0] = 0x08 | 0x04;
        vp8x[4..7].copy_from_slice(&w.to_le_bytes()[..3]);
        vp8x[7..10].copy_from_slice(&h.to_le_bytes()[..3]);
        let chunk = |t: &[u8; 4], d: &[u8]| -> Vec<u8> {
            let mut v = t.to_vec();
            v.extend_from_slice(&(d.len() as u32).to_le_bytes());
            v.extend_from_slice(d);
            if d.len() % 2 == 1 {
                v.push(0);
            }
            v
        };
        let image_chunks = &base[12..];
        let mut body = b"WEBP".to_vec();
        body.extend(chunk(b"VP8X", &vp8x));
        body.extend_from_slice(image_chunks);
        body.extend(chunk(b"EXIF", &exif_complet(8)));
        body.extend(chunk(b"XMP ", b"<x/>"));
        let mut src = b"RIFF".to_vec();
        src.extend_from_slice(&(body.len() as u32).to_le_bytes());
        src.extend(body);
        let f = analyse(&src).unwrap();
        assert!(f.gps.is_some() && f.other.contains(&"xmp") && f.orientation == 8, "{f:?}");
        let out = strip(&src).unwrap();
        let apres = analyse(&out).unwrap();
        assert!(apres.is_empty() && apres.orientation == 8, "{apres:?}");
        assert_eq!(pixels(&out), pixels(&base));
        assert_eq!(u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize, out.len() - 8);
        assert!(!out.windows(4).any(|w| w == b"XMP "));
    }

    #[test]
    fn format_non_gere_et_fichiers_hostiles() {
        assert!(analyse(b"GIF89a....").is_err());
        assert!(strip(b"BM......").is_err());
        let src = jpeg_avec_infos(6);
        // tronqué à n'importe quelle longueur : jamais de panique
        for n in (0..src.len()).step_by(7) {
            let _ = analyse(&src[..n]);
            let _ = strip(&src[..n]);
        }
        let mut png = Vec::new();
        image_test().write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        for n in (0..png.len()).step_by(11) {
            let _ = analyse(&png[..n]);
            let _ = strip(&png[..n]);
        }
        // EXIF aux décalages absurdes
        let mut t = exif_complet(1);
        for b in t.iter_mut().skip(8) {
            *b = 0xFF;
        }
        let mut f = Found::default();
        exif_into(&t, &mut f);
    }

    #[test]
    fn fichier_copie_ou_remplace_et_relu() {
        let d = std::env::temp_dir().join(format!("viewer-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("photo.jpg");
        let src = jpeg_avec_infos(6);
        std::fs::write(&p, &src).unwrap();
        // copie à côté : l'original n'est pas touché
        let r = clean_file(&p, false, &|_| panic!("pas de sauvegarde pour une copie")).unwrap();
        let out = r.out.unwrap();
        assert_eq!(out.file_name().unwrap().to_string_lossy(), "photo (sans infos).jpg");
        assert_eq!(std::fs::read(&p).unwrap(), src);
        assert!(analyse(&std::fs::read(&out).unwrap()).unwrap().is_empty());
        // une seconde fois : jamais d'écrasement
        let r2 = clean_file(&p, false, &|_| Ok(())).unwrap();
        assert_ne!(r2.out.unwrap(), out);
        // remplacement : sauvegarde d'abord, puis le fichier est nettoyé
        let sauve = std::cell::Cell::new(false);
        let r3 = clean_file(&p, true, &|q| {
            assert_eq!(std::fs::read(q).unwrap(), src);
            sauve.set(true);
            Ok(())
        })
        .unwrap();
        assert!(sauve.get() && r3.out.as_deref() == Some(p.as_path()));
        assert!(analyse(&std::fs::read(&p).unwrap()).unwrap().is_empty());
        // déjà propre : rien n'est écrit
        let r4 = clean_file(&p, false, &|_| Ok(())).unwrap();
        assert!(r4.out.is_none() && r4.before.is_empty());
        // sauvegarde impossible : l'original reste intact
        let p2 = d.join("autre.jpg");
        std::fs::write(&p2, &src).unwrap();
        assert!(clean_file(&p2, true, &|_| Err("disque plein".into())).is_err());
        assert_eq!(std::fs::read(&p2).unwrap(), src);
        // aucun fichier temporaire ne traîne
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".viewer-tmp")));
        // format non géré
        std::fs::write(d.join("x.bmp"), b"BM1234").unwrap();
        assert!(clean_file(&d.join("x.bmp"), false, &|_| Ok(())).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
