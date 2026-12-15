//! Conversion d'un dossier entier : liste des fichiers (sous-dossiers en option), sortie dans un
//! dossier à part qui garde la structure, jamais d'écrasement, annulation entre deux fichiers,
//! bilan fichier par fichier.

use crate::convert::{self, Opts, Source, Target};
use crate::kind::{self, Kind};
use socle::tr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Au plus autant de fichiers listés (le reste est signalé).
pub const MAX_FICHIERS: usize = 50_000;
const PROFONDEUR: usize = 32;

pub struct Fichier {
    pub path: PathBuf,
    /// Dossier relatif à la racine (vide à la racine)
    pub rel: PathBuf,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Liste {
    pub fichiers: Vec<Fichier>,
    /// Fichiers que Viewer ne sait pas convertir (autres types, pages web)
    pub ignores: usize,
    pub tronquee: bool,
}

/// Liste les fichiers de `racine` (et des sous-dossiers si `recursif`). Les liens symboliques et
/// jonctions ne sont pas suivis ; le dossier `exclu` (la sortie) n'est pas parcouru.
pub fn lister(racine: &Path, recursif: bool, exclu: Option<&Path>) -> Liste {
    let mut l = Liste::default();
    let mut pile = vec![(racine.to_path_buf(), PathBuf::new(), 0usize)];
    while let Some((dir, rel, prof)) = pile.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut es: Vec<_> = rd.flatten().collect();
        es.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        let mut sous = Vec::new();
        for e in es {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_symlink() {
                continue;
            }
            if t.is_dir() {
                if recursif && prof < PROFONDEUR && exclu != Some(p.as_path()) {
                    sous.push((p.clone(), rel.join(e.file_name()), prof + 1));
                }
            } else if t.is_file() {
                if l.fichiers.len() >= MAX_FICHIERS {
                    l.tronquee = true;
                    continue;
                }
                if kind::par_defaut(&p) {
                    l.fichiers.push(Fichier { kind: kind::of(&p), path: p, rel: rel.clone() });
                } else {
                    l.ignores += 1;
                }
            }
        }
        pile.extend(sous.into_iter().rev());
    }
    l
}

/// Un fichier de ce type se convertit-il vers `t` dans un lot ? (pas de pages de PDF ni d'images
/// de vidéo « par surprise » quand on convertit un dossier de photos)
pub fn eligible(k: Kind, ext: &str, t: Target) -> bool {
    let ok = match t {
        Target::Png | Target::Jpg | Target::Webp | Target::Bmp | Target::Tiff | Target::Ico | Target::Gif => k == Kind::Image,
        Target::Mp3 | Target::Wav => matches!(k, Kind::Audio | Kind::Video),
        Target::Mp4 => k == Kind::Video,
        Target::Pdf => matches!(k, Kind::Image | Kind::Docx | Kind::Text),
        Target::Txt | Target::Md | Target::Html => matches!(k, Kind::Docx | Kind::Pdf | Kind::Text),
    };
    ok && convert::targets(k, ext).contains(&t)
}

/// Formats proposés pour cette liste, avec le nombre de fichiers concernés, du plus utile au moins utile.
pub fn formats(l: &Liste) -> Vec<(Target, usize)> {
    let mut v: Vec<(Target, usize)> = Vec::new();
    for f in &l.fichiers {
        let ext = kind::ext(&f.path);
        for t in convert::targets(f.kind, &ext) {
            if eligible(f.kind, &ext, t) {
                match v.iter_mut().find(|x| x.0 == t) {
                    Some(x) => x.1 += 1,
                    None => v.push((t, 1)),
                }
            }
        }
    }
    // à égalité, le PDF passe après les formats d'image (c'est rarement le premier choix pour un dossier)
    v.sort_by(|a, b| b.1.cmp(&a.1).then((a.0 == Target::Pdf).cmp(&(b.0 == Target::Pdf))));
    v
}

/// Dossier de sortie voisin du dossier source, jamais un dossier qui existe déjà :
/// « Photos (WEBP) », « Photos (WEBP) (2) »…
pub fn dossier_sortie(src: &Path, t: Target) -> PathBuf {
    let nom = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Viewer".into());
    let parent = src.parent().unwrap_or(src);
    let base = format!("{nom} ({})", t.label());
    let mut p = parent.join(&base);
    let mut i = 2;
    while p.exists() {
        p = parent.join(format!("{base} ({i})"));
        i += 1;
    }
    p
}

#[derive(Default, Debug)]
pub struct Bilan {
    pub convertis: usize,
    pub sorties: Vec<PathBuf>,
    pub echecs: Vec<(PathBuf, String)>,
    pub ignores: usize,
    pub annule: bool,
    pub racine: PathBuf,
}

/// État partagé avec l'interface pendant une conversion.
#[derive(Default)]
pub struct Avancement {
    pub fait: AtomicUsize,
    pub total: AtomicUsize,
    pub annuler: AtomicBool,
    pub bilan: Mutex<Option<Bilan>>,
}

/// Convertit les fichiers de `liste` vers `t` dans `sortie` (structure conservée).
/// `chaque` est appelé avec chaque fichier produit.
pub fn convertir(liste: &Liste, t: Target, sortie: &Path, opts: &Opts, av: &Avancement, chaque: &dyn Fn(&Path)) -> Bilan {
    let mut b = Bilan { racine: sortie.to_path_buf(), ignores: liste.ignores, ..Default::default() };
    let eligibles: Vec<&Fichier> = liste.fichiers.iter().filter(|f| eligible(f.kind, &kind::ext(&f.path), t)).collect();
    b.ignores += liste.fichiers.len() - eligibles.len();
    av.total.store(eligibles.len(), Ordering::Relaxed);
    for f in eligibles {
        if av.annuler.load(Ordering::Relaxed) {
            b.annule = true;
            break;
        }
        let dir = sortie.join(&f.rel);
        let r = std::fs::create_dir_all(&dir).map_err(|e| e.to_string()).and_then(|_| {
            let duration = if f.kind == Kind::Video { 1e9 } else { 0.0 };
            let src = Source { path: f.path.clone(), kind: f.kind, image: None, text: None, range: None, at: 0.0, duration, out_dir: Some(dir.clone()) };
            // un décodeur qui plante devient un échec de ce fichier, pas la fin du lot
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| convert::run(&src, t, opts, &|_| {}))).unwrap_or_else(|_| Err(tr!("erreur interne").into()))
        });
        match r {
            Ok(v) => {
                b.convertis += 1;
                for p in v {
                    chaque(&p);
                    b.sorties.push(p);
                }
            }
            Err(e) => b.echecs.push((f.path.clone(), e)),
        }
        av.fait.fetch_add(1, Ordering::Relaxed);
    }
    b
}

/// Lance la conversion dans un fil ; le bilan arrive dans `av.bilan`.
pub fn demarrer(liste: Liste, t: Target, sortie: PathBuf, opts: Opts, av: Arc<Avancement>, reveil: Arc<dyn Fn() + Send + Sync>) {
    std::thread::spawn(move || {
        crate::media::init_thread();
        let b = convertir(&liste, t, &sortie, &opts, &av, &|_| reveil());
        if let Ok(mut g) = av.bilan.lock() {
            *g = Some(b);
        }
        reveil();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arbre() -> PathBuf {
        let d = std::env::temp_dir().join(format!("viewer-lot-{}-{}", std::process::id(), std::thread::current().name().unwrap_or("t").replace("::", "-")));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        let img = image::RgbaImage::from_fn(20, 10, |x, y| image::Rgba([x as u8 * 10, y as u8 * 20, 7, 255]));
        for p in ["un.png", "a/deux.png", "a/b/trois.png", "page.html", "notes.xyz"] {
            if p.ends_with(".png") {
                img.save(d.join(p)).unwrap();
            } else {
                std::fs::write(d.join(p), "x").unwrap();
            }
        }
        std::fs::write(d.join("a/casse.png"), b"ceci n'est pas une image").unwrap();
        d
    }

    #[test]
    fn liste_avec_et_sans_sous_dossiers() {
        let d = arbre();
        let plat = lister(&d, false, None);
        assert_eq!(plat.fichiers.len(), 1, "un.png seulement");
        assert_eq!(plat.ignores, 2, "page.html et notes.xyz");
        let tout = lister(&d, true, None);
        assert_eq!(tout.fichiers.len(), 4);
        assert!(tout.fichiers.iter().any(|f| f.rel == Path::new("a").join("b")));
        // le dossier de sortie n'est pas parcouru
        let sortie = d.join("a");
        assert_eq!(lister(&d, true, Some(&sortie)).fichiers.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn conversion_structure_bilan_sans_ecrasement() {
        let d = arbre();
        let l = lister(&d, true, None);
        assert!(formats(&l).iter().any(|(t, n)| *t == Target::Webp && *n == 4));
        let sortie = dossier_sortie(&d, Target::Webp);
        assert!(sortie.parent() == d.parent() && !sortie.exists());
        let av = Avancement::default();
        let b = convertir(&l, Target::Webp, &sortie, &Opts::default(), &av, &|_| {});
        assert_eq!(b.convertis, 3, "{b:?}");
        assert_eq!(b.echecs.len(), 1, "le faux PNG est un échec, pas la fin du lot : {b:?}");
        assert!(b.echecs[0].0.ends_with("casse.png"));
        assert!(sortie.join("un.webp").is_file() && sortie.join("a/deux.webp").is_file() && sortie.join("a/b/trois.webp").is_file());
        assert_eq!(av.fait.load(Ordering::Relaxed), 4);
        // les originaux n'ont pas bougé et rien n'a été écrit à côté d'eux
        assert!(!d.join("un.webp").exists() && d.join("un.png").is_file());
        // deuxième passage : un autre dossier de sortie, rien d'écrasé
        let sortie2 = dossier_sortie(&d, Target::Webp);
        assert_ne!(sortie2, sortie);
        // et même dans le même dossier de sortie, les fichiers existants sont gardés
        let b2 = convertir(&l, Target::Webp, &sortie, &Opts::default(), &Avancement::default(), &|_| {});
        assert_eq!(b2.convertis, 3);
        assert!(sortie.join("un (2).webp").is_file());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&sortie);
    }

    #[test]
    fn annulation_entre_deux_fichiers() {
        let d = arbre();
        let l = lister(&d, true, None);
        let sortie = dossier_sortie(&d, Target::Png);
        let av = Avancement::default();
        av.annuler.store(true, Ordering::Relaxed);
        let b = convertir(&l, Target::Jpg, &sortie, &Opts::default(), &av, &|_| {});
        assert!(b.annule && b.convertis == 0 && !sortie.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pas_de_surprise_de_type() {
        // un dossier de photos converti en WEBP ne prend ni PDF ni vidéo
        assert!(eligible(Kind::Image, "png", Target::Webp));
        assert!(!eligible(Kind::Pdf, "pdf", Target::Webp));
        assert!(!eligible(Kind::Video, "mp4", Target::Png));
        assert!(!eligible(Kind::Image, "webp", Target::Webp));
        assert!(eligible(Kind::Video, "mp4", Target::Mp3));
    }
}
