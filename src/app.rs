use crate::convert::{self, Opts, Source, Target};
use crate::docx::{self, Block};
use crate::kind::{self, Kind, hms};
use crate::media::Player;
use crate::pdf::{self, PdfWorker};
use crate::theme::{self, Palette};
use socle::theme::Habillage;
use crate::winx;
use socle::tr;

#[path = "app_ui.rs"]
mod ui;
#[path = "commands.rs"]
mod commands;
#[path = "dialogues.rs"]
mod dialogues;
#[path = "app_b.rs"]
mod table;

use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Frame, Key, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextFormat, TextureHandle, TextureOptions, Ui, Vec2, pos2, text::LayoutJob, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// ---------------------------------------------------------------------------
// Réglages persistants

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Ancien thème (avant la v0.6) : converti une fois en `apparence.theme`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    pub recents: Vec<String>,
    pub positions: HashMap<String, f64>,
    pub window: Option<(f32, f32)>,
    pub volume: Option<f64>,
    /// Vrai = ne pas vérifier les mises à jour au démarrage
    pub no_auto_update: bool,
    /// Dernière vérification (secondes Unix)
    pub last_update_check: u64,
    /// Dernier usage (secondes Unix) de chaque position de reprise
    pub positions_used: HashMap<String, u64>,
    /// Commandes récentes de la palette Ctrl+K (en tête de liste)
    pub palette_recent: Vec<String>,
    /// Recherches récentes (autocomplétion des champs Ctrl+F)
    pub search_history: socle::autocomplete::History,
    /// Langue de l'interface ("fr", "en") ; "" = celle de Windows
    pub langue: String,
    /// Apparence (thème, fond, verre, accent) ; `None` = celle du lecteur (A : fond net sans
    /// verre, B : fond flou ; accent ambre)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apparence: Option<socle::theme::Apparence>,
    /// Raccourcis changés par l'utilisateur : identifiant → touches (« » = aucun). Absent = celui
    /// par défaut (les réglages d'avant la v0.6.1 n'en ont pas : rien à convertir).
    pub raccourcis: std::collections::BTreeMap<String, String>,
}

/// Raccourcis réglables du lecteur (Réglages › Raccourcis) : (identifiant, nom, défaut).
/// Les touches de structure restent fixes : flèches, Début, PgPréc / PgSuiv, Échap, Entrée,
/// Ctrl+Tab, Ctrl+K, F1, F11, Ctrl+S, + − 0 1, K et [ ] (doublons de Espace, I et O).
pub fn raccourcis_lecteur(s: &Settings) -> Vec<socle::ui::raccourcis::Entree> {
    use egui::{Key as K, Modifiers as M};
    use socle::ui::raccourcis::{Entree, Raccourci};
    let maj = M::SHIFT;
    let defauts: [(&str, &str, M, K); 23] = [
        ("table", tr!("Retoucher, convertir (B) / regarder (A)"), M::NONE, K::T),
        ("epuree", tr!("Vue épurée"), M::NONE, K::Tab),
        ("plein", tr!("Plein écran"), M::NONE, K::F),
        ("ouvrir", tr!("Ouvrir un fichier…"), M::COMMAND, K::O),
        ("fermer", tr!("Fermer l'onglet"), M::COMMAND, K::W),
        ("annuler", tr!("Annuler la modification"), M::COMMAND, K::Z),
        ("lecture", tr!("Lecture / pause"), M::NONE, K::Space),
        ("recul10", tr!("Reculer de 10 s"), M::NONE, K::J),
        ("avance10", tr!("Avancer de 10 s"), M::NONE, K::L),
        ("imgprec", tr!("Image vidéo précédente"), M::NONE, K::Comma),
        ("imgsuiv", tr!("Image vidéo suivante"), M::NONE, K::Period),
        ("debut", tr!("Début de la coupe ici"), M::NONE, K::I),
        ("fin", tr!("Fin de la coupe ici"), M::NONE, K::O),
        ("toutgarder", tr!("Tout garder (annuler la sélection)"), M::NONE, K::X),
        ("capture", tr!("Capturer l'image en PNG"), M::NONE, K::C),
        ("soustitres", tr!("Sous-titres oui / non"), M::NONE, K::V),
        ("stmoins", tr!("Sous-titres plus tôt"), M::NONE, K::G),
        ("stplus", tr!("Sous-titres plus tard"), M::NONE, K::H),
        ("fortsuiv", tr!("Point fort suivant"), M::NONE, K::N),
        ("fortprec", tr!("Point fort précédent"), maj, K::N),
        ("exporter", tr!("Exporter ce moment (±10 s)"), M::NONE, K::E),
        ("pivoterd", tr!("Pivoter à droite"), M::NONE, K::R),
        ("pivoterg", tr!("Pivoter à gauche"), maj, K::R),
    ];
    defauts
        .into_iter()
        .map(|(id, nom, m, k)| {
            let mut e = Entree::new(id, nom, Some(Raccourci::new(m, k)));
            if let Some(t) = s.raccourcis.get(id) {
                e.raccourci = Raccourci::lire(t);
            }
            e
        })
        .collect()
}

/// Identifiants des raccourcis réglables (chaînes statiques pour `keys`).
const ID_TOUCHES: [&str; 23] = [
    "table", "epuree", "plein", "ouvrir", "fermer", "annuler", "lecture", "recul10", "avance10", "imgprec", "imgsuiv", "debut", "fin", "toutgarder", "capture",
    "soustitres", "stmoins", "stplus", "fortsuiv", "fortprec", "exporter", "pivoterd", "pivoterg",
];

/// Accent des maquettes : ambre pour A (regarder) ; B (retoucher) passe au rouge tant que
/// l'utilisateur garde cet accent.
pub const ACCENT_A: u32 = 0xE8A33D;
pub const ACCENT_B: u32 = 0xE5533C;

/// Apparence par défaut du lecteur : A sur le fond d'écran net, verre invisible (aucun panneau,
/// texte détouré) ; B (« table ») sur le même fond, flou, avec un verre lisible.
pub fn apparence_lecteur() -> socle::theme::Apparence {
    use socle::theme::fond::{Cadrage, Fond, Source};
    let a = Fond { source: Source::FondWindows, flou: 0.0, voile: 0.32, verre: 0.0, exact: true, flou_verre: 0.0, cadrage: Cadrage::Remplir, ancre: [0.5, 0.5] };
    let b = Fond { flou: 0.3, voile: 0.18, verre: 0.55, exact: false, flou_verre: 1.0, ..a.clone() };
    let mut vues = std::collections::BTreeMap::new();
    vues.insert("table".to_string(), b);
    socle::theme::Apparence { fond: Some(a), vues, accent: socle::theme::ModeAccent::Perso(ACCENT_A), ..Default::default() }
}

impl Settings {
    /// Réglages de l'utilisateur ; en mode discret (tests), ceux par défaut : une capture ne
    /// montre jamais ses fichiers récents.
    pub fn load() -> Settings {
        if crate::discret() { Settings::default() } else { socle::settings::load(crate::app_name()) }
    }
    pub fn save(&self) {
        if !crate::discret() {
            let _ = socle::settings::save(crate::app_name(), self);
        }
    }
}

// ---------------------------------------------------------------------------
// Onglets et vues

/// Largeur (pixels) des vignettes de pages PDF : en dessous, une page rendue va dans `mini`.
const MINI_PAGE: u32 = 96;

struct ImgV {
    img: image::RgbaImage,
    orig: (u32, u32),
    tex: Option<TextureHandle>,
    dirty: bool,
    zoom: Option<f32>,
    crop: bool,
    crop_rect: Option<(Pos2, Pos2)>,
    undo: Vec<(image::RgbaImage, String)>,
    history: Vec<String>,
    frames: usize,
    /// GIF animé : images + durée (s) ; textures créées au premier affichage.
    anim: Vec<(ColorImage, f32)>,
    anim_tex: Vec<TextureHandle>,
    anim_t0: Instant,
    /// Chargement en arrière-plan : aperçu réduit d'abord, pleine définition ensuite
    pending: Option<Receiver<ImgMsg>>,
    /// Vrai quand `img` est en pleine définition (les modifications attendent ce moment)
    full: bool,
    /// Annule le décodage si l'onglet disparaît
    _load: crate::moments::CancelOnDrop,
    /// Image d'affichage déjà prête pour la texture (≤ 2560 px, préparée dans le fil),
    /// absente après une modification
    disp: Option<ColorImage>,
    /// Petite copie (≤ 480 px) : fond flou de A sous la photo
    fond_img: Option<Arc<image::RgbaImage>>,
}

impl ImgV {
    /// Taille affichée : réelle une fois chargée (modifications comprises), d'origine pendant le chargement.
    fn dims(&self) -> (u32, u32) {
        if self.full { self.img.dimensions() } else { self.orig }
    }
}

enum ImgMsg {
    Preview(ColorImage, (u32, u32)),
    Full(image::RgbaImage, ColorImage, Vec<(ColorImage, f32)>),
    /// petite copie pour le fond de A, envoyée après l'image (ne la retarde pas)
    Fond(image::RgbaImage),
    Err(String),
}

/// Image prête pour une texture, réduite à 2560 px au plus (préparée hors du fil d'affichage).
fn display_copy(img: &image::RgbaImage) -> ColorImage {
    let m = img.width().max(img.height());
    if m > 2560 {
        let k = 2560.0 / m as f32;
        let r = image::imageops::resize(img, ((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle);
        ColorImage::from_rgba_unmultiplied([r.width() as usize, r.height() as usize], r.as_raw())
    } else {
        ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
    }
}

/// Décode une image dans un fil : aperçu rapide (gros JPEG), puis pleine définition
/// et copie réduite pour l'écran.
fn spawn_image_load(path: PathBuf, wake: Arc<dyn Fn() + Send + Sync>, cancel: socle::Cancel) -> Receiver<ImgMsg> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ext = kind::ext(&path);
        let big = std::fs::metadata(&path).map(|m| m.len() > 300_000).unwrap_or(false);
        if big && matches!(ext.as_str(), "jpg" | "jpeg" | "jfif" | "heic" | "heif" | "avif" | "tif" | "tiff") {
            if let Ok((img, orig)) = crate::wic::decode_scaled(&path.to_string_lossy(), 2560) {
                if orig.0.max(orig.1) > 2560 {
                    let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    let _ = tx.send(ImgMsg::Preview(ci, orig));
                    wake();
                }
            }
        }
        match crate::wic::open_any_with(&path, &cancel) {
            Ok(img) => {
                let disp = display_copy(&img);
                let anim = if ext == "gif" { load_gif(&path) } else { Vec::new() };
                let k = 480.0 / img.width().max(img.height()).max(1) as f32;
                let (w, h) = (((img.width() as f32 * k.min(1.0)) as u32).max(1), ((img.height() as f32 * k.min(1.0)) as u32).max(1));
                let petite = if k < 1.0 { Some(image::imageops::thumbnail(&img, w, h)) } else { None };
                let petite = petite.unwrap_or_else(|| img.clone());
                let _ = tx.send(ImgMsg::Full(img, disp, anim));
                wake();
                let _ = tx.send(ImgMsg::Fond(petite));
            }
            Err(e) => {
                let _ = tx.send(ImgMsg::Err(e));
            }
        }
        wake();
    });
    rx
}

struct TxtV {
    text: String,
    saved: String,
    lang: String,
    wrap: bool,
    /// Encodage et fins de ligne d'origine, remis tels quels à l'enregistrement
    enc: crate::textdoc::Enc,
    eol: crate::textdoc::Eol,
    /// Taille et date du fichier à l'ouverture (ou au dernier enregistrement)
    stamp: Option<crate::textdoc::Stamp>,
    truncated: bool,
    ed: crate::editor::EditState,
}

struct PdfV {
    w: PdfWorker,
    pages: u32,
    sizes: Vec<(f32, f32)>,
    tex: HashMap<u32, (u32, TextureHandle)>,
    pending: HashSet<(u32, u32)>,
    page: u32,
    zoom: f32,
    err: Option<String>,
    scroll_to: Option<u32>,
    /// Texte des pages (extrait à la demande) et recherche
    texts: Option<Vec<String>>,
    texts_rx: Option<Receiver<Result<Vec<String>, String>>>,
    find_open: bool,
    find: String,
    find_hit: usize,
    focus_find: bool,
    /// Autocomplétion du champ de recherche
    sac: crate::editor::SearchAc,
    /// Page dont copier le texte dès qu'il est extrait (fil)
    copy_page: Option<u32>,
    /// Vignettes des pages (bande de A), rendues petites par le même fil
    mini: HashMap<u32, TextureHandle>,
}

struct MedV {
    p: Option<Player>,
    err: Option<String>,
    peaks: Option<Vec<f32>>,
    peaks_rx: Option<Receiver<Vec<f32>>>,
    restore: Option<f64>,
    autoplay: bool,
    /// Vignettes de la frise de montage (remplies en arrière-plan)
    thumbs: Vec<Option<TextureHandle>>,
    thumbs_rx: Option<Receiver<(usize, image::RgbaImage)>>,
    thumbs_started: bool,
    loop_sel: bool,
    /// Dernière image vidéo (taille d'affichage), rectangle d'affichage (points), taille voulue (pixels)
    frame: Option<(u32, u32, Vec<u32>)>,
    vrect: Option<Rect>,
    want: (u32, u32),
    /// Sous-fenêtre où la carte graphique affiche la vidéo
    vw: Option<crate::vidwin::VideoWindow>,
    /// Sous-titres (nom du fichier, répliques), affichés ?, décalage (s), zone à l'écran
    subs: Option<(String, Vec<crate::subs::Cue>)>,
    subs_on: bool,
    sub_offset: f64,
    sub_rect: Option<Rect>,
    /// L1 : recherche d'une phrase dans les sous-titres (Ctrl+F) : barre ouverte, saisie,
    /// instants trouvés (recalculés quand la saisie change), autocomplétion
    sfind_open: bool,
    sfind: String,
    sfind_hits: Vec<f64>,
    sfind_last: String,
    sfind_focus: bool,
    sac: crate::editor::SearchAc,
    /// L2 : points forts (montées du son) calculés en arrière-plan, annulés à la fermeture
    moments: Option<Vec<crate::moments::Moment>>,
    moments_rx: Option<Receiver<Vec<crate::moments::Moment>>>,
    moments_job: Option<crate::moments::CancelOnDrop>,
    /// Annule le calcul de la forme d'onde si l'onglet se ferme
    _peaks_job: crate::moments::CancelOnDrop,
    /// Une image de la vidéo (vignette) : fond flou de A autour de la vidéo
    fond_img: Option<Arc<image::RgbaImage>>,
    /// Affichage GPU direct en pause : l'image arrêtée, décodée dans un fil, remplace la
    /// sous-fenêtre vidéo (l'interface de A se pose alors dessus sans découpe). (instant, w, h, pixels)
    still: Option<(f64, u32, u32, Vec<u32>)>,
    still_job: Option<(f64, (u32, u32), Receiver<(u32, u32, Vec<u32>)>)>,
}

enum View {
    Image(Box<ImgV>),
    Text(Box<TxtV>),
    Pdf(Box<PdfV>),
    Docx(Vec<Block>),
    /// Document Word en cours de lecture (fil)
    DocxLoading(Receiver<Result<Vec<Block>, String>>),
    Media(Box<MedV>),
    Error(String),
}

struct Tab {
    id: u64,
    path: PathBuf,
    kind: Kind,
    size: u64,
    modified: Option<std::time::SystemTime>,
    view: View,
    sel: (Option<f64>, Option<f64>),
    confirm_close: bool,
    /// Fichiers voisins (date du dossier, liste) pour PgPréc / PgSuiv
    nb: Option<(Option<std::time::SystemTime>, Arc<Vec<PathBuf>>)>,
}

impl Tab {
    fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
    fn dirty(&self) -> bool {
        match &self.view {
            View::Text(t) => t.text != t.saved,
            View::Image(i) => !i.history.is_empty(),
            _ => false,
        }
    }
    fn range(&self) -> Option<(f64, f64)> {
        match self.sel {
            (Some(a), Some(b)) if b > a => Some((a, b)),
            _ => None,
        }
    }
    fn player(&mut self) -> Option<&mut Player> {
        match &mut self.view {
            View::Media(m) => m.p.as_mut(),
            _ => None,
        }
    }
}

/// Format de l'extrait (bouton à côté de « Extraire ») : copie sans réencodage (MP3, vidéo),
/// coupe à l'image près (vidéo), ou conversion de la plage vers un format.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Extrait {
    Copie,
    Precis,
    Vers(Target),
}

struct Job {
    label: String,
    progress: Arc<AtomicU32>,
    done: Arc<Mutex<Option<Result<Vec<PathBuf>, String>>>>,
}

pub struct App {
    pub s: Settings,
    pub pal: Palette,
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    pub panels: bool,
    pub want_fullscreen: Option<bool>,
    pub fullscreen: bool,
    /// Habillage du socle : thème, fond, verre, accent, onglet Apparence
    pub hab: Habillage,
    /// B « Table » (retoucher, convertir, planche contact) ; sinon A « Onde » (regarder)
    pub table: bool,
    /// Fenêtre Réglages (Apparence + lecteur) ouverte
    reglages: bool,
    /// Taille de la fenêtre en pixels (préparation du fond tiré du contenu), et dernier changement
    pub px: (u32, u32),
    px_vu: ((u32, u32), Instant),
    /// Fond tiré du contenu (image, vidéo) : clé du fond imposé, travail en cours
    fond_cle: Option<FondCle>,
    fond_rx: Option<(FondCle, Receiver<socle::theme::fond::Calques>, socle::Cancel)>,
    /// Vignettes du dossier (bande de A, planche contact de B)
    planche: Option<table::Planche>,
    /// Tailles des fichiers voisins (liste du dossier)
    tailles: HashMap<PathBuf, u64>,
    /// Proportion du rognage (index dans `table::RATIOS`)
    ratio: usize,
    extrait: Extrait,
    target: Option<Target>,
    opts: Opts,
    batch: bool,
    job: Option<Job>,
    last_out: Vec<PathBuf>,
    /// Messages éphémères (socle) : dans la barre d'état, ou en bulle en vue épurée
    pub(crate) toasts: socle::ui::Toasts,
    pub drag_out: Option<Vec<PathBuf>>,
    pub drop_hover: bool,
    wake: Arc<dyn Fn() + Send + Sync>,
    last_move: Instant,
    pub title: String,
    /// Compteur d'images vidéo nouvelles (mesure de fluidité)
    pub video_frames: u64,
    /// Fenêtre principale (parent des sous-fenêtres vidéo)
    pub parent_hwnd: Option<isize>,
    /// Zones d'interface posées sur la vidéo (barre du haut, toasts, menus), en points
    occl: Vec<Rect>,
    /// Zones sur fond opaque (éditeur, page Word) : leur texte n'est pas détouré
    pub nets: Vec<Rect>,
    /// Commandes de A affichées à la dernière image (une vidéo en lecture les cache)
    chrome: bool,
    /// Images dessinées (la 1re ne lit pas le dossier : liste et bande arrivent à la 2e)
    dessins: u64,
    /// Raccourcis réglables (rebâtis quand la langue ou les réglages changent)
    pub(crate) touches: Vec<socle::ui::raccourcis::Entree>,
    touches_cle: (&'static str, std::collections::BTreeMap<String, String>),
    /// Mise à jour disponible (bandeau), vérification en cours, installation en cours
    update: Option<crate::update::Release>,
    upd_rx: Option<Receiver<(bool, Result<Option<crate::update::Release>, String>)>>,
    upd_hidden: bool,
    /// Fenêtres « Supprimer les infos » et « Convertir un dossier »
    infos: Option<dialogues::InfosDlg>,
    lot: Option<dialogues::LotDlg>,
    modale_test: bool,
    upd_installing: bool,
    /// Demande de fermeture (après installation d'une mise à jour)
    pub want_exit: bool,
    /// Fermeture de la fenêtre déjà refusée une fois à cause de modifications non enregistrées
    quit_warned: bool,
    last_disk_check: Instant,
    /// Aperçu rapide en cours (Espace dans l'Explorateur) : Échap le referme
    preview: Option<Preview>,
    /// Palette de commandes Ctrl+K et aide F1 (socle)
    palette: socle::ui::Palette,
    help_open: bool,
    /// Instance dédiée à l'aperçu (lancée par --apercu) : un seul fichier à la fois
    pub preview_only: bool,
    /// Une vidéo a été ouverte : le pilote graphique est chargé dans le processus (≈ 90 Mo
    /// que Windows ne rend jamais) → l'instance d'aperçu se recycle en se cachant.
    pub video_used: bool,
    /// Aperçu refermé : masquer la fenêtre (plus d'onglet) ou la réduire ; l'instance reste prête
    pub want_hide: bool,
    /// Écriture différée des réglages (2 s après un changement, sur un fil), et dernier état écrit
    saver: socle::settings::Saver,
    saved: Settings,
}

/// État à rétablir quand l'aperçu rapide se ferme.
/// Fond imposé : onglet, taille de la fenêtre, thème.
#[derive(Clone, Copy, PartialEq, Debug)]
struct FondCle {
    tab: u64,
    /// image utilisée (une vignette plus représentative peut remplacer la première)
    img: usize,
    w: u32,
    h: u32,
    sombre: bool,
}

struct Preview {
    path: PathBuf,
    /// Faux si le fichier était déjà ouvert : Échap ne ferme alors pas son onglet
    own_tab: bool,
    prev_active: usize,
    prev_panels: bool,
    /// La fenêtre était cachée ou réduite avant l'aperçu : elle le redevient
    hide_after: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, mut s: Settings) -> App {
        // Gras pour les titres (Word, Markdown, sous-titres) ; pas d'emoji (13 Mo de RAM).
        // Segoe UI Black pour les titres et compteurs d'affiche de A.
        theme::install_fonts_with(ctx, theme::FontOptions { bold: true, ..Default::default() });
        if !crate::discret() {
            std::thread::spawn(crate::moments::prune_cache);
        }
        // Ancien bouton soleil / lune : « sombre » devient le thème choisi ; « clair » était le
        // défaut, il laisse le thème suivre Windows.
        if s.dark.take() == Some(true) {
            s.apparence.get_or_insert_with(apparence_lecteur).theme.get_or_insert(socle::theme::ModeTheme::Sombre);
        }
        let mut app = s.apparence.clone().unwrap_or_else(apparence_lecteur);
        crate::fond_de_test(&mut app);
        let mut hab = Habillage::new(ctx, socle::theme::identite::LECTEUR, app, theme::system_dark(ctx));
        if crate::app_name() == "lecteur-universel" {
            hab.set_dossier_cache("LecteurUniversel"); // ancien nom gardé pour cette session
        }
        if crate::discret() {
            // règle n° 0 : rien dans les vrais dossiers (fonds, thèmes partagés, niveau du Centre)
            if std::env::var_os("SOCLE_RENOMMAGE").is_none() {
                hab.set_dossier_cache("ViewerTest");
            }
            let tmp = std::env::temp_dir().join("ViewerTest");
            hab.set_dossier_socle(tmp.join("Socle"));
            hab.set_fichier_centre(tmp.join("niveau-ecran.txt"));
        }
        let pal = *hab.palette();
        let c2 = ctx.clone();
        App {
            hab,
            table: false,
            reglages: false,
            px: (1280, 800),
            px_vu: ((1280, 800), Instant::now()),
            fond_cle: None,
            fond_rx: None,
            planche: None,
            tailles: HashMap::new(),
            ratio: 0,
            extrait: Extrait::Copie,
            panels: true,
            pal,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            want_fullscreen: None,
            fullscreen: false,
            target: None,
            opts: Opts::default(),
            batch: false,
            job: None,
            last_out: Vec::new(),
            toasts: socle::ui::Toasts::default(),
            drag_out: None,
            drop_hover: false,
            wake: Arc::new(move || c2.request_repaint()),
            last_move: Instant::now(),
            video_frames: 0,
            parent_hwnd: None,
            occl: Vec::new(),
            nets: Vec::new(),
            chrome: true,
            dessins: 0,
            touches: Vec::new(),
            touches_cle: ("", std::collections::BTreeMap::new()),
            update: None,
            upd_rx: None,
            upd_hidden: false,
            infos: None,
            lot: None,
            modale_test: false,
            upd_installing: false,
            want_exit: false,
            quit_warned: false,
            last_disk_check: Instant::now(),
            preview: None,
            palette: { let mut pl = socle::ui::Palette::default(); pl.recent = s.palette_recent.clone(); pl },
            help_open: false,
            preview_only: false,
            video_used: false,
            want_hide: false,
            // écrit 300 ms après le dernier changement, au plus tard 2 s après le premier
            saver: socle::settings::Saver::debounced(std::time::Duration::from_millis(300), std::time::Duration::from_secs(2)),
            saved: s.clone(),
            title: "Viewer".into(),
            s,
        }
    }

    /// Vérification des mises à jour en arrière-plan. `manual` : affiche le résultat même si à jour.
    pub fn check_updates(&mut self, manual: bool) {
        if self.upd_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send((manual, crate::update::check()));
            wake();
        });
        self.upd_rx = Some(rx);
        self.s.last_update_check = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    }

    /// Au démarrage : au plus une vérification par 24 h (sauf si désactivé ou en mode test).
    pub fn auto_update_check(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let test = std::env::var("LECTEUR_SHOT").is_ok() || std::env::var("LECTEUR_SOLO").is_ok();
        if !self.s.no_auto_update && !test && now.saturating_sub(self.s.last_update_check) >= 24 * 3600 {
            self.check_updates(false);
        }
    }

    fn install_update(&mut self) {
        let Some(r) = self.update.clone() else { return };
        self.upd_installing = true;
        self.start_job(tr!("Mise à jour v{v}", v = r.version), move |pr| crate::update::install(&r, pr).map(|p| vec![p]));
    }

    /// Réglages de test (captures automatiques) : LECTEUR_DARK=0|1, LECTEUR_TABLE (mode B),
    /// LECTEUR_SCENE=crop|reglages|palette.
    pub fn test_env(&mut self, ctx: &egui::Context) {
        if let Ok(d) = std::env::var("LECTEUR_DARK") {
            self.hab.set_mode_theme(ctx, if d == "1" { socle::theme::ModeTheme::Sombre } else { socle::theme::ModeTheme::Clair });
            let _ = self.hab.modifie();
        }
        if std::env::var_os("LECTEUR_TABLE").is_some() {
            self.set_table(true);
        }
        match std::env::var("LECTEUR_SCENE").as_deref() {
            Ok("crop") => {
                self.set_table(true);
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = true;
                }
                self.ratio = 3;
            }
            Ok("reglages") => self.reglages = true,
            Ok("palette") => self.palette.open(),
            _ => {}
        }
    }

    /// Après la 1re image : Segoe UI Black pour les titres d'affiche (lue sur disque à ce moment).
    pub fn installer_affiche(&self, ctx: &egui::Context) {
        if !ui::AFFICHE.load(Ordering::Relaxed) && theme::install_display(ctx) {
            ui::AFFICHE.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    }

    /// La fenêtre Réglages est ouverte (une image déposée y devient le fond, pas un onglet).
    pub fn reglages_ouverts(&self) -> bool {
        self.reglages
    }

    /// Passe en B « Table » (retoucher) ou revient en A « Onde » (regarder).
    pub fn set_table(&mut self, on: bool) {
        self.table = on;
        self.hab.vue(if on { "table" } else { "" });
    }

    /// Image vidéo à recopier dans la fenêtre : (rectangle en points, largeur, hauteur, pixels).
    /// En affichage direct (GPU), pixels vides : la zone est seulement laissée libre.
    pub fn video_blit(&self) -> Option<(Rect, u32, u32, &[u32])> {
        match &self.tabs.get(self.active)?.view {
            View::Media(m) => {
                let r = m.vrect?;
                if m.p.as_ref().is_some_and(|p| p.hw_render) {
                    return Some(match &m.still {
                        Some((_, w, h, px)) => (r, *w, *h, px.as_slice()),
                        None => (r, 0, 0, &[]),
                    });
                }
                let (w, h, px) = m.frame.as_ref()?;
                Some((r, *w, *h, px.as_slice()))
            }
            _ => None,
        }
    }

    /// Statistiques de l'onglet vidéo actif : (affichage direct ?, images affichées, abandonnées).
    pub fn video_stats(&self) -> Option<(bool, u64, u64)> {
        match &self.tabs.get(self.active)?.view {
            View::Media(m) => m.p.as_ref().map(|p| {
                let (r, d) = p.stats();
                (p.hw_render, r, d)
            }),
            _ => None,
        }
    }

    /// Place / masque les sous-fenêtres vidéo (après chaque image d'interface).
    pub fn sync_video(&mut self, ppp: f32) {
        let px = |r: &Rect| ((r.left() * ppp).round() as i32, (r.top() * ppp).round() as i32, (r.width() * ppp).round() as i32, (r.height() * ppp).round() as i32);
        let cuts: Vec<(i32, i32, i32, i32)> = self.occl.iter().map(px).collect();
        let active = self.active;
        let hide_all = self.drop_hover;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let View::Media(m) = &mut t.view {
                let Some(vw) = m.vw.as_mut() else { continue };
                match (i == active && !hide_all && m.still.is_none(), m.vrect) {
                    (true, Some(r)) => {
                        let r = px(&r);
                        let mut cuts = cuts.clone();
                        if let Some(sr) = m.sub_rect {
                            cuts.push(px(&sr));
                        }
                        if vw.place(r, &cuts) {
                            if let Some(p) = &m.p {
                                p.set_output(r.2, r.3);
                            }
                        }
                    }
                    _ => vw.hide(),
                }
            }
        }
    }

    /// Captures : une conversion (ou un autre travail de fond) est en cours.
    #[cfg(feature = "capture")]
    pub fn travail_en_cours(&self) -> bool {
        self.job.is_some()
    }

    /// État de l'onglet actif (mode test) : type + détails, ou ERREUR.
    pub fn status_line(&self) -> String {
        let Some(t) = self.tabs.get(self.active) else { return "accueil".into() };
        let d = match &t.view {
            View::Error(e) => return format!("ERREUR {e}"),
            View::Image(v) => format!("{}x{} images={}{}", v.dims().0, v.dims().1, v.frames, if v.full { "" } else { " (chargement)" }),
            View::Text(v) => format!("{} lignes", v.text.lines().count()),
            View::Docx(b) => format!("{} blocs", b.len()),
            View::DocxLoading(_) => "lecture".into(),
            View::Pdf(v) => match &v.err {
                Some(e) => return format!("ERREUR {e}"),
                None => format!("{} pages, {} rendues", v.pages, v.tex.len()),
            },
            View::Media(m) => match (&m.err, &m.p) {
                (Some(e), _) => return format!("ERREUR {e}"),
                (None, Some(p)) => format!(
                    "durée {:.1}s video={} {}x{} t={:.1} image={} gpu={} arret={} vrect={:?} lecture={}",
                    p.duration,
                    p.has_video,
                    p.size.0,
                    p.size.1,
                    p.time(),
                    m.frame.is_some(),
                    p.hw_render,
                    m.still.is_some(),
                    m.vrect.map(|r| (r.left().round(), r.top().round(), r.right().round(), r.bottom().round())),
                    p.playing()
                ),
                _ => "ERREUR pas de lecteur".into(),
            },
        };
        format!("OK {} {d}", kind::label(t.kind))
    }

    fn say(&mut self, msg: impl Into<String>, err: bool) {
        if err {
            self.toasts.error(msg);
        } else {
            self.toasts.ok(msg);
        }
    }

    // ---------- Ouverture ----------

    pub fn open_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        for p in paths {
            let p = std::path::absolute(&p).map(|a| PathBuf::from(a.to_string_lossy().replace('/', "\\"))).unwrap_or(p);
            if p.is_dir() {
                // un dossier glissé (ou donné en argument) : conversion de tout son contenu
                self.ouvrir_lot(p);
                continue;
            }
            if matches!(kind::ext(&p).as_str(), "srt" | "vtt") && self.attach_subs(&p) {
                continue;
            }
            if let Some(i) = self.tabs.iter().position(|t| t.path == p) {
                self.active = i;
                continue;
            }
            let tab = self.load(ctx, p, true);
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
        self.target = None;
        self.last_out.clear();
    }

    /// Aperçu rapide : ouvre le fichier en vue épurée ; Échap (ou Espace hors vidéo) le referme
    /// et rend la main à l'Explorateur. Un nouvel aperçu remplace le précédent.
    pub fn open_preview(&mut self, ctx: &egui::Context, path: PathBuf, hide_after: bool) {
        let (mut prev_active, mut prev_panels, mut hide_after) = (self.active, self.panels, hide_after);
        if let Some(old) = self.preview.take() {
            (prev_active, prev_panels, hide_after) = (old.prev_active, old.prev_panels, old.hide_after);
            if old.own_tab {
                if let Some(i) = self.tabs.iter().position(|t| t.path == old.path) {
                    if !self.tabs[i].dirty() {
                        self.close(i);
                    }
                }
            }
        }
        if self.preview_only {
            for i in (0..self.tabs.len()).rev() {
                if !self.tabs[i].dirty() {
                    self.close(i);
                }
            }
        }
        let had = self.tabs.len();
        self.open_paths(ctx, vec![path]);
        let Some(t) = self.tabs.get(self.active) else { return };
        self.preview = Some(Preview { path: t.path.clone(), own_tab: self.tabs.len() > had, prev_active, prev_panels, hide_after });
        self.panels = false;
    }

    pub fn close_preview(&mut self) {
        if self.preview_only {
            // Instance d'aperçu : tout fermer (fichiers voisins compris) puis cacher
            self.preview = None;
            for i in (0..self.tabs.len()).rev() {
                self.close(i);
            }
            self.want_hide = self.tabs.is_empty();
            return;
        }
        let Some(pv) = self.preview.take() else { return };
        if pv.own_tab {
            if let Some(i) = self.tabs.iter().position(|t| t.path == pv.path) {
                self.close(i);
                if self.tabs.iter().any(|t| t.path == pv.path) {
                    // modifications non enregistrées : on garde l'onglet (le toast l'explique)
                    self.preview = Some(pv);
                    return;
                }
            }
        }
        self.panels = pv.prev_panels;
        if pv.prev_active < self.tabs.len() {
            self.active = pv.prev_active;
        }
        self.want_hide = self.tabs.is_empty() || pv.hide_after;
    }

    /// Son ou vidéo de l'onglet actif, pour le panneau multimédia de Windows.
    pub fn media_now(&self) -> Option<crate::smtc::Now<'_>> {
        let t = self.tabs.get(self.active)?;
        let View::Media(m) = &t.view else { return None };
        let p = m.p.as_ref()?;
        Some(crate::smtc::Now { id: t.path.to_str()?, title: t.path.file_name()?.to_str()?, video: t.kind == Kind::Video, playing: p.playing() })
    }

    /// Touche multimédia (ou bouton du panneau Windows) : lecture/pause, fichier suivant/précédent.
    pub fn media_button(&mut self, ctx: &egui::Context, b: crate::smtc::Btn) {
        use crate::smtc::Btn;
        match b {
            Btn::PlayPause => {
                if let Some(View::Media(m)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    if let Some(p) = m.p.as_mut() {
                        p.toggle();
                    }
                }
            }
            Btn::Next => self.neighbour(ctx, 1),
            Btn::Previous => self.neighbour(ctx, -1),
        }
    }

    /// Un travail (conversion, coupe…) est en cours
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// Attache des sous-titres à l'onglet vidéo actif. Faux s'il n'y a pas de vidéo active.
    fn attach_subs(&mut self, p: &Path) -> bool {
        let Some(t) = self.tabs.get_mut(self.active) else { return false };
        let View::Media(m) = &mut t.view else { return false };
        if t.kind != Kind::Video {
            return false;
        }
        match crate::subs::load(p) {
            Some(c) => {
                let n = c.len();
                m.subs = Some((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), c));
                m.subs_on = true;
                m.sub_offset = 0.0;
                self.say(tr!("Sous-titres chargés ({n} réplique)|Sous-titres chargés ({n} répliques)", n = n), false);
            }
            None => self.say(tr!("Fichier de sous-titres illisible"), true),
        }
        true
    }

    fn remember(&mut self, p: &Path) {
        let s = p.to_string_lossy().to_string();
        self.s.recents.retain(|r| *r != s);
        self.s.recents.insert(0, s);
        self.s.recents.truncate(12);
    }

    fn load(&mut self, _ctx: &egui::Context, path: PathBuf, autoplay: bool) -> Tab {
        self.remember(&path);
        let k = kind::of(&path);
        // Vidéo et PDF chargent le pilote graphique (rendu GPU / Direct2D) : l'aperçu se recycle ensuite
        self.video_used |= k == Kind::Video || k == Kind::Pdf;
        let meta = std::fs::metadata(&path).ok();
        let ps = path.to_string_lossy().to_string();
        let restore = self.s.positions.get(&ps).copied();
        // décodage d'image annulé si l'onglet est fermé ou remplacé (fichier voisin)
        let img_cancel = socle::Cancel::new();
        let view = match k {
            // Rien n'est décodé ici : l'onglet apparaît tout de suite, l'image arrive du fil.
            Kind::Image => View::Image(Box::new(ImgV {
                orig: (0, 0),
                img: image::RgbaImage::new(1, 1),
                tex: None,
                dirty: false,
                zoom: None,
                crop: false,
                crop_rect: None,
                undo: Vec::new(),
                history: Vec::new(),
                frames: 1,
                anim: Vec::new(),
                anim_tex: Vec::new(),
                anim_t0: Instant::now(),
                pending: Some(spawn_image_load(path.clone(), self.wake.clone(), img_cancel.clone())),
                _load: crate::moments::CancelOnDrop(img_cancel),
                full: false,
                disp: None,
                fond_img: None,
            })),
            Kind::Text | Kind::Unknown => {
                const MAX: usize = 8 << 20;
                let read = std::fs::File::open(&path).and_then(|f| {
                    use std::io::Read;
                    let mut b = Vec::new();
                    f.take(MAX as u64 + 1).read_to_end(&mut b).map(|_| b)
                });
                match read {
                    Ok(mut b) => {
                        let truncated = b.len() > MAX;
                        b.truncate(MAX);
                        match crate::textdoc::decode(&b, truncated) {
                            None => View::Error(tr!("Fichier binaire : pas d'aperçu possible.").into()),
                            Some(d) => {
                                let lang = kind::ext(&path);
                                let mut ed = crate::editor::EditState::default();
                                // un .md s'ouvre en Lecture (mise en forme) ; Ctrl+E passe en Édition
                                ed.preview = matches!(lang.as_str(), "md" | "markdown");
                                ed.md.base = path.parent().map(|d| d.to_path_buf());
                                View::Text(Box::new(TxtV { saved: d.text.clone(), text: d.text, lang, wrap: false, enc: d.enc, eol: d.eol, stamp: crate::textdoc::stamp(&path), truncated, ed }))
                            }
                        }
                    }
                    Err(e) => View::Error(e.to_string()),
                }
            }
            Kind::Pdf => {
                let w = pdf::open(&ps, self.wake.clone());
                let page = restore.unwrap_or(0.0) as u32;
                View::Pdf(Box::new(PdfV {
                    w,
                    pages: 0,
                    sizes: vec![],
                    tex: HashMap::new(),
                    pending: HashSet::new(),
                    page,
                    zoom: 1.0,
                    err: None,
                    scroll_to: if page > 0 { Some(page) } else { None },
                    texts: None,
                    texts_rx: None,
                    find_open: false,
                    find: String::new(),
                    find_hit: 0,
                    focus_find: false,
                    sac: Default::default(),
                    copy_page: None,
                    mini: HashMap::new(),
                }))
            }
            // Word : lu dans un fil (un gros document ne bloque pas l'ouverture de l'onglet)
            Kind::Docx => {
                let (tx, rx) = std::sync::mpsc::channel();
                let (ps2, wake) = (ps.clone(), self.wake.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(docx::parse(&ps2));
                    wake();
                });
                View::DocxLoading(rx)
            }
            Kind::Audio | Kind::Video => {
                let audio = k == Kind::Audio;
                let vw = if audio { None } else { self.parent_hwnd.and_then(crate::vidwin::VideoWindow::new) };
                let hw = vw.as_ref().map(|v| v.hwnd.0 as isize);
                crate::trace("lecteur média : ouverture");
                let opened = Player::open(&ps, audio, self.wake.clone(), hw);
                crate::trace("lecteur média : ouvert");
                let (p, err) = match opened {
                    Ok(mut p) => {
                        p.set_volume(if crate::discret() { 0.0 } else { self.s.volume.unwrap_or(1.0) });
                        (Some(p), None)
                    }
                    Err(e) => (None, Some(e.message().to_string())),
                };
                // Forme d'onde lue en flux (mémoire indépendante de la durée), annulée à la fermeture
                let peaks_cancel = socle::Cancel::new();
                let peaks_rx = if audio {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let wake = self.wake.clone();
                    let (ps2, c) = (ps.clone(), peaks_cancel.clone());
                    std::thread::spawn(move || {
                        crate::media::init_thread();
                        if let Ok(pk) = crate::media::peaks_stream(&ps2, 1200, &c) {
                            let _ = tx.send(pk);
                            wake();
                        }
                    });
                    Some(rx)
                } else {
                    None
                };
                View::Media(Box::new(MedV {
                    p,
                    err,
                    peaks: None,
                    peaks_rx,
                    restore: restore.filter(|t| *t > 3.0),
                    autoplay,
                    thumbs: Vec::new(),
                    thumbs_rx: None,
                    thumbs_started: false,
                    loop_sel: true,
                    frame: None,
                    vrect: None,
                    want: (0, 0),
                    vw,
                    subs: if audio { None } else { crate::subs::find_sidecar(&path).and_then(|p| crate::subs::load(&p).map(|c| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), c))) },
                    subs_on: true,
                    sub_offset: 0.0,
                    sub_rect: None,
                    sfind_open: false,
                    sfind: String::new(),
                    sfind_hits: Vec::new(),
                    sfind_last: String::new(),
                    sfind_focus: false,
                    sac: Default::default(),
                    moments: None,
                    moments_rx: None,
                    moments_job: None,
                    _peaks_job: crate::moments::CancelOnDrop(peaks_cancel),
                    fond_img: None,
                    still: None,
                    still_job: None,
                }))
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        Tab {
            id,
            path,
            kind: k,
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta.and_then(|m| m.modified().ok()),
            view,
            sel: (None, None),
            confirm_close: false,
            nb: None,
        }
    }

    fn store_position(&mut self, i: usize) {
        let Some(t) = self.tabs.get(i) else { return };
        let key = t.path.to_string_lossy().to_string();
        let v = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| {
                let x = p.time();
                if p.duration > 0.0 && x > p.duration - 5.0 { 0.0 } else { x }
            }),
            View::Pdf(p) => Some(p.page as f64),
            _ => None,
        };
        if let Some(v) = v {
            if v > 0.5 {
                self.s.positions_used.insert(key.clone(), now_secs());
                self.s.positions.insert(key, v);
            } else {
                self.s.positions_used.remove(&key);
                self.s.positions.remove(&key);
            }
            // au plus 300 : on retire la position utilisée le moins récemment
            while self.s.positions.len() > 300 {
                let Some(k) = self.s.positions.keys().min_by_key(|k| self.s.positions_used.get(*k).copied().unwrap_or(0)).cloned() else { break };
                self.s.positions.remove(&k);
                self.s.positions_used.remove(&k);
            }
        }
    }

    /// À chaque trame : si les réglages ont changé, écriture différée sur un fil ; une erreur
    /// d'écriture s'affiche en toast rouge. Jamais pour l'aperçu ni en test.
    fn autosave(&mut self, ctx: &egui::Context) {
        if self.preview_only || crate::discret() {
            return;
        }
        if self.s != self.saved {
            self.saved = self.s.clone();
            self.saver.touch();
        }
        if let Some(d) = self.saver.tick(crate::app_name(), &self.s) {
            ctx.request_repaint_after(d);
        }
        if let Some(e) = self.saver.take_error() {
            self.toasts.error(tr!(socle::i18n::txt::REGLAGES_ERREUR, e = e));
        }
    }

    /// Attend la fin d'une écriture en cours (avant l'enregistrement final à la fermeture).
    pub fn settings_flush(&mut self) {
        let _ = self.saver.flush(crate::app_name(), &self.s);
    }

    pub fn save_state(&mut self) -> Settings {
        for i in 0..self.tabs.len() {
            self.store_position(i);
        }
        self.s.clone()
    }

    fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs[i].dirty() && !self.tabs[i].confirm_close {
            self.tabs[i].confirm_close = true;
            self.say(tr!("Modifications non enregistrées : fermez à nouveau pour les abandonner."), true);
            return;
        }
        self.store_position(i);
        self.tabs.remove(i);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        }
        self.target = None;
    }

    fn neighbour(&mut self, ctx: &egui::Context, dir: i32) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.dirty() {
            self.say(tr!("Enregistrez d'abord vos modifications."), true);
            return;
        }
        let list = self.neighbours(self.active);
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(pos) = list.iter().position(|p| *p == t.path) else { return };
        let n = (pos as i32 + dir).rem_euclid(list.len() as i32) as usize;
        let next = list[n].clone();
        self.store_position(self.active);
        let tab = self.load(ctx, next, true);
        self.tabs[self.active] = tab;
        self.target = None;
    }

    /// Fichiers voisins de l'onglet `i`, gardés en mémoire tant que la date du dossier ne change pas.
    pub(crate) fn neighbours(&mut self, i: usize) -> Arc<Vec<PathBuf>> {
        let Some(t) = self.tabs.get_mut(i) else { return Arc::default() };
        let stamp = t.path.parent().and_then(|d| std::fs::metadata(d).ok()).and_then(|m| m.modified().ok());
        if let Some((s, l)) = &t.nb {
            if *s == stamp {
                return l.clone();
            }
        }
        let l = Arc::new(kind::neighbours(&t.path));
        t.nb = Some((stamp, l.clone()));
        l
    }

    /// Bascule clair / sombre (raccourci de l'ancien bouton soleil / lune).
    fn toggle_theme(&mut self, ctx: &egui::Context) {
        let m = if self.hab.sombre() { socle::theme::ModeTheme::Clair } else { socle::theme::ModeTheme::Sombre };
        self.hab.set_mode_theme(ctx, m);
    }

    // ---------- Boucle ----------

    /// Fermeture de la fenêtre : refusée une fois s'il reste des modifications non enregistrées.
    pub fn quit_ok(&mut self) -> bool {
        if self.quit_warned || !self.tabs.iter().any(|t| t.dirty()) {
            return true;
        }
        self.quit_warned = true;
        self.say(tr!("Modifications non enregistrées : fermez à nouveau pour les abandonner."), true);
        false
    }

    /// Clic sur un lien d'un fichier Markdown, relecture demandée, et fichier modifié ailleurs.
    fn suivi_markdown(&mut self, ctx: &egui::Context) {
        let i = self.active;
        let Some(View::Text(v)) = self.tabs.get_mut(i).map(|t| &mut t.view) else { return };
        let (lien, base) = (v.ed.md.link.take(), v.ed.md.base.clone());
        let recharger = std::mem::take(&mut v.ed.reload);
        if self.last_disk_check.elapsed() >= std::time::Duration::from_millis(1500) {
            self.last_disk_check = Instant::now();
            let path = self.tabs[i].path.clone();
            if let View::Text(v) = &mut self.tabs[i].view {
                if !v.ed.disk_changed && crate::textdoc::stamp(&path) != v.stamp {
                    v.ed.disk_changed = true;
                    self.toasts.info(tr!("Le fichier a changé sur le disque : rechargez-le avant d'enregistrer."));
                }
            }
        }
        if recharger {
            let path = self.tabs[i].path.clone();
            let tab = self.load(ctx, path, false);
            self.tabs[i] = tab;
        }
        if let Some(url) = lien {
            match crate::md::link_action(base.as_deref(), &url) {
                crate::md::LinkAct::Web(u) => {
                    if !crate::discret() {
                        ctx.open_url(egui::OpenUrl::new_tab(u));
                    }
                }
                crate::md::LinkAct::File(p) => self.open_paths(ctx, vec![p]),
                crate::md::LinkAct::Ignore => self.toasts.info(tr!("Lien non ouvert : {l}", l = url)),
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        self.suivi_markdown(ctx);
        self.modale_de_test();
        // Mises à jour
        if let Some(rx) = &self.upd_rx {
            if let Ok((manual, r)) = rx.try_recv() {
                self.upd_rx = None;
                match r {
                    Ok(Some(rel)) => {
                        self.update = Some(rel);
                        self.upd_hidden = false;
                    }
                    Ok(None) if manual => self.say(tr!("Le lecteur est à jour (v{v}).", v = env!("CARGO_PKG_VERSION")), false),
                    Err(e) if manual => self.say(tr!("Vérification impossible : {e}", e = e), true),
                    _ => {}
                }
            }
        }
        if self.upd_installing {
            if let Some(j) = &self.job {
                let done = j.done.lock().ok().and_then(|mut d| d.take());
                if let Some(r) = done {
                    self.job = None;
                    self.upd_installing = false;
                    match r {
                        Ok(paths) => {
                            if let Some(exe) = paths.first() {
                                // l'aperçu en veille (ancienne version) quitte aussi
                                let _ = std::process::Command::new(exe).arg("--quitter-apercu").spawn();
                                crate::update::relaunch(exe);
                            }
                            self.want_exit = true;
                        }
                        Err(e) => self.say(tr!("Mise à jour impossible : {e}", e = e), true),
                    }
                }
            }
        }
        // Travail de conversion
        if let Some(j) = &self.job {
            let r = j.done.lock().ok().and_then(|mut d| d.take());
            if let Some(r) = r {
                let label = j.label.clone();
                self.job = None;
                match r {
                    Ok(paths) => {
                        let n = paths.len();
                        self.last_out = paths;
                        self.say(if n > 1 { tr!("{a} : {n} fichier créé|{a} : {n} fichiers créés", a = label, n = n) } else { tr!("{a} : terminé", a = label) }, false);
                    }
                    Err(e) => self.say(tr!("{a} : {b}", a = label, b = e), true),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let mut new_frames = 0u64;
        let active = self.active;
        let chrome = self.chrome;
        let preview_only = self.preview_only;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            match &mut t.view {
                View::Media(m) => {
                    if let Some(rx) = &m.peaks_rx {
                        if let Ok(pk) = rx.try_recv() {
                            m.peaks = Some(pk);
                            m.peaks_rx = None;
                        }
                    }
                    if let Some(rx) = &m.thumbs_rx {
                        while let Ok((i, img)) = rx.try_recv() {
                            let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                            // une image du premier quart sert de fond flou à la vidéo (A)
                            if m.fond_img.is_none() || i == m.thumbs.len() / 4 {
                                m.fond_img = Some(Arc::new(img));
                            }
                            if let Some(slot) = m.thumbs.get_mut(i) {
                                *slot = Some(ctx.load_texture(format!("thumb{i}"), ci, TextureOptions::LINEAR));
                            }
                        }
                    }
                    if let Some(rx) = &m.moments_rx {
                        if let Ok(v) = rx.try_recv() {
                            m.moments = Some(v);
                            m.moments_rx = None;
                        }
                    }
                    let Some(p) = m.p.as_mut() else { continue };
                    p.poll();
                    // L2 : points forts d'une vidéo de plus de 20 s (pas dans l'aperçu rapide, qui reste léger)
                    if t.kind == Kind::Video && p.ready && p.duration > 20.0 && m.moments_job.is_none() && !preview_only {
                        let c = socle::Cancel::new();
                        m.moments_rx = Some(crate::moments::spawn(t.path.clone(), self.wake.clone(), c.clone()));
                        m.moments_job = Some(crate::moments::CancelOnDrop(c));
                    }
                    if p.ready && p.has_video && !m.thumbs_started {
                        m.thumbs_started = true;
                        const N: usize = 40;
                        m.thumbs = vec![None; N];
                        let (tx, rx) = std::sync::mpsc::channel();
                        m.thumbs_rx = Some(rx);
                        let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                        std::thread::spawn(move || {
                            crate::media::init_thread();
                            let _ = crate::montage::video_thumbs(&ps, N, 200, &|i, img| {
                                let alive = tx.send((i, img)).is_ok();
                                wake();
                                alive
                            });
                        });
                    }
                    if p.ready {
                        if let Some(r) = m.restore.take() {
                            p.seek(r);
                        }
                        if m.autoplay && i == active {
                            m.autoplay = false;
                            p.play();
                        }
                    }
                    if let Some(e) = p.error.take() {
                        m.err = Some(e);
                    }
                    if i != active {
                        if p.playing() && p.has_video {
                            p.pause();
                        }
                        continue;
                    }
                    // GPU direct en pause : image arrêtée décodée dans un fil (≈ 100 ms), qui remplace
                    // la sous-fenêtre ; elle disparaît dès la lecture.
                    if p.hw_render && p.ready {
                        let (now, want) = (p.time(), m.want);
                        if p.playing() || want.0 < 2 {
                            m.still = None;
                            m.still_job = None;
                        } else {
                            if let Some((_, _, rx)) = &m.still_job {
                                if let Ok((w, h, px)) = rx.try_recv() {
                                    let t = m.still_job.take().map(|j| j.0).unwrap_or(now);
                                    m.still = Some((t, w, h, px));
                                }
                            }
                            let a_jour = |t: f64| (t - now).abs() < 0.05;
                            let ok = m.still.as_ref().is_some_and(|s| a_jour(s.0) && (s.1, s.2) == want);
                            let en_cours = m.still_job.as_ref().is_some_and(|j| a_jour(j.0) && j.1 == want);
                            if !ok && !en_cours {
                                let (tx, rx) = std::sync::mpsc::channel();
                                let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                                std::thread::spawn(move || {
                                    crate::media::init_thread();
                                    let img = crate::media::video_frames(&ps, now, now + 0.5, 30.0, 0, &|_| {}).ok().and_then(|v| v.into_iter().next());
                                    if let Some(img) = img {
                                        let img = if img.dimensions() != want { image::imageops::resize(&img, want.0, want.1, image::imageops::FilterType::Triangle) } else { img };
                                        let px = img.pixels().map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32).collect();
                                        let _ = tx.send((want.0, want.1, px));
                                        wake();
                                    }
                                });
                                m.still_job = Some((now, want, rx));
                            }
                        }
                    }
                    if p.has_video && m.want.0 > 1 {
                        // Windows met l'image à l'échelle d'affichage ; on la recopie telle quelle à l'écran.
                        let force = m.frame.as_ref().map(|f| (f.0, f.1) != m.want).unwrap_or(true);
                        if let Some(f) = p.frame_px(m.want.0, m.want.1, force) {
                            m.frame = Some(f);
                            new_frames += 1;
                        }
                    }
                    if p.playing() {
                        // Affichage direct : la vidéo s'affiche seule, l'interface (temps, frise) peut aller
                        // moins vite ; rien à redessiner quand elle est cachée (A), sauf des sous-titres.
                        let sous_titres = m.subs_on && m.subs.is_some();
                        let ms = if p.hw_render && !chrome && !sous_titres { 250 } else if p.hw_render { 40 } else if p.has_video { 12 } else { 120 };
                        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
                    } else if p.has_video && m.frame.is_none() {
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                }
                View::Image(v) => {
                    let mut err = None;
                    let mut fini = false;
                    if let Some(rx) = &v.pending {
                        while let Ok(m) = rx.try_recv() {
                            match m {
                                ImgMsg::Preview(ci, orig) => {
                                    v.disp = Some(ci);
                                    v.orig = orig;
                                    v.dirty = true;
                                }
                                ImgMsg::Full(img, disp, anim) => {
                                    v.orig = img.dimensions();
                                    v.img = img;
                                    v.disp = Some(disp);
                                    v.frames = anim.len().max(1);
                                    v.anim = anim;
                                    v.full = true;
                                    v.dirty = true;
                                }
                                ImgMsg::Fond(i) => {
                                    v.fond_img = Some(Arc::new(i));
                                    fini = true;
                                }
                                ImgMsg::Err(e) => err = Some(e),
                            }
                        }
                    }
                    if fini {
                        v.pending = None;
                    }
                    if let Some(e) = err {
                        t.view = View::Error(tr!("Image illisible : {e}", e = e));
                    }
                }
                View::DocxLoading(rx) => {
                    let got = rx.try_recv().ok();
                    if let Some(r) = got {
                        t.view = match r {
                            Ok(b) => View::Docx(b),
                            Err(e) => View::Error(tr!("Document illisible : {e}", e = e)),
                        };
                    }
                }
                View::Pdf(v) => {
                    if let Some(rx) = &v.texts_rx {
                        if let Ok(r) = rx.try_recv() {
                            v.texts_rx = None;
                            match r {
                                Ok(t) => v.texts = Some(t),
                                Err(e) => {
                                    v.texts = Some(Vec::new());
                                    self.toasts.error(e);
                                }
                            }
                        }
                    }
                    if let (Some(pg), Some(t)) = (v.copy_page, v.texts.as_ref()) {
                        let txt = t.get(pg as usize).cloned().unwrap_or_default();
                        v.copy_page = None;
                        if txt.trim().is_empty() {
                            self.toasts.error(tr!("Pas de texte sur cette page (PDF scanné ?)"));
                        } else {
                            ctx.copy_text(txt);
                            self.toasts.ok(tr!("Texte de la page copié"));
                        }
                    }
                    if (v.find_open || v.copy_page.is_some() || std::env::var("LECTEUR_PDF_TEXTE").is_ok()) && v.texts.is_none() && v.texts_rx.is_none() {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (ps, wake) = (t.path.to_string_lossy().to_string(), self.wake.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::pdf::page_texts(&ps));
                            wake();
                        });
                        v.texts_rx = Some(rx);
                    }
                    while let Ok(msg) = v.w.rx.try_recv() {
                        match msg {
                            pdf::Msg::Opened { pages, sizes } => {
                                v.pages = pages;
                                v.sizes = sizes;
                            }
                            pdf::Msg::Page { index, width, img } => {
                                v.pending.remove(&(index, width));
                                let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                                let keep = v.tex.get(&index).map(|(w, _)| *w > width).unwrap_or(false);
                                if width <= MINI_PAGE {
                                    // vignette de la bande des pages (A)
                                    v.mini.insert(index, ctx.load_texture(format!("pdfmini{index}"), ci, TextureOptions::LINEAR));
                                } else if !keep {
                                    v.tex.insert(index, (width, ctx.load_texture(format!("pdf{index}"), ci, TextureOptions::LINEAR)));
                                }
                            }
                            pdf::Msg::Error(e) => v.err = Some(e),
                            pdf::Msg::Dropped { index, width } => {
                                v.pending.remove(&(index, width));
                            }
                        }
                    }
                    // Libère la mémoire des pages loin de la page courante
                    let cur = v.page;
                    v.tex.retain(|k, _| k.abs_diff(cur) <= 6);
                    v.mini.retain(|k, _| k.abs_diff(cur) <= 40);
                }
                _ => {}
            }
        }
        self.video_frames += new_frames;
        let title = match self.tabs.get(self.active) {
            Some(t) => format!("{}{} — Viewer", if t.dirty() { "● " } else { "" }, t.name()),
            None => "Viewer".into(),
        };
        self.title = title;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // Ctrl+K : palette de commandes ; F1 : tous les raccourcis. Ouvertes, elles gardent le clavier.
        self.palette.handle_shortcut(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F1)) {
            self.help_open = !self.help_open;
        }
        if self.palette.is_open() || self.help_open {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.last_move = Instant::now();
        }
        // raccourcis réglables avec Ctrl ou Alt : valables même pendant une saisie
        let mut act = self.touches_appuyees(ctx, true);
        if act.contains(&"ouvrir") {
            let p = winx::open_dialog();
            self.open_paths(ctx, p);
        }
        if act.contains(&"fermer") {
            self.close(self.active);
        }
        if ctrl && pressed(Key::Tab) && !self.tabs.is_empty() {
            self.active = if shift { (self.active + self.tabs.len() - 1) % self.tabs.len() } else { (self.active + 1) % self.tabs.len() };
        }
        if ctrl && pressed(Key::S) {
            match self.tabs.get(self.active).map(|t| &t.view) {
                Some(View::Text(_)) => self.save_current(!shift),
                // son, vidéo : enregistrer l'extrait (format choisi à côté de « Extraire »)
                Some(View::Media(_)) => self.extraire(),
                _ => self.save_current(shift),
            }
        }
        if act.contains(&"annuler") && !typing {
            self.undo_image();
        }
        if pressed(Key::F11) {
            self.want_fullscreen = Some(!self.fullscreen);
        }
        if pressed(Key::Escape) {
            let cropping = matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Image(v)) if v.crop);
            if self.fullscreen {
                self.want_fullscreen = Some(false);
            } else if cropping {
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = false;
                    v.crop_rect = None;
                }
            } else if self.table && !typing {
                self.set_table(false);
            } else if (self.preview.is_some() || self.preview_only) && !typing {
                self.close_preview();
                return;
            }
        }
        if typing {
            return;
        }
        // Aperçu : Espace referme aussi (comme l'aperçu de macOS) ; la lecture se fait au clic ou par K.
        // ← → ouvrent le fichier voisin (J / L avancent dans une vidéo).
        if self.preview.is_some() || self.preview_only {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Space)) {
                self.close_preview();
                return;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowRight)) {
                self.neighbour(ctx, 1);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)) {
                self.neighbour(ctx, -1);
            }
        }
        act.extend(self.touches_appuyees(ctx, false));
        let a = |id: &str| act.contains(&id);
        if a("plein") {
            self.want_fullscreen = Some(!self.fullscreen);
        }
        if a("epuree") {
            self.panels = !self.panels;
        }
        // B « Table » (retoucher, convertir) ou retour à A « Onde »
        if a("table") && !self.tabs.is_empty() {
            self.set_table(!self.table);
        }
        // Entrée : applique le rognage tracé
        if pressed(Key::Enter) && matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Image(v)) if v.crop && v.crop_rect.is_some()) {
            self.edit_image("Rogner");
        }
        if pressed(Key::PageDown) {
            self.neighbour(ctx, 1);
        }
        if pressed(Key::PageUp) {
            self.neighbour(ctx, -1);
        }
        let (mut no_subs, mut export) = (false, false);
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let kind = t.kind;
        match &mut t.view {
            View::Media(m) => {
                // L1 : Ctrl+F cherche une phrase dans les sous-titres
                if ctrl && pressed(Key::F) && kind == Kind::Video {
                    if m.subs.is_some() {
                        m.sfind_open = true;
                        m.sfind_focus = true;
                        m.sac.reset();
                    } else {
                        no_subs = true;
                    }
                }
                let moments: Vec<f64> = m.moments.iter().flatten().map(|x| x.t).collect();
                if m.subs.is_some() {
                    if a("soustitres") {
                        m.subs_on = !m.subs_on;
                    }
                    if a("stmoins") {
                        m.sub_offset -= 0.1;
                    }
                    if a("stplus") {
                        m.sub_offset += 0.1;
                    }
                }
                let Some(p) = m.p.as_mut() else { return };
                if a("lecture") || pressed(Key::K) {
                    p.toggle();
                }
                let step = if shift { 1.0 } else { 5.0 };
                if pressed(Key::ArrowRight) {
                    p.seek(p.time() + step);
                }
                if pressed(Key::ArrowLeft) {
                    p.seek(p.time() - step);
                }
                if pressed(Key::ArrowUp) {
                    p.set_volume(p.volume + 0.1);
                    self.s.volume = Some(p.volume);
                }
                if pressed(Key::ArrowDown) {
                    p.set_volume(p.volume - 0.1);
                    self.s.volume = Some(p.volume);
                }
                if a("imgsuiv") {
                    p.step(true);
                }
                if a("imgprec") {
                    p.step(false);
                }
                if a("recul10") {
                    p.seek(p.time() - 10.0);
                }
                if a("avance10") {
                    p.seek(p.time() + 10.0);
                }
                if pressed(Key::Home) && !shift {
                    p.seek(0.0);
                }
                let now = p.time();
                let dur = p.duration;
                // L2 : N / Maj+N = point fort suivant / précédent ; E = exporter ce moment (±10 s)
                let to = if a("fortprec") {
                    moments.iter().rev().find(|&&x| x < now - 1.0)
                } else if a("fortsuiv") {
                    moments.iter().find(|&&x| x > now + 0.5)
                } else {
                    None
                };
                if let Some(&x) = to {
                    p.seek(x);
                }
                if a("exporter") && !moments.is_empty() {
                    export = true;
                }
                if pressed(Key::OpenBracket) || a("debut") {
                    t.sel = (Some(now), Some(t.sel.1.filter(|b| *b > now + 0.05).unwrap_or(dur)));
                }
                if pressed(Key::CloseBracket) || a("fin") {
                    t.sel = (Some(t.sel.0.filter(|a| *a < now - 0.05).unwrap_or(0.0)), Some(now));
                }
                if a("toutgarder") {
                    t.sel = (None, None);
                }
                if pressed(Key::Home) && shift {
                    // Revient au début de la sélection
                    if let Some((a, _)) = t.range() {
                        if let Some(p) = t.player() {
                            p.seek(a);
                        }
                    }
                }
                if kind == Kind::Video && a("capture") {
                    self.capture();
                }
                if no_subs {
                    self.say(tr!("Pas de sous-titres : glissez un fichier .srt ou .vtt sur la vidéo pour y chercher une phrase."), true);
                }
                if export {
                    self.export_moment();
                }
            }
            View::Pdf(v) => {
                if ctrl && pressed(Key::F) {
                    v.find_open = true;
                    v.focus_find = true;
                }
                if pressed(Key::ArrowRight) || pressed(Key::ArrowDown) && ctrl {
                    v.scroll_to = Some((v.page + 1).min(v.pages.saturating_sub(1)));
                }
                if pressed(Key::ArrowLeft) {
                    v.scroll_to = Some(v.page.saturating_sub(1));
                }
                if pressed(Key::Plus) || pressed(Key::Equals) {
                    v.zoom = (v.zoom * 1.2).min(4.0);
                }
                if pressed(Key::Minus) {
                    v.zoom = (v.zoom / 1.2).max(0.3);
                }
            }
            View::Image(v) => {
                if pressed(Key::Plus) || pressed(Key::Equals) {
                    v.zoom = Some(v.zoom.unwrap_or(1.0) * 1.25);
                }
                if pressed(Key::Minus) {
                    v.zoom = Some(v.zoom.unwrap_or(1.0) / 1.25);
                }
                if pressed(Key::Num0) {
                    v.zoom = None;
                }
                if pressed(Key::Num1) {
                    v.zoom = Some(1.0);
                }
                if a("pivoterd") || a("pivoterg") {
                    self.edit_image(if a("pivoterg") { "Pivoter à gauche" } else { "Pivoter à droite" });
                }
                if pressed(Key::ArrowRight) {
                    self.neighbour(ctx, 1);
                }
                if pressed(Key::ArrowLeft) {
                    self.neighbour(ctx, -1);
                }
            }
            _ => {}
        }
    }

    /// Raccourcis réglables enfoncés à cette image (ceux avec Ctrl / Alt, ou les autres) ; les
    /// plus précis d'abord (Maj+N avant N), chaque touche n'en déclenche qu'un.
    fn touches_appuyees(&mut self, ctx: &egui::Context, avec_mods: bool) -> Vec<&'static str> {
        let cle = (socle::i18n::current(), self.s.raccourcis.clone());
        if self.touches_cle != cle || self.touches.is_empty() {
            self.touches = raccourcis_lecteur(&self.s);
            self.touches_cle = cle;
        }
        let mut ordre: Vec<&socle::ui::raccourcis::Entree> = self.touches.iter().collect();
        ordre.sort_by_key(|e| std::cmp::Reverse(e.raccourci.map_or(0, |r| r.mods.ctrl as u8 + r.mods.alt as u8 + r.mods.shift as u8)));
        let mut v = Vec::new();
        for e in ordre {
            let Some(r) = e.raccourci else { continue };
            if (r.mods.ctrl || r.mods.alt) == avec_mods && r.appuye(ctx) {
                if let Some(id) = ID_TOUCHES.iter().find(|i| **i == e.id) {
                    v.push(*id);
                }
            }
        }
        v
    }

    /// Touches actuelles d'un raccourci réglable (pour la palette et l'aide).
    pub(crate) fn touche(&self, id: &str) -> String {
        match self.s.raccourcis.get(id) {
            Some(t) => t.clone(),
            None => raccourcis_lecteur(&Settings::default()).into_iter().find(|e| e.id == id).and_then(|e| e.defaut).map(|r| r.texte()).unwrap_or_default(),
        }
    }

    fn start_job(&mut self, label: String, f: impl FnOnce(&dyn Fn(f32)) -> Result<Vec<PathBuf>, String> + Send + 'static) {
        let progress = Arc::new(AtomicU32::new(0));
        let done = Arc::new(Mutex::new(None));
        let (p2, d2, wake) = (progress.clone(), done.clone(), self.wake.clone());
        std::thread::spawn(move || {
            crate::media::init_thread();
            let pr = |x: f32| {
                p2.store(x.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                wake();
            };
            // Un panic (décodeur, encodeur…) devient une erreur affichée, pas un travail bloqué.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&pr))).unwrap_or_else(|e| {
                let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                Err(tr!("erreur interne {m}", m = m).trim().to_string())
            });
            if let Ok(mut d) = d2.lock() {
                *d = Some(r);
            }
            wake();
        });
        self.job = Some(Job { label, progress, done });
    }

    fn source_of(&self, i: usize) -> Source {
        let t = &self.tabs[i];
        let (image, text) = match &t.view {
            View::Image(v) if !v.history.is_empty() => (Some(v.img.clone()), None),
            View::Text(v) => (None, Some(v.text.clone())),
            _ => (None, None),
        };
        let (at, duration) = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| (p.time(), p.duration)).unwrap_or((0.0, 0.0)),
            _ => (0.0, 0.0),
        };
        Source { path: t.path.clone(), kind: t.kind, image, text, range: t.range(), at, duration, out_dir: None }
    }

    fn start_convert(&mut self, tg: Target, tabs: Vec<usize>) {
        let sources: Vec<Source> = tabs.iter().map(|i| self.source_of(*i)).collect();
        let opts = self.opts.clone();
        let n = sources.len();
        self.last_out.clear();
        // Plusieurs images → un seul PDF (dans l'ordre des onglets)
        if tg == Target::Pdf && n > 1 && opts.pdf_merge && sources.iter().all(|s| s.kind == Kind::Image) {
            self.start_job(tr!("→ PDF ({n} page)|→ PDF ({n} pages)", n = n), move |pr| {
                let mut pages = Vec::new();
                for (i, s) in sources.iter().enumerate() {
                    let img = match &s.image {
                        Some(i) => i.clone(),
                        None => crate::wic::open_any(&s.path)?,
                    };
                    pages.push(crate::pdfgen::page_of(&img, opts.pdf_scan));
                    pr((i + 1) as f32 / (n + 1) as f32);
                }
                let first = &sources[0].path;
                let dir = first.parent().unwrap_or(Path::new(".")).to_path_buf();
                let stem = first.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let out = kind::free_path(&dir, &tr!("{s} (+{n} page)|{s} (+{n} pages)", s = stem, n = n - 1), "pdf");
                crate::pdfgen::images_to_pdf(&pages, &out, 85)?;
                Ok(vec![out])
            });
            return;
        }
        self.start_job(format!("→ {}", tg.label()), move |pr| {
            let mut out = Vec::new();
            let mut errs = Vec::new();
            for (i, s) in sources.iter().enumerate() {
                let sub = |f: f32| pr((i as f32 + f) / n as f32);
                match convert::run(s, tg, &opts, &sub) {
                    Ok(mut v) => out.append(&mut v),
                    Err(e) => errs.push(tr!("{a} : {b}", a = s.path.file_name().unwrap_or_default().to_string_lossy(), b = e)),
                }
            }
            if out.is_empty() && !errs.is_empty() { Err(errs.join(" ; ")) } else { Ok(out) }
        });
    }

    fn capture(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let path = t.path.clone();
        let Some(pl) = t.player() else { return };
        let at = pl.time();
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        // Affichage direct : l'image est redécodée depuis le fichier, en pleine définition, dans un
        // travail de fond (environ 100 ms : l'interface ne se fige pas).
        if pl.hw_render {
            let out = kind::free_path(&dir, &format!("{stem} {}", hms(at).replace(':', "m")), "png");
            self.start_job(tr!("Capture").into(), move |_| {
                let img = crate::media::video_frames(&path.to_string_lossy(), at, at + 0.25, 8.0, 0, &|_| {})
                    .map_err(|e| e.message().to_string())?
                    .into_iter()
                    .next()
                    .ok_or(tr!("aucune image à cet instant"))?;
                img.save(&out).map_err(|e| e.to_string())?;
                arboard_copy(img.as_raw(), img.width(), img.height());
                Ok(vec![out])
            });
            return;
        }
        let img = pl.capture();
        let Some(img) = img else {
            self.say(tr!("Capture impossible pour l'instant."), true);
            return;
        };
        let out = kind::free_path(&dir, &format!("{stem} {}", hms(at).replace(':', "m")), "png");
        let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
        let (w, h) = (img.size[0] as u32, img.size[1] as u32);
        // Copie dans le presse-papiers (image) + fichier PNG
        let saved = image::save_buffer(&out, &rgba, w, h, image::ColorType::Rgba8);
        let clip = arboard_copy(&rgba, w, h);
        match saved {
            Ok(_) => {
                self.last_out = vec![out.clone()];
                self.say(if clip { tr!("Image capturée et copiée : {f}", f = out.file_name().unwrap_or_default().to_string_lossy()) } else { tr!("Image capturée : {f}", f = out.file_name().unwrap_or_default().to_string_lossy()) }, false);
            }
            Err(e) => self.say(e.to_string(), true),
        }
    }

    /// Exporte la sélection. Vidéo : `precise` = réencodage à l'image près,
    /// sinon copie sans réencodage (démarre sur l'image clé précédente).
    /// L2 : exporte ±10 s autour du point fort le plus proche (à 15 s près), sinon autour de
    /// l'instant courant. Coupe rapide (sans réencodage), à côté du fichier.
    pub(crate) fn export_moment(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let View::Media(m) = &t.view else { return };
        let Some(p) = m.p.as_ref() else { return };
        let (now, dur) = (p.time(), p.duration);
        let c = m.moments.iter().flatten().map(|x| x.t).filter(|x| (x - now).abs() <= 15.0).min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs())).unwrap_or(now);
        t.sel = (Some((c - 10.0).max(0.0)), Some((c + 10.0).min(dur)));
        self.cut_media(false);
    }

    fn cut_media(&mut self, precise: bool) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some((a, b)) = t.range() else {
            self.say(tr!("Choisissez d'abord une plage : rapprochez les poignées, ou touches I / O."), true);
            return;
        };
        let src = t.path.clone();
        let size = t.size;
        let kind = t.kind;
        let ext = kind::ext(&src);
        let dir = src.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = src.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let dur = match &t.view {
            View::Media(m) => m.p.as_ref().map(|p| p.duration).unwrap_or(0.0),
            _ => 0.0,
        };
        let label = if kind == Kind::Video { if precise { tr!("Coupe précise") } else { tr!("Coupe rapide") } } else { tr!("Extrait") };
        self.start_job(label.into(), move |pr| {
            let s = src.to_string_lossy().to_string();
            if kind == Kind::Video {
                let out = kind::free_path(&dir, &format!("{stem} ({})", tr!("extrait")), "mp4");
                let os = out.to_string_lossy().to_string();
                let fast = if precise { Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL)) } else { crate::montage::remux(&s, &os, a, b, pr) };
                if fast.is_err() {
                    // Débit d'origine (borné) pour garder la qualité.
                    let kbps = if dur > 0.0 { ((size as f64 * 8.0 / dur / 1000.0) as u32).clamp(3000, 25000) } else { 8000 };
                    crate::montage::transcode(&s, &os, a, b, 0, kbps, pr).map_err(|e| e.message().to_string())?;
                }
                Ok(vec![out])
            } else if ext == "mp3" {
                let out = kind::free_path(&dir, &format!("{stem} ({})", tr!("extrait")), "mp3");
                crate::media::cut_mp3(&s, &out.to_string_lossy(), a, b)?;
                Ok(vec![out])
            } else {
                let pcm = crate::media::decode_pcm(&s, Some((a, b)), pr).map_err(|e| e.message().to_string())?;
                let out = kind::free_path(&dir, &format!("{stem} ({})", tr!("extrait")), "wav");
                crate::media::write_wav(&pcm, &out.to_string_lossy())?;
                Ok(vec![out])
            }
        });
    }

    fn undo_image(&mut self) {
        if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
            if let Some((img, _)) = v.undo.pop() {
                v.img = img;
                v.history.pop();
                v.dirty = true;
            }
        }
    }

    fn edit_image(&mut self, what: &str) {
        let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) else { return };
        if !v.full {
            self.toasts.info(tr!("Image encore en chargement…"));
            return;
        }
        v.disp = None;
        use image::imageops as op;
        let new = match what {
            "Pivoter à gauche" => op::rotate270(&v.img),
            "Pivoter à droite" => op::rotate90(&v.img),
            "Miroir horizontal" => op::flip_horizontal(&v.img),
            "Miroir vertical" => op::flip_vertical(&v.img),
            "Réduire 50 %" => op::resize(&v.img, (v.img.width() / 2).max(1), (v.img.height() / 2).max(1), op::FilterType::Lanczos3),
            "Limiter à 1920 px" => {
                let (w, h) = v.img.dimensions();
                let s = 1920.0 / w.max(h) as f32;
                if s >= 1.0 {
                    return;
                }
                op::resize(&v.img, (w as f32 * s) as u32, (h as f32 * s) as u32, op::FilterType::Lanczos3)
            }
            "Rogner" => {
                let Some((a, b)) = v.crop_rect else { return };
                let r = Rect::from_two_pos(a, b);
                let (x, y) = (r.min.x.max(0.0) as u32, r.min.y.max(0.0) as u32);
                let w = (r.width() as u32).min(v.img.width().saturating_sub(x));
                let h = (r.height() as u32).min(v.img.height().saturating_sub(y));
                if w < 2 || h < 2 {
                    return;
                }
                v.crop = false;
                v.crop_rect = None;
                op::crop_imm(&v.img, x, y, w, h).to_image()
            }
            _ => return,
        };
        let old = std::mem::replace(&mut v.img, new);
        v.undo.push((old, what.to_string()));
        // au plus 8 étapes et ~512 Mo d'images gardées pour Annuler (une photo 24 Mpx = 96 Mo)
        while v.undo.len() > 8 || (v.undo.len() > 1 && v.undo.iter().map(|(i, _)| i.as_raw().len()).sum::<usize>() > 512 << 20) {
            v.undo.remove(0);
        }
        v.history.push(what.to_string());
        v.dirty = true;
        v.zoom = None;
    }

    fn save_current(&mut self, replace: bool) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let path = t.path.clone();
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let ext = kind::ext(&path);
        let target = if replace { path.clone() } else { kind::free_path(&dir, &format!("{stem} ({})", tr!("modifié")), &ext) };
        // Rien à enregistrer (texte inchangé ou tronqué, image non modifiée) : pas de sauvegarde inutile
        let changed = match &t.view {
            View::Text(v) => !v.truncated && v.text != v.saved,
            View::Image(v) => !v.history.is_empty(),
            _ => false,
        };
        if !changed {
            return;
        }
        // Le fichier a changé sur le disque depuis l'ouverture : on n'écrase pas (la copie reste possible)
        if let (true, View::Text(v)) = (replace, &mut t.view) {
            if v.ed.disk_changed || crate::textdoc::stamp(&path) != v.stamp {
                v.ed.disk_changed = true;
                self.toasts.error(tr!("Le fichier a changé sur le disque : rechargez-le, ou enregistrez une copie (Ctrl+Maj+S)."));
                return;
            }
        }
        if replace {
            // L'original est copié dans Documents\Viewer\Sauvegardes avant d'être
            // remplacé ; si la copie échoue, on ne remplace rien.
            if let Err(e) = backup_original(&path) {
                self.toasts.error(tr!("Sauvegarde impossible, l'original n'est pas remplacé : {e}", e = e));
                return;
            }
        }
        let res: Result<(), String> = match &mut t.view {
            View::Text(v) => {
                if v.truncated || v.text == v.saved {
                    return;
                }
                // encodage, BOM et fins de ligne d'origine ; écriture atomique (fichier temporaire puis renommage)
                let r = crate::textdoc::encode(&v.text, v.enc, v.eol).and_then(|o| socle::paths::write_atomic(&target, &o));
                if r.is_ok() && replace {
                    v.saved = v.text.clone();
                    v.stamp = crate::textdoc::stamp(&target);
                    v.ed.disk_changed = false;
                    self.quit_warned = false;
                }
                r
            }
            View::Image(v) => {
                if v.history.is_empty() {
                    return;
                }
                let tg = match ext.as_str() {
                    "jpg" | "jpeg" => Target::Jpg,
                    "webp" => Target::Webp,
                    "bmp" => Target::Bmp,
                    "tif" | "tiff" => Target::Tiff,
                    "ico" => Target::Ico,
                    "gif" => Target::Gif,
                    _ => Target::Png,
                };
                let tmp = target.with_extension(format!("{ext}.lecteur-tmp"));
                let r = convert::save_raster(&v.img, &tmp, tg, &self.opts).and_then(|_| std::fs::rename(&tmp, &target).map_err(|e| e.to_string()));
                if r.is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
                if r.is_ok() && replace {
                    v.history.clear();
                    v.undo.clear();
                    v.orig = v.img.dimensions();
                }
                r
            }
            _ => return,
        };
        t.confirm_close = false;
        match res {
            Ok(_) => {
                if !replace {
                    self.last_out = vec![target.clone()];
                }
                self.say(tr!("Enregistré : {f}", f = target.file_name().unwrap_or_default().to_string_lossy()), false)
            }
            Err(e) => self.say(tr!("Échec de l'enregistrement : {e}", e = e), true),
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Dossier des sauvegardes, visible par l'utilisateur : Documents\Viewer\Sauvegardes (celles
/// d'avant le renommage restent dans Documents\Lecteur universel\Sauvegardes, jamais déplacées).
pub fn backup_dir() -> PathBuf {
    let docs = unsafe {
        use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
        SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok().map(|p| {
            let s = p.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            PathBuf::from(s)
        })
    };
    docs.filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| socle::paths::config_dir(crate::app_name())).join("Viewer").join("Sauvegardes")
}

/// Copie `path` dans le dossier des sauvegardes (horodatée) et purge celles de plus de 30 jours.
pub fn backup_original(path: &Path) -> Result<(), String> {
    let dir = backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{}-{}", now_secs(), path.file_name().unwrap_or_default().to_string_lossy());
    std::fs::copy(path, dir.join(name)).map_err(|e| e.to_string())?;
    let limit = std::time::Duration::from_secs(30 * 24 * 3600);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age > limit);
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Dessin des vues (fonctions libres pour simplifier les emprunts)

/// Images d'un GIF animé (limité à ~200 Mo décodés pour rester léger).
fn load_gif(p: &Path) -> Vec<(ColorImage, f32)> {
    use image::AnimationDecoder;
    let Some(dec) = std::fs::File::open(p).ok().and_then(|f| image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f)).ok()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut bytes = 0usize;
    for fr in dec.into_frames().flatten() {
        let (n, d) = fr.delay().numer_denom_ms();
        let secs = if d == 0 { 0.1 } else { (n as f32 / d as f32 / 1000.0).max(0.02) };
        let buf = fr.into_buffer();
        bytes += buf.len();
        if bytes > 200 << 20 {
            break;
        }
        out.push((ColorImage::from_rgba_unmultiplied([buf.width() as usize, buf.height() as usize], buf.as_raw()), secs));
    }
    if out.len() < 2 { Vec::new() } else { out }
}

/// Copie une image dans le presse-papiers Windows (format DIB).
fn arboard_copy(rgba: &[u8], w: u32, h: u32) -> bool {
    crate::clip::copy_image(rgba, w, h)
}


// ---------------------------------------------------------------------------
// Auto-test des actions d'édition (lecteur-universel --selftest <dossier>)

#[cfg(feature = "dev")]
impl App {
    fn wait_job(&mut self) -> Result<Vec<PathBuf>, String> {
        for _ in 0..1200 {
            let Some(j) = &self.job else { return Err("aucun travail".into()) };
            if let Some(r) = j.done.lock().ok().and_then(|mut d| d.take()) {
                self.job = None;
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("délai dépassé".into())
    }

    pub fn selftest(ctx: &egui::Context, dir: &Path) -> Vec<(String, bool, String)> {
        let s = Settings { volume: Some(0.0), ..Default::default() };
        let mut a = App::new(ctx, s);
        let mut res = Vec::new();
        // 1. Image : pivoter + enregistrer une copie
        a.open_paths(ctx, vec![dir.join("i.png")]);
        for _ in 0..200 {
            a.tick(ctx);
            if matches!(a.tabs.get(a.active).map(|t| &t.view), Some(View::Image(v)) if v.full) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        a.edit_image("Pivoter à droite");
        a.save_current(false);
        let dims = image::image_dimensions(dir.join("i (modifié).png")).ok();
        res.push(("Image pivotée + copie".to_string(), dims == Some((1136, 640)), format!("{dims:?}")));
        // 2. Texte : modifier + copie
        a.open_paths(ctx, vec![dir.join("k.rs")]);
        if let Some(View::Text(v)) = a.tabs.get_mut(a.active).map(|t| &mut t.view) {
            v.text.push_str("\n// ajout test\n");
        }
        a.save_current(false);
        let txt = std::fs::read_to_string(dir.join("k (modifié).rs")).unwrap_or_default();
        res.push(("Texte modifié + copie".into(), txt.contains("// ajout test"), format!("{} octets", txt.len())));
        // 3. MP3 : extrait 2 s → 5 s sans réencodage
        a.open_paths(ctx, vec![dir.join("a.mp3")]);
        let i = a.active;
        a.tabs[i].sel = (Some(2.0), Some(5.0));
        a.cut_media(false);
        let r = a.wait_job();
        let d = r
            .as_ref()
            .ok()
            .and_then(|v| v.first().cloned())
            .and_then(|p| crate::media::decode_pcm(&p.to_string_lossy(), None, &|_| {}).ok())
            .map(|p| p.samples.len() as f64 / p.channels as f64 / p.rate as f64);
        res.push(("Coupe MP3 (3 s attendues)".into(), d.map(|x| (x - 3.0).abs() < 0.2).unwrap_or(false), format!("durée {d:?}")));
        // 4. Vidéo : capture d'image à 3 s
        a.open_paths(ctx, vec![dir.join("v.mp4")]);
        let mut seeked = false;
        for _ in 0..80 {
            a.tick(ctx);
            let i = a.active;
            if let Some(p) = a.tabs[i].player() {
                if p.ready && !seeked {
                    p.pause();
                    p.seek(3.0);
                    seeked = true;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        a.capture();
        let cap = a.last_out.first().cloned();
        // 4 bis. Coupe vidéo 3 s → 9 s : rapide (sans réencodage) et précise
        let i = a.active;
        a.tabs[i].sel = (Some(3.0), Some(9.0));
        for precise in [false, true] {
            a.cut_media(precise);
            let r = a.wait_job();
            let d = r.as_ref().ok().and_then(|v| v.first()).map(|p| crate::media::Player::probe_duration(&p.to_string_lossy()));
            let ok = d.map(|d| if precise { (d - 6.0).abs() < 0.3 } else { d >= 5.9 && d < 9.5 }).unwrap_or(false);
            res.push((format!("Coupe vidéo {}", if precise { "précise (6 s)" } else { "rapide (≥ 6 s, image clé)" }), ok, format!("durée {d:?}")));
        }
        let cd = cap.as_ref().and_then(|p| image::image_dimensions(p).ok());
        res.push(("Capture vidéo PNG".into(), cd == Some((1080, 1920)), format!("{cd:?}")));
        // 5. Conversion par lot : 2 images → WEBP
        a.open_paths(ctx, vec![dir.join("i.jpg")]);
        for _ in 0..200 {
            a.tick(ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
            if matches!(a.tabs.get(a.active).map(|t| &t.view), Some(View::Image(v)) if v.full) {
                break;
            }
        }
        let imgs: Vec<usize> = a.tabs.iter().enumerate().filter(|(_, t)| t.kind == Kind::Image).map(|(i, _)| i).collect();
        a.start_convert(Target::Webp, imgs.clone());
        let r = a.wait_job();
        res.push(("Lot de 2 images → WEBP".into(), r.as_ref().map(|v| v.len() == imgs.len()).unwrap_or(false), format!("{} fichiers", r.map(|v| v.len()).unwrap_or(0))));
        // 8. L2 : un niveau calme (-40 dB) avec une explosion à 30 s (-8 dB) → un point fort à 30 s
        let mut env = vec![-40.0f32; (60.0 / crate::moments::HOP) as usize];
        for i in 0..6 {
            env[(30.0 / crate::moments::HOP) as usize + i] = -8.0;
        }
        let ms = crate::moments::detect(&env, crate::moments::HOP);
        res.push(("Point fort détecté (L2)".into(), ms.len() == 1 && (ms[0].t - 30.0).abs() < 0.5, format!("{ms:?}")));
        // 9. L2 : niveau sonore lu en flux sur la vidéo de test
        let lv = crate::media::loudness(&dir.join("v.mp4").to_string_lossy(), crate::moments::HOP, &socle::Cancel::new());
        let n = lv.as_ref().map(|v| v.len()).unwrap_or(0);
        res.push(("Niveau sonore en flux (L2)".into(), n > 100, format!("{n} valeurs")));
        // 10. L1 : phrase trouvée dans les sous-titres, sans tenir compte des accents ni de la casse
        let cues = crate::subs::parse("1\n00:00:01,000 --> 00:00:02,000\nBonjour\n\n2\n00:00:05,500 --> 00:00:07,000\nOn a gagné la partie !\n");
        let hits = crate::subs::find(&cues, "GAGNE la");
        res.push(("Phrase dans les sous-titres (L1)".into(), hits == vec![5.5], format!("{hits:?}")));
        // 11. Sous-titres : BOM, virgule ou point, réglages VTT après l'horodatage
        let vtt = crate::subs::parse("\u{feff}WEBVTT\n\n00:00:01.500 --> 00:00:03.000 align:start position:10%\nUn\n\n00:00:04,000 --> 00:00:05,250\nDeux\n");
        let ok = vtt.len() == 2 && (vtt[0].start - 1.5).abs() < 1e-6 && (vtt[1].end - 5.25).abs() < 1e-6 && vtt[0].text == "Un";
        res.push(("Sous-titres BOM / VTT / virgule".into(), ok, format!("{} répliques", vtt.len())));
        // 12. Word piégé : 100 Mo de texte qui se compressent en quelques Ko → refusé
        let bomb = dir.join("bombe.docx");
        let made = (|| -> Result<(), String> {
            use std::io::Write;
            let f = std::fs::File::create(&bomb).map_err(|e| e.to_string())?;
            let mut z = zip::ZipWriter::new(f);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            let chunk = vec![b' '; 1 << 20];
            for _ in 0..100 {
                z.write_all(&chunk).map_err(|e| e.to_string())?;
            }
            z.finish().map_err(|e| e.to_string())?;
            Ok(())
        })();
        let r = crate::docx::parse(&bomb.to_string_lossy());
        let _ = std::fs::remove_file(&bomb);
        res.push(("Word de 100 Mo refusé".into(), made.is_ok() && r.is_err(), format!("{:?}", r.err())));
        // 13. PDF maison : parenthèses et antislash relus par lopdf
        let pdfp = dir.join("echappement.pdf");
        let w = crate::pdfgen::text_to_pdf("a (b) \\ c", &pdfp);
        let back = crate::pdf::page_texts(&pdfp.to_string_lossy()).ok().and_then(|t| t.into_iter().next()).unwrap_or_default();
        let _ = std::fs::remove_file(&pdfp);
        res.push(("PDF : ( ) \\ relus".into(), w.is_ok() && back.contains("a (b) \\ c"), back.trim().to_string()));
        // 14. Un PDF ne se convertit ni en ICO ni en GIF
        let tg = crate::convert::targets(Kind::Pdf, "pdf");
        res.push(("PDF sans ICO ni GIF".into(), !tg.contains(&Target::Ico) && !tg.contains(&Target::Gif), format!("{} formats", tg.len())));
        res
    }
}
