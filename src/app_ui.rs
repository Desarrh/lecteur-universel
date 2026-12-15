//! Dessin de l'interface.
//! A « Onde » (regarder, par défaut) : aucun panneau, le contenu domine, posé sur l'image nette
//! (fond d'écran, ou le contenu lui-même pour une image ou une vidéo), verre invisible, texte
//! détouré ; titre et compteur en Segoe UI Black, liste du dossier à droite.
//! B « Table » (retoucher : touche T) : voir `app_b.rs`.
//! Chiffres repris de la maquette (socle, examples/maquettes_lecteur3.rs), pour 1280 × 800 pt.

use super::*;
use crate::icons::{self, Icon};
use egui::{Popup, Response, UiBuilder};
use socle::tr;

// ---------------------------------------------------------------------------------------------
// Petits outils de dessin
// ---------------------------------------------------------------------------------------------

pub(super) fn f(s: f32) -> FontId {
    FontId::proportional(s)
}
pub(super) fn fb(s: f32) -> FontId {
    FontId::new(s, theme::bold())
}
/// Segoe UI Black (titres et compteurs d'affiche), chargée juste après la 1re image (la 1re
/// image n'attend ni sa lecture ni sa préparation) ; d'ici là, le gras.
pub(crate) static AFFICHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn fd(s: f32) -> FontId {
    if AFFICHE.load(std::sync::atomic::Ordering::Relaxed) { FontId::new(s, theme::display()) } else { FontId::new(s, theme::bold()) }
}
pub(super) fn mono(s: f32) -> FontId {
    FontId::monospace(s)
}
pub(super) fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r as u8)
}
pub(super) fn texte(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32) -> Rect {
    ui.painter().text(pos, al, s, font, c)
}
pub(super) fn icone(ui: &Ui, c: Pos2, taille: f32, ic: Icon, col: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(c, Vec2::splat(taille)), ic, col);
}

/// Texte tronqué (« … ») posé à gauche, à la couleur donnée. Renvoie son rectangle.
pub(super) fn texte_max(ui: &Ui, pos: Pos2, al: Align2, s: &str, font: FontId, c: Color32, max_w: f32) -> Rect {
    let g = socle::ui::trunc(ui, s, font, c, max_w.max(8.0));
    let r = al.anchor_size(pos, g.size());
    ui.painter().galley(r.min, g, c);
    r
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Genre {
    Principal,
    Secondaire,
    Icone,
}

/// Bouton au style des applis (celui de `theme::apply` : aplat, arrondi et bord du thème ;
/// action principale en aplat d'accent). Verre invisible : pas de fond, un trait au survol ou
/// quand le bouton est actif, icône détourée (le texte l'est par le socle).
#[allow(clippy::too_many_arguments)]
pub(super) fn btn(ui: &Ui, id: &str, r: Rect, g: Genre, actif: bool, inv: bool, t: &str, ic: Option<Icon>, info: &str, p: &Palette) -> Response {
    let resp = ui.interact(r, egui::Id::unique(("btn", id)), Sense::click());
    peindre(ui, r, g, resp.hovered(), actif, inv, t, ic, p);
    if info.is_empty() { resp } else { resp.on_hover_text(info) }
}

#[allow(clippy::too_many_arguments)]
fn peindre(ui: &Ui, r: Rect, g: Genre, survol: bool, actif: bool, inv: bool, t: &str, ic: Option<Icon>, p: &Palette) {
    let w = &ui.visuals().widgets;
    let v = if actif { &w.active } else if survol { &w.hovered } else { &w.inactive };
    let rayon = v.corner_radius;
    let pt = ui.painter();
    let mut fg = p.text;
    if inv {
        let trait_ = if g == Genre::Principal || actif { Stroke::new(1.5, p.accent) } else if survol { v.bg_stroke } else { Stroke::NONE };
        pt.rect_stroke(r, rayon, trait_, egui::StrokeKind::Inside);
        if g == Genre::Principal || actif {
            fg = if p.dark { theme::blend(p.accent, Color32::WHITE, 0.35) } else { theme::blend(p.accent, Color32::BLACK, 0.2) };
        }
    } else if g == Genre::Principal {
        pt.rect_filled(r, rayon, if survol { theme::blend(p.accent, Color32::WHITE, 0.08) } else { p.accent });
        fg = p.on_accent;
    } else {
        pt.rect(r, rayon, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
        if actif && g == Genre::Icone {
            fg = p.accent;
        }
    }
    let font = f(14.0);
    let gal = (!t.is_empty()).then(|| pt.layout_no_wrap(t.to_string(), font, fg));
    let isz = if r.height() >= 48.0 { 20.0 } else { 16.0 };
    let iw = if ic.is_some() { isz } else { 0.0 };
    let ecart = if ic.is_some() && gal.is_some() { 8.0 } else { 0.0 };
    let total = iw + ecart + gal.as_ref().map_or(0.0, |g| g.size().x);
    let mut x = (r.center().x - total / 2.0).round();
    if let Some(i) = ic {
        let c = pos2(x + iw / 2.0, r.center().y);
        if inv {
            let o = if p.dark { Color32::from_black_alpha(120) } else { Color32::from_white_alpha(170) };
            let d = 1.0 / ui.ctx().pixels_per_point();
            for dv in [vec2(-d, 0.0), vec2(d, 0.0), vec2(0.0, -d), vec2(0.0, d)] {
                icone(ui, c + dv, isz, i, o);
            }
        }
        icone(ui, c, isz, i, fg);
        x += iw + ecart;
    }
    if let Some(g) = gal {
        pt.galley(pos2(x, r.center().y - g.size().y / 2.0), g, fg);
    }
}

/// « 54,5 s », « 3 min 25 », « 1 h 05 » : durée d'un extrait.
pub(super) fn duree(d: f64) -> String {
    let d = d.max(0.0);
    if d < 60.0 {
        tr!("{s} s", s = kind::dec(format!("{d:.1}")))
    } else if d < 3600.0 {
        tr!("{m} min {s}", m = (d / 60.0) as u32, s = format!("{:02}", (d % 60.0) as u32))
    } else {
        tr!("{h} h {m}", h = (d / 3600.0) as u32, m = format!("{:02}", ((d % 3600.0) / 60.0) as u32))
    }
}

/// Compteur d'affiche : « 01:12 », « 1:02:03 ».
pub(super) fn mmss(t: f64) -> String {
    let s = t.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// Date et heure locales d'un fichier : (« 14/09/2026 », « 07:12 »).
pub(super) fn date_heure(t: Option<std::time::SystemTime>) -> Option<(String, String)> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let d = t?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let v = (d.as_secs() + 11_644_473_600) * 10_000_000 + d.subsec_nanos() as u64 / 100;
    let ft = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
    let (mut utc, mut loc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc).ok()?;
    }
    let date = if socle::i18n::current() == "fr" { format!("{:02}/{:02}/{}", loc.wDay, loc.wMonth, loc.wYear) } else { format!("{:02}/{:02}/{}", loc.wMonth, loc.wDay, loc.wYear) };
    Some((date, format!("{:02}:{:02}", loc.wHour, loc.wMinute)))
}

/// Pas de la règle des temps (secondes) pour ~15 graduations, et étiquette toutes les 3.
fn pas_regle(duree: f64) -> f64 {
    [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0].into_iter().find(|p| duree / p <= 18.0).unwrap_or(7200.0)
}

/// Règle des temps sous une onde ou une frise.
fn regle(ui: &Ui, x0: f32, x1: f32, y: f32, dur: f64, doux: Color32) {
    let dur = dur.max(0.001);
    let pas = pas_regle(dur);
    let xt = |t: f64| x0 + (x1 - x0) * (t / dur) as f32;
    let mut k = 0u32;
    let mut t = 0.0;
    while t <= dur + 1e-6 {
        let grand = k.is_multiple_of(3);
        let xx = xt(t);
        ui.painter().vline(xx, y..=y + if grand { 7.0 } else { 4.0 }, Stroke::new(1.0, doux));
        if grand && xx < x1 - 30.0 {
            let s = t as u64;
            let lab = if dur >= 3600.0 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) };
            texte(ui, pos2(xx + 3.0, y + 9.0), Align2::LEFT_TOP, &lab, mono(10.5), doux);
        }
        t += pas;
        k += 1;
    }
}

/// Mise en page de A : marges et échelle (maquette à 1280 × 800 pt).
#[derive(Clone, Copy)]
pub(super) struct La {
    pub ec: Rect,
    pub x0: f32,
    pub x1: f32,
    /// échelle verticale (positions), et générale (tailles des titres)
    pub sy: f32,
    pub k: f32,
}

impl La {
    pub fn new(ec: Rect) -> La {
        let k = (ec.width() / 1280.0).min(ec.height() / 800.0).clamp(0.62, 1.3);
        let sy = (ec.height() / 800.0).clamp(0.6, 1.6);
        let m = (56.0 * k).clamp(26.0, 64.0);
        La { ec, x0: ec.left() + m, x1: ec.right() - m, sy, k }
    }
    pub fn y(&self, v: f32) -> f32 {
        self.ec.top() + v * self.sy
    }
    /// Assez large pour la liste du dossier à droite.
    pub fn large(&self) -> bool {
        self.ec.width() >= 1000.0
    }
}

/// Ce que l'interface demande ; exécuté après le dessin (pas d'emprunt croisé).
pub(super) enum Act {
    OpenDialog,
    Palette,
    Fullscreen,
    Table(bool),
    ClosePreview,
    Neighbour(i32),
    OpenPath(PathBuf),
    ActivateTab(usize),
    CloseTab(usize),
    Capture,
    Extract,
    Convert,
    Edit(&'static str),
    Undo,
    Save(bool),
    Crop,
    LoadSubs,
    CopyPath,
    Explorer(PathBuf),
    Install,
    Later,
    Target(Target),
    Extrait(Extrait),
    Batch,
    DragOut,
    Revert,
    Infos,
    Dossier,
}

/// Choix du format d'extrait d'un son ou d'une vidéo : (choix, libellé du bouton, détail).
pub(super) fn extraits(kind: Kind, ext: &str) -> Vec<(Extrait, String, String)> {
    let mut v = Vec::new();
    if kind == Kind::Video {
        v.push((Extrait::Copie, "MP4".to_string(), tr!("MP4 : copie rapide, sans réencodage").to_string()));
        v.push((Extrait::Precis, tr!("MP4 précis").to_string(), tr!("MP4 à l'image près (réencodé)").to_string()));
        v.push((Extrait::Vers(Target::Gif), "GIF".to_string(), tr!("GIF optimisé").to_string()));
        v.push((Extrait::Vers(Target::Mp3), "MP3".to_string(), tr!("Son seul, en MP3").to_string()));
    } else {
        if ext == "mp3" {
            v.push((Extrait::Copie, "MP3".to_string(), tr!("MP3 : copie sans réencodage").to_string()));
        } else {
            v.push((Extrait::Copie, "WAV".to_string(), "WAV".to_string()));
            v.push((Extrait::Vers(Target::Mp3), "MP3".to_string(), tr!("MP3 (réencodé)").to_string()));
        }
        if ext == "mp3" {
            v.push((Extrait::Vers(Target::Wav), "WAV".to_string(), "WAV".to_string()));
        }
    }
    v
}

impl App {
    // -----------------------------------------------------------------------------------------
    // Image entière
    // -----------------------------------------------------------------------------------------

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.hab.debut(&ctx);
        if self.hab.modifie() {
            self.s.apparence = Some(self.hab.apparence.clone());
        }
        self.pal = *self.hab.palette();
        self.tick(&ctx);
        self.autosave(&ctx);
        self.keys(&ctx);
        self.occl.clear();
        self.nets.clear();
        self.chrome = true;
        self.fond_contenu(&ctx);
        let mut acts = Vec::new();
        egui::CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            if self.tabs.is_empty() {
                self.draw_home(ui, &mut acts);
            } else if self.table {
                self.draw_b(ui, &mut acts);
            } else {
                self.draw_a(ui, &mut acts);
            }
        });
        self.draw_haut(&ctx, &mut acts);
        if self.drop_hover {
            let p = self.pal;
            let r = ctx.content_rect().shrink(18.0);
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            painter.rect_filled(r, cr(14.0), p.popup.gamma_multiply(0.85));
            painter.rect_stroke(r, cr(14.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
            painter.text(r.center(), Align2::CENTER_CENTER, tr!("Lâchez pour ouvrir"), f(26.0), p.text);
        }
        self.draw_toast(&ctx);
        self.draw_reglages(&ctx);
        self.draw_palette(&ctx);
        self.draw_dialogues(&ctx);
        self.run_acts(&ctx, acts);
        if self.dessins == 0 {
            // liste du dossier et police d'affiche à l'image suivante
            ctx.request_repaint();
        }
        self.dessins += 1;
    }

    /// Fond tiré du contenu en A : l'image elle-même (très floue) sous une photo, une image de
    /// la vidéo autour de la vidéo. Préparé sur un fil ; rien si l'utilisateur a choisi un fond
    /// uni, ni en B (fond réglé de la table).
    fn fond_contenu(&mut self, ctx: &egui::Context) {
        let src: Option<(u64, Arc<image::RgbaImage>)> = if self.table || self.hab.fond_actif().source.est_uni() {
            None
        } else {
            self.tabs.get(self.active).and_then(|t| match &t.view {
                View::Image(v) => v.fond_img.clone().map(|i| (t.id, i)),
                View::Media(m) if t.kind == Kind::Video => m.fond_img.clone().map(|i| (t.id, i)),
                _ => None,
            })
        };
        // taille arrondie : un petit redimensionnement garde le même fond (le socle l'étire)
        let want = src.as_ref().map(|(id, i)| FondCle { tab: *id, img: Arc::as_ptr(i) as usize, w: self.px.0 / 96, h: self.px.1 / 96, sombre: self.hab.sombre() });
        if want == self.fond_cle {
            if self.fond_rx.as_ref().is_some_and(|j| Some(j.0) != want) {
                self.fond_rx = None;
            }
            return;
        }
        // redimensionnement en cours : on attend 150 ms de calme (le fond actuel est étiré)
        if self.px != self.px_vu.0 {
            self.px_vu = (self.px, Instant::now());
        }
        let calme = std::time::Duration::from_millis(150);
        if let (Some(a), Some(b)) = (self.fond_cle, want)
            && (a.tab, a.img, a.sombre) == (b.tab, b.img, b.sombre) && self.px_vu.1.elapsed() < calme {
                ctx.request_repaint_after(calme);
                return;
            }
        if let Some((k, rx, c)) = &self.fond_rx {
            if Some(*k) == want {
                if let Ok(cal) = rx.try_recv() {
                    self.hab.imposer_calques(ctx, Some(cal));
                    self.fond_cle = want;
                    self.fond_rx = None;
                }
                return;
            }
            c.cancel();
            self.fond_rx = None;
        }
        let (Some(k), Some((_, img))) = (want, src) else {
            // plus de contenu en fond : retour au fond réglé
            self.hab.imposer_calques(ctx, None);
            self.fond_cle = None;
            return;
        };
        let mut fond = self.hab.fond_actif();
        fond.flou = 0.9;
        fond.voile = fond.voile.max(0.3);
        let teintes = self.hab.teintes();
        let (w, h) = self.px;
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = socle::Cancel::new();
        let (c2, wake) = (cancel.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let cal = socle::theme::fond::preparer(&img, w.max(1), h.max(1), &fond, teintes);
            if !c2.is_cancelled() {
                let _ = tx.send(cal);
                wake();
            }
        });
        self.fond_rx = Some((k, rx, cancel));
    }

    fn run_acts(&mut self, ctx: &egui::Context, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::OpenDialog => {
                    let v = winx::open_dialog();
                    self.open_paths(ctx, v);
                }
                Act::Palette => self.palette.open(),
                Act::Fullscreen => self.want_fullscreen = Some(!self.fullscreen),
                Act::Table(on) => self.set_table(on),
                Act::ClosePreview => {
                    if self.fullscreen {
                        self.want_fullscreen = Some(false);
                    }
                    if self.preview.is_some() || self.preview_only {
                        self.close_preview();
                    } else {
                        self.close(self.active);
                    }
                }
                Act::Neighbour(d) => self.neighbour(ctx, d),
                Act::OpenPath(p) => self.open_neighbour(ctx, p),
                Act::ActivateTab(i) => self.activate(i),
                Act::CloseTab(i) => self.close(i),
                Act::Capture => self.capture(),
                Act::Extract => self.extraire(),
                Act::Convert => {
                    if let Some(tg) = self.target {
                        let same: Vec<usize> = self.same_kind();
                        let tabs = if self.batch && self.table && same.len() > 1 { same } else { vec![self.active] };
                        self.start_convert(tg, tabs);
                    }
                }
                Act::Edit(w) => self.edit_image(w),
                Act::Undo => self.undo_image(),
                Act::Save(replace) => self.save_current(replace),
                Act::Crop => {
                    self.set_table(true);
                    if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                        v.crop = true;
                        v.crop_rect = None;
                    }
                }
                Act::LoadSubs => {
                    if let Some(p) = winx::open_dialog().into_iter().next()
                        && !self.attach_subs(&p) {
                            self.say(tr!("Ouvrez d'abord une vidéo"), true);
                        }
                }
                Act::CopyPath => {
                    if let Some(t) = self.tabs.get(self.active) {
                        ctx.copy_text(t.path.to_string_lossy().into_owned());
                        self.say(tr!("Chemin copié"), false);
                    }
                }
                Act::Explorer(p) => {
                    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                }
                Act::Install => self.install_update(ctx),
                Act::Later => self.upd_hidden = true,
                Act::Target(t) => self.target = Some(t),
                Act::Extrait(e) => self.extrait = e,
                Act::Batch => self.batch = !self.batch,
                Act::DragOut => self.drag_out = Some(self.last_out.clone()),
                Act::Infos => self.ouvrir_infos(),
                Act::Dossier => self.dialogue_dossier(),
                Act::Revert => {
                    if let Some(View::Text(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                        v.text = v.saved.clone();
                        v.ed.md.touch();
                    }
                }
            }
        }
    }

    /// Ouvre un fichier du dossier à la place de l'onglet actif (comme PgSuiv).
    fn open_neighbour(&mut self, ctx: &egui::Context, p: PathBuf) {
        if self.tabs.get(self.active).is_some_and(|t| t.path == p) {
            return;
        }
        if self.tabs.get(self.active).is_some_and(|t| t.dirty()) {
            self.say(tr!("Enregistrez d'abord vos modifications."), true);
            return;
        }
        if self.tabs.is_empty() {
            self.open_paths(ctx, vec![p]);
            return;
        }
        self.store_position(self.active);
        let tab = self.load(ctx, p, true);
        self.tabs[self.active] = tab;
        self.target = None;
    }

    fn activate(&mut self, i: usize) {
        if i != self.active
            && let Some(pl) = self.tabs.get_mut(self.active).and_then(|t| t.player())
                && pl.has_video {
                    pl.pause();
                }
        self.active = i.min(self.tabs.len().saturating_sub(1));
        self.target = None;
    }

    pub(super) fn same_kind(&self) -> Vec<usize> {
        let Some(k) = self.tabs.get(self.active).map(|t| t.kind) else { return Vec::new() };
        self.tabs.iter().enumerate().filter(|(_, x)| x.kind == k).map(|(i, _)| i).collect()
    }

    /// « Extraire » : la plage choisie, au format choisi à côté du bouton.
    pub(super) fn extraire(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.range().is_none() {
            self.say(tr!("Choisissez d'abord une plage : rapprochez les poignées, ou touches I / O."), true);
            return;
        }
        let ok = extraits(t.kind, &kind::ext(&t.path)).iter().any(|e| e.0 == self.extrait);
        match if ok { self.extrait } else { Extrait::Copie } {
            Extrait::Copie => self.cut_media(false),
            Extrait::Precis => self.cut_media(true),
            Extrait::Vers(tg) => self.start_convert(tg, vec![self.active]),
        }
    }

    /// Taille d'un fichier voisin (mise en cache : la liste est redessinée pendant la lecture).
    pub(super) fn taille(&mut self, p: &Path) -> u64 {
        if let Some(t) = self.tailles.get(p) {
            return *t;
        }
        let t = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if self.tailles.len() > 4000 {
            self.tailles.clear();
        }
        self.tailles.insert(p.to_path_buf(), t);
        t
    }

    // -----------------------------------------------------------------------------------------
    // Haut de la fenêtre : mise à jour, travail en cours (par-dessus A et B)
    // -----------------------------------------------------------------------------------------

    fn draw_haut(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let p = self.pal;
        let ec = ctx.content_rect();
        if let Some(j) = &self.job {
            let fr = f32::from_bits(j.progress.load(Ordering::Relaxed));
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("progression")));
            let bar = Rect::from_min_size(ec.min, vec2(ec.width() * fr.clamp(0.02, 1.0), 3.0));
            painter.rect_filled(bar, CornerRadius::ZERO, p.accent);
            let lab = format!("{} {}", j.label, tr!("{p} %", p = format!("{:.0}", fr * 100.0)));
            let r = painter.text(pos2(ec.center().x, ec.top() + 14.0), Align2::CENTER_TOP, lab, mono(12.0), p.text);
            self.occl.push(bar.union(r.expand(4.0)));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        // Installation en cours ou ratée : le bandeau du socle (avancement, erreur, réessayer, télécharger à la main)
        if self.installation.etat() != socle::update::Etat::Repos {
            let a = egui::Area::new(egui::Id::unique("maj-install")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, 10.0)).show(ctx, |ui| {
                ui.set_max_width((ec.width() - 40.0).clamp(320.0, 560.0));
                socle::ui::maj::bandeau(ui, &p, &self.installation)
            });
            self.occl.push(a.response.rect);
            if a.inner {
                // la nouvelle version tourne : on enregistre et on quitte (l'aperçu en veille, ancienne version, quitte aussi)
                if let Some(exe) = &self.exe {
                    let _ = std::process::Command::new(exe).arg("--quitter-apercu").spawn();
                }
                self.want_exit = true;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        let Some(r) = self.update.clone() else { return };
        if self.upd_hidden {
            return;
        }
        let a = egui::Area::new(egui::Id::unique("maj")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, 10.0)).show(ctx, |ui| {
            Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!(socle::i18n::txt::MAJ_DISPO, v = format!("v{}", r.version))).color(p.text).strong());
                    if ui.add(egui::Button::new(RichText::new(tr!("Installer et relancer")).color(p.on_accent).strong()).fill(p.accent)).clicked() {
                        acts.push(Act::Install);
                    }
                    if icons::button(ui, Icon::Close, 26.0, icons::Look { fg: p.muted, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: true }, tr!("Plus tard")).clicked() {
                        acts.push(Act::Later);
                    }
                });
            });
        });
        self.occl.push(a.response.rect);
    }

    /// Messages éphémères du socle, dans une bulle en bas (fond toujours opaque).
    fn draw_toast(&mut self, ctx: &egui::Context) {
        if self.toasts.current().is_none() {
            return;
        }
        let p = self.pal;
        let toast = egui::Area::new(egui::Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -28.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| self.toasts.ui(ui, &p));
        });
        self.occl.push(toast.response.rect);
    }

    /// Réglages : Apparence du socle (thème, fond, verre, accent), puis le lecteur.
    fn draw_reglages(&mut self, ctx: &egui::Context) {
        if !self.reglages {
            return;
        }
        let p = self.pal;
        let mut check = false;
        let mut openwith = false;
        let m = socle::ui::modal(ctx, "reglages", &p, 640.0, 40.0, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(tr!("Réglages")).font(fd(22.0)).color(p.text));
            });
            ui.add_space(10.0);
            let h = (ctx.content_rect().height() - 130.0).max(200.0);
            egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).auto_shrink([false, false]).show(ui, |ui| {
                Frame::new().inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
                    self.hab.reglages(ui);
                    ui.add_space(14.0);
                    ui.label(RichText::new("Viewer").size(theme::taille::TITRE).strong());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(tr!(socle::i18n::txt::LANGUE));
                        socle::i18n::setting(ui, &mut self.s.langue);
                    });
                    let mut auto = !self.s.no_auto_update;
                    if ui.checkbox(&mut auto, tr!("Vérifier les mises à jour chaque jour")).changed() {
                        self.s.no_auto_update = !auto;
                    }
                    ui.horizontal(|ui| {
                        let checking = self.upd_rx.is_some();
                        if ui.add_enabled(!checking, egui::Button::new(if checking { tr!("Vérification…") } else { tr!("Vérifier maintenant") })).clicked() {
                            check = true;
                        }
                        if ui.button(tr!("Ajouter à « Ouvrir avec »")).on_hover_text(tr!("Clic droit sur un fichier › Ouvrir avec › Viewer")).clicked() {
                            openwith = true;
                        }
                    });
                    ui.add_space(14.0);
                    ui.label(RichText::new(tr!("Raccourcis")).size(theme::taille::TITRE).strong());
                    ui.add_space(4.0);
                    if self.touches.is_empty() {
                        self.touches = raccourcis_lecteur(&self.s);
                    }
                    if let Some(i) = socle::ui::raccourcis::editeur(ui, &p, egui::Id::unique("raccourcis"), "Viewer", &mut self.touches) {
                        let e = &self.touches[i];
                        if e.raccourci == e.defaut {
                            self.s.raccourcis.remove(&e.id);
                        } else {
                            self.s.raccourcis.insert(e.id.clone(), e.raccourci.map(|r| r.texte()).unwrap_or_default());
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Viewer v{} · socle v{} · github.com/{}", env!("CARGO_PKG_VERSION"), socle::VERSION, crate::update::REPO)).size(11.5).color(p.muted));
                });
            });
        });
        if let Some(r) = ctx.memory(|mem| mem.area_rect(egui::Id::unique("reglages"))) {
            self.occl.push(r);
        }
        if check {
            self.check_updates(true);
        }
        if openwith {
            match winx::register_open_with() {
                Ok(n) => self.say(tr!("Inscrit pour {n} extensions : clic droit › Ouvrir avec › Viewer", n = n), false),
                Err(e) => self.say(e, true),
            }
        }
        if m.close {
            self.reglages = false;
        }
    }

    // -----------------------------------------------------------------------------------------
    // Accueil
    // -----------------------------------------------------------------------------------------

    fn draw_home(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.hab.verre_invisible() && self.hab.avec_image();
        let la = La::new(ui.max_rect());
        self.icones_haut(ui, &la, inv, acts, false);
        let recents: Vec<PathBuf> = self.s.recents.iter().map(PathBuf::from).filter(|p| p.exists()).take(((la.ec.height() - 330.0 * la.sy) / 38.0).clamp(3.0, 10.0) as usize).collect();
        let mut zone = texte(ui, pos2(la.x0, la.y(46.0)), Align2::LEFT_TOP, "Viewer", fb(13.0), p.muted);
        let titre = if recents.is_empty() { tr!("Ouvrir un fichier") } else { tr!("Récents") };
        let t = texte(ui, pos2(la.x0 - 3.0, la.y(62.0)), Align2::LEFT_TOP, titre, fd(66.0 * la.k), p.text);
        zone = zone.union(t);
        let mut y = t.bottom() + 30.0 * la.sy;
        let w = la.x1 - la.x0;
        for (i, path) in recents.iter().enumerate() {
            let k = kind::of(path);
            let row = Rect::from_min_size(pos2(la.x0 - 10.0, y), vec2(w + 20.0, 34.0));
            zone = zone.union(row);
            let r = ui.interact(row, egui::Id::unique(("recent", i)), Sense::click());
            if r.hovered() {
                ui.painter().hline(la.x0..=la.x1, row.bottom() - 2.0, Stroke::new(1.0, p.accent));
            }
            let cy = row.center().y;
            texte(ui, pos2(la.x0, cy), Align2::LEFT_CENTER, &format!("{:02}", i + 1), mono(12.0), if r.hovered() { p.accent } else { p.muted });
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let nr = texte_max(ui, pos2(la.x0 + 34.0, cy), Align2::LEFT_CENTER, &name, f(18.0), p.text, w * 0.5);
            let dir = path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
            let pos = self.s.positions.get(&path.to_string_lossy().to_string()).map(|v| if k == Kind::Pdf { tr!("page {p}", p = *v as u32 + 1) } else { tr!("reprendre à {t}", t = mmss(*v)) });
            let right = pos.unwrap_or_else(|| kind::ext(path).to_uppercase());
            let rr = texte(ui, pos2(la.x1, cy), Align2::RIGHT_CENTER, &right, mono(12.0), p.muted);
            texte_max(ui, pos2(nr.right() + 18.0, cy + 1.0), Align2::LEFT_CENTER, &dir, f(12.5), p.muted, rr.left() - nr.right() - 36.0);
            if r.clicked() {
                acts.push(Act::OpenPath(path.clone()));
            }
            r.on_hover_text(path.to_string_lossy());
            y += 38.0;
        }
        if recents.is_empty() {
            zone = zone.union(texte(ui, pos2(la.x0, y), Align2::LEFT_TOP, tr!("PDF · Word · images · MP3 · WAV · MP4 · texte et code"), f(15.0), p.muted));
        }
        self.verre(ui, zone, 14.0);
        let rb = Rect::from_min_size(pos2(la.x1 - 128.0, la.y(742.0) - 36.0), vec2(128.0, 36.0));
        if btn(ui, "accueil-ouvrir", rb, Genre::Principal, false, inv, tr!("Ouvrir"), Some(Icon::Open), tr!("Ouvrir… (Ctrl+O) · ou déposez un fichier"), &p).clicked() {
            acts.push(Act::OpenDialog);
        }
        let rd = Rect::from_min_size(pos2(rb.left() - 148.0, rb.top()), vec2(140.0, 36.0));
        self.verre(ui, rb.union(rd), 4.0);
        if btn(ui, "accueil-dossier", rd, Genre::Secondaire, false, inv, tr!("Un dossier"), Some(Icon::Folder), tr!("Convertir tout un dossier (ou déposez-le ici)"), &p).clicked() {
            acts.push(Act::Dossier);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Éléments communs de A
    // -----------------------------------------------------------------------------------------

    /// Icônes en haut à droite (Table, Ouvrir, Commandes, Plein écran, Fermer l'aperçu).
    /// Renvoie leur zone.
    fn icones_haut(&self, ui: &Ui, la: &La, inv: bool, acts: &mut Vec<Act>, fichier: bool) -> Rect {
        let p = self.pal;
        let y = la.y(40.0);
        let mut bx = la.x1;
        let mut zone = Rect::NOTHING;
        let apercu = self.preview.is_some() || self.preview_only;
        let mut items: Vec<(&str, Icon, &str, Act)> = Vec::new();
        if apercu {
            items.push(("fermer", Icon::Close, tr!("Fermer (Échap)"), Act::ClosePreview));
        }
        items.push(("plein", if self.fullscreen { Icon::Unfullscreen } else { Icon::Fullscreen }, tr!("Plein écran (F)"), Act::Fullscreen));
        items.push(("cmd", Icon::Command, tr!("Commandes (Ctrl+K)"), Act::Palette));
        items.push(("ouvrir", Icon::Open, tr!("Ouvrir (Ctrl+O)"), Act::OpenDialog));
        if fichier {
            items.push(("table", Icon::Crop, tr!("Retoucher, convertir (T)"), Act::Table(true)));
        }
        for (id, ic, info, act) in items {
            let r = Rect::from_min_size(pos2(bx - 32.0, y), vec2(32.0, 32.0));
            if btn(ui, id, r, Genre::Icone, false, inv, "", Some(ic), info, &p).clicked() {
                acts.push(act);
            }
            zone = zone.union(r);
            bx -= 38.0;
        }
        self.verre(ui, zone, 4.0);
        zone
    }

    /// Onglets ouverts (s'il y en a plusieurs) : noms en une ligne, en haut à gauche.
    fn onglets(&self, ui: &Ui, la: &La, x_max: f32, acts: &mut Vec<Act>) -> Rect {
        if self.tabs.len() < 2 {
            return Rect::NOTHING;
        }
        let p = self.pal;
        let y = la.y(16.0);
        let mut x = la.x0;
        let mut zone = Rect::NOTHING;
        let n = self.tabs.len() as f32;
        let max_w = ((x_max - la.x0) / n - 34.0).clamp(60.0, 200.0);
        for (i, t) in self.tabs.iter().enumerate() {
            let sel = i == self.active;
            let g = socle::ui::trunc(ui, &t.name(), if sel { fb(12.5) } else { f(12.5) }, if sel { p.text } else { p.muted }, max_w);
            let r = Rect::from_min_size(pos2(x, y), g.size());
            if r.right() > x_max {
                break;
            }
            let hit = r.expand2(vec2(6.0, 6.0));
            let resp = ui.interact(hit, egui::Id::unique(("onglet", t.id)), Sense::click());
            ui.painter().galley(r.min, g, p.text);
            if sel || resp.hovered() {
                ui.painter().hline(r.x_range(), r.bottom() + 4.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { p.accent } else { p.muted }));
            }
            if t.dirty() {
                ui.painter().circle_filled(pos2(r.right() + 7.0, r.center().y), 2.5, p.accent);
            }
            if resp.middle_clicked() {
                acts.push(Act::CloseTab(i));
            } else if resp.clicked() {
                acts.push(Act::ActivateTab(i));
            }
            let resp = resp.on_hover_text(format!("{}\n{}", t.path.to_string_lossy(), tr!("Clic du milieu : fermer (Ctrl+W)")));
            zone = zone.union(resp.rect);
            x = r.right() + 22.0;
        }
        self.verre(ui, zone, 8.0);
        zone
    }

    /// Dossier, titre d'affiche (nom sans extension), données techniques. Renvoie le rectangle
    /// du bloc.
    #[allow(clippy::too_many_arguments)]
    fn entete(&self, ui: &Ui, la: &La, dossier: &str, titre: &str, taille: f32, max_w: f32, infos: &[String]) -> Rect {
        let p = self.pal;
        let d = texte_max(ui, pos2(la.x0, la.y(46.0)), Align2::LEFT_TOP, dossier, fb(13.0), p.muted, max_w);
        let mut size = taille * la.k;
        let w = ui.painter().layout_no_wrap(titre.to_string(), fd(size), p.text).size().x;
        if w > max_w {
            size = (size * max_w / w).max(taille * la.k * 0.55);
        }
        let t = texte_max(ui, pos2(la.x0 - 3.0, la.y(62.0)), Align2::LEFT_TOP, titre, fd(size), p.text, max_w);
        let mut x = la.x0;
        let mut zone = d.union(t);
        for (i, s) in infos.iter().enumerate() {
            let gw = ui.painter().layout_no_wrap(s.clone(), mono(13.0), p.text).size().x;
            if x + gw > la.x0 + max_w {
                break;
            }
            let r = texte(ui, pos2(x, t.bottom() + 6.0), Align2::LEFT_TOP, s, mono(13.0), if i == 0 { p.text } else { p.muted });
            zone = zone.union(r);
            x = r.right() + 18.0;
        }
        self.verre(ui, zone, 12.0);
        zone
    }

    /// Liste du dossier (comme un dos de disque) : position, puis les fichiers autour du fichier
    /// ouvert. Clic : ouvrir à la place. Renvoie la zone.
    #[allow(clippy::too_many_arguments)]
    fn liste(&mut self, ui: &Ui, lx0: f32, x1: f32, y0: f32, max_rows: usize, nb: &[PathBuf], cur: Option<usize>, acts: &mut Vec<Act>) -> Rect {
        let p = self.pal;
        if nb.len() < 2 || max_rows < 2 || self.dessins == 0 {
            return Rect::NOTHING;
        }
        let ci = cur.unwrap_or(0);
        let mut zone = texte(ui, pos2(x1, y0), Align2::RIGHT_TOP, &format!("{} / {}", ci + 1, nb.len()), mono(12.0), p.muted);
        let n = max_rows.min(nb.len());
        let start = ci.saturating_sub(2).min(nb.len() - n);
        let pas = (26.0 * self.hab.densite()).round();
        let mut y = y0 + pas;
        for (i, path) in nb.iter().enumerate().skip(start).take(n) {
            let c = Some(i) == cur;
            let cy = y + 12.0;
            let row = Rect::from_min_max(pos2(lx0 - 16.0, y), pos2(x1 + 4.0, y + 24.0));
            let r = ui.interact(row, egui::Id::unique(("liste", i)), Sense::click());
            if c {
                ui.painter().rect_filled(Rect::from_min_size(pos2(lx0 - 14.0, cy - 9.0), vec2(2.5, 18.0)), CornerRadius::ZERO, p.accent);
            }
            let num = texte(ui, pos2(lx0, cy), Align2::LEFT_CENTER, &format!("{:02}", i + 1), mono(12.0), if c { p.accent } else { p.muted });
            let size = self.taille(path);
            let sr = texte(ui, pos2(x1, cy), Align2::RIGHT_CENTER, &kind::human_size(size), mono(12.0), p.muted);
            let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let fg = if c || r.hovered() { p.text } else { p.text.gamma_multiply(0.82) };
            texte_max(ui, pos2(num.left() + 30.0, cy), Align2::LEFT_CENTER, &name, if c { fb(14.0) } else { f(14.0) }, fg, sr.left() - num.left() - 42.0);
            if r.clicked() && !c {
                acts.push(Act::OpenPath(path.clone()));
            }
            zone = zone.union(row);
            y += pas;
        }
        self.verre(ui, zone, 8.0);
        zone
    }

    /// Zone de verre sous un texte posé sur le fond : avec le fond « Windows » (net), le texte
    /// reste lisible quelle que soit la partie du bureau qui passe dessous.
    fn verre(&self, ui: &Ui, r: Rect, marge: f32) {
        if r.is_positive() {
            self.hab.marquer(ui.ctx(), r.expand(marge), 10.0);
        }
    }

    /// Compteur d'affiche (grand nombre + petit total), en bas à gauche.
    fn compteur(&self, ui: &Ui, la: &La, bas: f32, grand: &str, taille: f32, petit: &str) -> Rect {
        let p = self.pal;
        let c = texte(ui, pos2(la.x0 - 4.0, bas), Align2::LEFT_BOTTOM, grand, fd(taille * la.k), p.text);
        let r2 = texte(ui, pos2(c.right() + 10.0, c.bottom() - taille * la.k * 0.21), Align2::LEFT_BOTTOM, petit, f(20.0 * la.k.max(0.8)), p.muted);
        self.verre(ui, c.union(r2), 10.0);
        c
    }

    /// Bouton de format (choix dans une liste) suivi du bouton principal, alignés à droite sur
    /// `x1`. Renvoie (format cliqué ?, principal cliqué ?, zone).
    #[allow(clippy::too_many_arguments)]
    fn format_et_action(&self, ui: &Ui, x1: f32, ym: f32, inv: bool, fmt: &str, fmt_info: &str, action: &str, ic: Icon, info: &str, w_action: f32) -> (Response, bool, Rect) {
        let p = self.pal;
        let rx = Rect::from_min_size(pos2(x1 - w_action, ym - 18.0), vec2(w_action, 36.0));
        let go = btn(ui, "action", rx, Genre::Principal, false, inv, action, Some(ic), info, &p).clicked();
        let fw = (ui.painter().layout_no_wrap(fmt.to_string(), f(14.0), p.text).size().x + 28.0).max(64.0);
        let rf = Rect::from_min_size(pos2(rx.left() - fw - 8.0, ym - 18.0), vec2(fw, 36.0));
        let fr = btn(ui, "format", rf, Genre::Secondaire, false, inv, fmt, None, fmt_info, &p);
        self.verre(ui, rf.union(rx), 6.0);
        (fr, go, rf.union(rx))
    }

    // -----------------------------------------------------------------------------------------
    // A « Onde »
    // -----------------------------------------------------------------------------------------

    fn draw_a(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let ec = ui.max_rect();
        let la = La::new(ec);
        let kind = self.tabs[self.active].kind;
        let depuis = self.last_move.elapsed().as_secs_f32();
        let moved = depuis < 2.5;
        let media_playing = self.tabs[self.active].player().map(|p| p.playing()).unwrap_or(false);
        // Vidéo : la vidéo occupe toute la fenêtre ; le reste apparaît au mouvement ou en pause.
        // Vue épurée (Tab) : seulement le contenu, le reste au mouvement de la souris.
        let cache = if kind == Kind::Video { media_playing } else { !self.panels };
        let chrome = !cache || moved;
        self.chrome = chrome;
        if cache && moved {
            // une image de plus pour cacher le reste quand la souris s'arrête (rien au repos)
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(2.55 - depuis));
        }
        // 1re image : sans lire le dossier (la liste arrive à l'image suivante)
        let nb = if self.dessins == 0 { Arc::default() } else { self.neighbours(self.active) };
        let pos = nb.iter().position(|q| *q == self.tabs[self.active].path);
        let busy_err = matches!(self.tabs[self.active].view, View::Error(_));
        if busy_err {
            self.a_erreur(ui, &la, acts);
            return;
        }
        match kind {
            Kind::Audio => self.a_son(ui, &la, chrome, &nb, pos, acts),
            Kind::Video => self.a_video(ui, &la, chrome, &nb, pos, acts),
            Kind::Image => self.a_image(ui, &la, chrome, &nb, pos, acts),
            Kind::Pdf | Kind::Docx => self.a_document(ui, &la, chrome, &nb, pos, acts),
            Kind::Text | Kind::Unknown => self.a_texte(ui, &la, chrome, acts),
        }
    }

    fn inv(&self) -> bool {
        self.hab.avec_image() && self.hab.verre_invisible()
    }

    fn dossier_de(path: &Path) -> String {
        path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn stem(path: &Path) -> String {
        path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn a_erreur(&mut self, ui: &mut Ui, la: &La, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let t = &self.tabs[self.active];
        let (dossier, titre, ext) = (Self::dossier_de(&t.path), Self::stem(&t.path), kind::ext(&t.path).to_uppercase());
        let msg = match &t.view {
            View::Error(e) => e.clone(),
            _ => String::new(),
        };
        let ic = self.icones_haut(ui, la, inv, acts, false);
        self.onglets(ui, la, ic.left() - 20.0, acts);
        let h = self.entete(ui, la, &dossier, &titre, 66.0, la.x1 - la.x0 - 200.0, &[ext]);
        let g = ui.painter().layout(msg, f(18.0), p.muted, la.x1 - la.x0);
        ui.painter().galley(pos2(la.x0, h.bottom() + 40.0), g, p.muted);
    }

    // ---------- Son : la forme d'onde sur l'horizon de l'image ----------

    fn a_son(&mut self, ui: &mut Ui, la: &La, chrome: bool, nb: &[PathBuf], pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let (fort, doux, acc) = (p.text, p.muted, p.accent);
        let ic = if chrome { self.icones_haut(ui, la, inv, acts, true) } else { Rect::NOTHING };
        let liste_w = if la.large() { 300.0 } else { 0.0 };
        if chrome {
            self.onglets(ui, la, ic.left() - 20.0, acts);
        }
        let (dossier, titre, ext, size) = {
            let t = &self.tabs[self.active];
            (Self::dossier_de(&t.path), Self::stem(&t.path), kind::ext(&t.path), t.size)
        };
        let ext_s = ext.clone();
        let mut infos = vec![ext.to_uppercase()];
        if let Some(pl) = self.tabs[self.active].player()
            && pl.duration > 0.0 {
                infos.push(format!("{:.0} kb/s", size as f64 * 8.0 / pl.duration / 1000.0));
            }
        infos.push(kind::human_size(size));
        if chrome {
            self.entete(ui, la, &dossier, &titre, 66.0, la.x1 - la.x0 - liste_w - 60.0, &infos);
            if liste_w > 0.0 {
                let rows = ((la.y(400.0) - la.y(130.0)) / 26.0) as usize;
                self.liste(ui, la.x1 - liste_w, la.x1, la.y(104.0), rows.min(9), nb, pos, acts);
            }
        }
        let (ext_l, extrait) = (ext_s.as_str(), self.extrait);
        let choix = extraits(Kind::Audio, ext_l);
        let t = &mut self.tabs[self.active];
        let Tab { view, sel, .. } = t;
        let View::Media(m) = view else { return };
        if let Some(e) = &m.err {
            texte(ui, pos2(la.x0, la.y(300.0)), Align2::LEFT_TOP, &tr!("Lecture impossible : {e}", e = e), f(18.0), p.del);
            return;
        }
        let Some(pl) = m.p.as_mut() else { return };
        boucle(pl, sel, m.loop_sel);
        let dur = pl.duration.max(0.001);
        let (x0, x1) = (la.x0, la.x1);
        let base = la.y(483.0);
        let (haut, bas) = ((170.0 * la.sy).max(60.0), (58.0 * la.sy).max(20.0));
        let xt = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
        let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
        let coupe = sel.0.is_some() || sel.1.is_some();
        let (xi, xo, xl) = (xt(a), xt(b), xt(pl.time()));
        match m.peaks.as_deref() {
            Some(pk) if !pk.is_empty() => {
                let pas = 4.0;
                let n = ((x1 - x0) / pas) as usize;
                for i in 0..n {
                    let (s0, s1) = (i * pk.len() / n, ((i + 1) * pk.len() / n).max(i * pk.len() / n + 1).min(pk.len()));
                    let v = pk[s0..s1].iter().cloned().fold(0.0f32, f32::max).sqrt().clamp(0.03, 1.0);
                    let x = x0 + i as f32 * pas + 1.0;
                    let dans = x >= xi && x <= xo;
                    let lu = x <= xl;
                    let c = match (lu, dans) {
                        (true, true) => acc,
                        (true, false) => acc.gamma_multiply(0.5),
                        (false, true) => fort.gamma_multiply(0.9),
                        (false, false) => fort.gamma_multiply(0.38),
                    };
                    ui.painter().rect_filled(Rect::from_min_max(pos2(x, base - haut * v), pos2(x + 2.5, base - 1.0)), CornerRadius::ZERO, c);
                    ui.painter().rect_filled(Rect::from_min_max(pos2(x, base + 1.0), pos2(x + 2.5, base + 1.0 + bas * v)), CornerRadius::ZERO, c.gamma_multiply(0.38));
                }
            }
            _ => {
                texte(ui, pos2((x0 + x1) / 2.0, base - 30.0), Align2::CENTER_CENTER, tr!("Analyse de la forme d'onde…"), f(14.0), doux);
            }
        }
        let (yh, yb) = (base - haut - 30.0, base + bas + 8.0);
        crochets(ui, xi, xo, yh, yb, coupe, a, b, acc, doux);
        ui.painter().vline(xl, (base - haut - 8.0)..=yb, Stroke::new(1.0, fort));
        ui.painter().rect_filled(Rect::from_center_size(pos2(xl, base - haut - 8.0), vec2(7.0, 7.0)), CornerRadius::ZERO, fort);
        regle(ui, x0, x1, yb + 14.0, dur, doux);
        let zone = Rect::from_min_max(pos2(x0 - 8.0, yh - 10.0), pos2(x1 + 8.0, yb + 4.0));
        glisser(ui, "onde", zone, x0, x1, pl, sel, (xi, xo), &[]);
        self.hab.marquer(ui.ctx(), Rect::from_min_max(zone.min - vec2(4.0, 0.0), pos2(zone.max.x + 4.0, yb + 36.0)), 10.0);

        // bas : compteur, lecture, extrait
        if !chrome {
            return;
        }
        let now = pl_time(&mut self.tabs[self.active]);
        let cpt = self.compteur_media(ui, la, now, dur);
        let t = &mut self.tabs[self.active];
        let View::Media(m) = &mut t.view else { return };
        let Some(pl) = m.p.as_mut() else { return };
        let ym = cpt.center().y + 4.0;
        let x0t = cpt.right() + 120.0 * la.k;
        let x = transport(ui, x0t, ym, pl, &mut m.loop_sel, inv, &p, false, acts);
        self.hab.marquer(ui.ctx(), Rect::from_min_max(pos2(x0t - 22.0, ym - 30.0), pos2(x.max(x0t) + 18.0, ym + 30.0)), 10.0);
        let (lab, info) = choix.iter().find(|c| c.0 == extrait).or(choix.first()).map(|c| (c.1.clone(), c.2.clone())).unwrap_or_default();
        let (fr, go, _) = self.format_et_action(ui, la.x1, ym, inv, &lab, &tr!("Format de l'extrait : {f}", f = info), tr!("Extraire"), Icon::Scissors, tr!("Enregistrer l'extrait à côté (sans écraser)"), 116.0);
        menu_extrait(&fr, &choix, extrait, acts);
        if go {
            acts.push(Act::Extract);
        }
    }

    fn compteur_media(&self, ui: &Ui, la: &La, now: f64, dur: f64) -> Rect {
        self.compteur(ui, la, la.y(748.0), &mmss(now), 84.0, &format!("/ {}", mmss(dur)))
    }

    // ---------- Vidéo : la vidéo est le fond ----------

    fn a_video(&mut self, ui: &mut Ui, la: &La, chrome: bool, nb: &[PathBuf], pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let (fort, doux, acc) = (p.text, p.muted, p.accent);
        let ec = la.ec;
        let mut cuts: Vec<Rect> = Vec::new();
        // Copie CPU : la vidéo est dans le tampon, sous l'interface, plein cadre. Affichage GPU
        // direct : la vidéo est une sous-fenêtre au-dessus de l'interface ; elle s'arrête au-dessus
        // du bas (frise, commandes, toujours visibles), et le haut (titre, liste) ne s'affiche
        // que sur l'image arrêtée qui la remplace en pause : rien n'est jamais posé sur la vidéo.
        let bas_video = la.y(530.0) - 42.0;
        let (gpu, fixe, vrect) = {
            let t = &mut self.tabs[self.active];
            let View::Media(m) = &mut t.view else { return };
            let gpu = m.p.as_ref().is_some_and(|p| p.hw_render);
            let zone = if gpu { Rect::from_min_max(ec.min, pos2(ec.right(), bas_video)) } else { ec };
            // sous-titres au-dessus de la frise quand elle est affichée
            video_dans(ui, zone, m, &p, (chrome && !gpu).then(|| la.y(530.0) - 46.0));
            if m.err.is_some() || m.p.is_none() {
                return;
            }
            (gpu, m.still.is_some(), m.vrect.unwrap_or(zone))
        };
        let haut = chrome && (!gpu || fixe);
        let bas = chrome || gpu;
        self.chrome = haut || bas;
        // GPU en lecture : les icônes du haut seulement si elles tombent à côté de la vidéo
        let icones = haut || (chrome && gpu && !vrect.intersects(Rect::from_min_max(pos2(la.x1 - 200.0, la.y(40.0)), pos2(la.x1, la.y(72.0)))));
        if icones {
            let ic = self.icones_haut(ui, la, inv, acts, true);
            if haut {
                self.onglets(ui, la, ic.left() - 20.0, acts);
            }
        }
        if haut {
            let (dossier, titre, ext, size, pl_info) = {
                let t = &mut self.tabs[self.active];
                let (d, ti, e, s) = (Self::dossier_de(&t.path), Self::stem(&t.path), kind::ext(&t.path), t.size);
                let info = t.player().map(|pl| (pl.size, pl.duration)).unwrap_or(((0, 0), 0.0));
                (d, ti, e, s, info)
            };
            let mut infos = vec![ext.to_uppercase()];
            if pl_info.0.0 > 0 {
                infos.push(format!("{} × {}", pl_info.0.0, pl_info.0.1));
            }
            if pl_info.1 > 0.0 {
                infos.push(format!("{:.1} Mb/s", size as f64 * 8.0 / pl_info.1 / 1e6).replace('.', if socle::i18n::current() == "fr" { "," } else { "." }));
            }
            infos.push(kind::human_size(size));
            let liste_w = if la.large() { 300.0 } else { 0.0 };
            self.entete(ui, la, &dossier, &titre, 66.0, la.x1 - la.x0 - liste_w - 60.0, &infos);
            if liste_w > 0.0 {
                self.liste(ui, la.x1 - liste_w, la.x1, la.y(104.0), 6, nb, pos, acts);
            }
        }
        let (ext_s, extrait) = (kind::ext(&self.tabs[self.active].path), self.extrait);
        let choix = extraits(Kind::Video, &ext_s);
        let sfind = {
            let t = &self.tabs[self.active];
            matches!(&t.view, View::Media(m) if m.sfind_open)
        };
        // L1 : la barre de recherche reste affichée pendant la saisie, même sans la souris
        if sfind {
            self.subs_find(ui.ctx());
        }
        let t = &mut self.tabs[self.active];
        let Tab { view, sel, .. } = t;
        let View::Media(m) = view else { return };
        let Some(pl) = m.p.as_mut() else { return };
        boucle(pl, sel, m.loop_sel);
        if !bas {
            return;
        }
        let dur = pl.duration.max(0.001);
        let (x0, x1) = (la.x0, la.x1);
        let (fy0, fh) = (la.y(530.0), (62.0 * la.sy).max(40.0));
        let xt = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
        let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
        let coupe = sel.0.is_some() || sel.1.is_some();
        let (xi, xo, xl) = (xt(a), xt(b), xt(pl.time()));
        // frise : les images de la vidéo, recadrées au format des tuiles
        let n = (((x1 - x0) / 100.0).round() as usize).clamp(4, 16);
        let iw = (x1 - x0) / n as f32;
        let nth = m.thumbs.len();
        for k in 0..n {
            let r = Rect::from_min_size(pos2(x0 + k as f32 * iw, fy0), vec2(iw - 1.0, fh));
            let idx = (((k as f32 + 0.5) / n as f32) * nth as f32) as usize;
            let tex = (0..nth).flat_map(|d| [idx.saturating_sub(d), (idx + d).min(nth.saturating_sub(1))]).find_map(|i| m.thumbs.get(i).and_then(|t| t.as_ref()));
            match tex {
                Some(t) => {
                    let s = t.size_vec2();
                    let (ra, ta) = (r.width() / r.height(), s.x / s.y);
                    let uv = if ta > ra {
                        let w = ra / ta;
                        Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
                    } else {
                        let h = ta / ra;
                        Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
                    };
                    ui.painter().image(t.id(), r, uv, Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(90));
                }
            }
        }
        let voile = Color32::from_black_alpha(115);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x0, fy0), pos2(xi, fy0 + fh)), CornerRadius::ZERO, voile);
        ui.painter().rect_filled(Rect::from_min_max(pos2(xo, fy0), pos2(x1, fy0 + fh)), CornerRadius::ZERO, voile);
        let (yh, yb) = (fy0 - 30.0, fy0 + fh + 8.0);
        crochets(ui, xi, xo, yh, yb, coupe, a, b, acc, doux);
        if coupe {
            for (xx, dx) in [(xi, 1.0), (xo, -1.0)] {
                ui.painter().rect_stroke(Rect::from_min_max(pos2(xx.min(xx + 3.0 * dx), fy0), pos2(xx.max(xx + 3.0 * dx), fy0 + fh)), CornerRadius::ZERO, Stroke::new(1.5, acc), egui::StrokeKind::Inside);
            }
            ui.painter().hline(xi..=xo, fy0, Stroke::new(1.5, acc));
            ui.painter().hline(xi..=xo, fy0 + fh, Stroke::new(1.5, acc));
        }
        // repères : points forts (L2) en blanc, phrases trouvées (L1) en accent
        let mut marks: Vec<Mark> = m.moments.iter().flatten().map(|x| (x.t, fort.gamma_multiply(0.85), tr!("Point fort à {t} · +{g} dB   (N suivant · E exporter ±10 s)", t = hms(x.t), g = format!("{:.0}", x.gain)))).collect();
        if sfind {
            marks.extend(m.sfind_hits.iter().map(|t| (*t + m.sub_offset, acc, tr!("« {q} » à {t}", q = m.sfind.trim(), t = hms(*t + m.sub_offset)))));
        }
        let hover = ui.input(|i| i.pointer.hover_pos());
        let mut tip: Option<String> = None;
        for (t, c, label) in &marks {
            let x = xt(*t);
            let y = fy0 - 6.0;
            ui.painter().add(egui::Shape::convex_polygon(vec![pos2(x - 4.0, y - 6.0), pos2(x + 4.0, y - 6.0), pos2(x, y)], *c, Stroke::NONE));
            if hover.is_some_and(|h| (h.x - x).abs() < 6.0 && h.y > y - 10.0 && h.y < fy0 + fh) {
                tip = Some(label.clone());
            }
        }
        if let Some(tip) = tip {
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("repere"), egui::PopupAnchor::Pointer).show(|ui| ui.label(tip));
        }
        ui.painter().vline(xl, (fy0 - 14.0)..=yb, Stroke::new(2.0, fort));
        regle(ui, x0, x1, yb + 10.0, dur, doux);
        let zone = Rect::from_min_max(pos2(x0 - 8.0, yh - 10.0), pos2(x1 + 8.0, yb + 4.0));
        let snaps: Vec<f64> = marks.iter().map(|m| m.0).collect();
        glisser(ui, "frise", zone, x0, x1, pl, sel, (xi, xo), &snaps);

        // bas : compteur, lecture, capture, extrait
        let cpt = texte(ui, pos2(la.x0 - 4.0, la.y(748.0)), Align2::LEFT_BOTTOM, &mmss(pl.time()), fd(84.0 * la.k), fort);
        texte(ui, pos2(cpt.right() + 10.0, cpt.bottom() - 84.0 * la.k * 0.21), Align2::LEFT_BOTTOM, &format!("/ {}", mmss(dur)), f(20.0 * la.k.max(0.8)), doux);
        let ym = cpt.center().y + 4.0;
        let mut x = cpt.right() + 120.0 * la.k;
        x = transport_base(ui, x, ym, pl, inv, &p, acts);
        x += 22.0;
        let has_subs = m.subs.is_some();
        let tip = if has_subs { tr!("Sous-titres (V)") } else { tr!("Charger des sous-titres…") };
        if btn(ui, "st", Rect::from_min_size(pos2(x, ym - 18.0), vec2(36.0, 36.0)), Genre::Icone, has_subs && m.subs_on, inv, "", Some(Icon::Subs), tip, &p).clicked() {
            if has_subs {
                m.subs_on = !m.subs_on;
            } else {
                acts.push(Act::LoadSubs);
            }
        }
        x += 42.0;
        x = vitesse_volume(ui, x, ym, pl, inv, &p);
        let _ = x;
        let (lab, info) = choix.iter().find(|c| c.0 == extrait).or(choix.first()).map(|c| (c.1.clone(), c.2.clone())).unwrap_or_default();
        let (fr, go, zr) = self.format_et_action(ui, la.x1, ym, inv, &lab, &tr!("Format de l'extrait : {f}", f = info), tr!("Extraire"), Icon::Scissors, tr!("Enregistrer l'extrait à côté (Ctrl+S)"), 116.0);
        if let Some(r) = menu_extrait(&fr, &choix, extrait, acts) {
            cuts.push(r);
        }
        if go {
            acts.push(Act::Extract);
        }
        let cap = Rect::from_min_size(pos2(zr.left() - 44.0, ym - 18.0), vec2(36.0, 36.0));
        if btn(ui, "capture", cap, Genre::Icone, false, inv, "", Some(Icon::Camera), tr!("Capturer l'image (C)"), &p).clicked() {
            acts.push(Act::Capture);
        }
        // seul un menu ouvert (format) peut passer sur la vidéo : il est découpé
        self.occl.extend(cuts);
    }

    // ---------- Image : la photo entière, nette, sur sa propre version floue ----------

    fn a_image(&mut self, ui: &mut Ui, la: &La, chrome: bool, nb: &[PathBuf], pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let (dossier, titre, ext, size, modified) = {
            let t = &self.tabs[self.active];
            (Self::dossier_de(&t.path), Self::stem(&t.path), kind::ext(&t.path), t.size, t.modified)
        };
        let ir = if la.large() {
            Rect::from_min_max(pos2((la.x1 - 704.0 * la.k).max(la.x0 + 400.0 * la.k), la.y(92.0)), pos2(la.x1, la.y(488.0)))
        } else {
            Rect::from_min_max(pos2(la.x0, la.y(220.0)), pos2(la.x1, la.y(488.0)))
        };
        let (zoom, full, dims, dirty, frames) = {
            let View::Image(v) = &mut self.tabs[self.active].view else { return };
            let z = image_canvas(ui, ir, v, &p, None, true);
            (z, v.full, v.dims(), !v.history.is_empty(), v.frames)
        };
        if !chrome {
            return;
        }
        let ic = self.icones_haut(ui, la, inv, acts, true);
        self.onglets(ui, la, ic.left() - 20.0, acts);
        let mut infos = vec![ext.to_uppercase()];
        if dims.0 > 0 {
            infos.push(format!("{} × {}", dims.0, dims.1));
            infos.push(format!("{} Mpx", kind::dec(format!("{:.1}", (dims.0 as f64 * dims.1 as f64) / 1e6))));
        }
        if frames > 1 {
            infos.push(tr!("{n} image|{n} images", n = frames));
        }
        infos.push(kind::human_size(size));
        let max_w = if la.large() { ir.left() - la.x0 - 30.0 } else { la.x1 - la.x0 - 180.0 };
        let h = self.entete(ui, la, &dossier, &titre, 66.0, max_w, &infos);
        if let Some((d, hr)) = date_heure(modified).filter(|_| la.large()) {
            texte(ui, pos2(la.x0, h.bottom() + 30.0 * la.sy), Align2::LEFT_TOP, &format!("{d}  {hr}"), mono(13.0), p.muted);
        }
        if let Some(z) = zoom {
            texte(ui, pos2(ir.left() - 14.0, z.1.bottom()), Align2::RIGHT_BOTTOM, &tr!("{p} %", p = format!("{:.0}", z.0 * 100.0)), mono(13.0), p.muted);
        }
        // bande du dossier : vraies proportions ; les fichiers qui ne sont pas des images sont
        // des fiches (icône, extension)
        if full {
            self.assurer_planche(ui.ctx(), nb, pos);
        }
        let strip_y = la.y(532.0);
        let strip_h = (70.0 * la.sy).clamp(44.0, 96.0);
        self.bande(ui, la.x0, la.x1, strip_y, strip_h, nb, pos, acts);
        // bas : position, outils, conversion
        let total = nb.len().max(1);
        let cpt = if nb.is_empty() {
            Rect::from_min_size(pos2(la.x0, la.y(748.0) - 90.0 * la.k), vec2(60.0 * la.k, 90.0 * la.k))
        } else {
            self.compteur(ui, la, la.y(748.0), &format!("{}", pos.map_or(1, |i| i + 1)), 96.0, &format!("/ {total}"))
        };
        let ym = cpt.center().y + 6.0;
        let mut x = cpt.right() + 120.0 * la.k;
        let ico = |ui: &Ui, x: &mut f32, id: &str, ic: Icon, info: &str| -> bool {
            let r = Rect::from_min_size(pos2(*x, ym - 18.0), vec2(36.0, 36.0));
            *x += 42.0;
            btn(ui, id, r, Genre::Icone, false, inv, "", Some(ic), info, &p).clicked()
        };
        if ico(ui, &mut x, "prec", Icon::ArrowLeft, tr!("Fichier précédent (←)")) {
            acts.push(Act::Neighbour(-1));
        }
        if ico(ui, &mut x, "suiv", Icon::ArrowRight, tr!("Fichier suivant (→)")) {
            acts.push(Act::Neighbour(1));
        }
        x += 22.0;
        if ico(ui, &mut x, "rotg", Icon::RotL, tr!("Pivoter à gauche (Maj+R)")) {
            acts.push(Act::Edit("Pivoter à gauche"));
        }
        if ico(ui, &mut x, "rotd", Icon::RotR, tr!("Pivoter à droite (R)")) {
            acts.push(Act::Edit("Pivoter à droite"));
        }
        if ico(ui, &mut x, "mir", Icon::FlipH, tr!("Miroir horizontal")) {
            acts.push(Act::Edit("Miroir horizontal"));
        }
        if ico(ui, &mut x, "rog", Icon::Crop, tr!("Rogner (T : table)")) {
            acts.push(Act::Crop);
        }
        let rr = Rect::from_min_size(pos2(x, ym - 18.0), vec2(36.0, 36.0));
        x += 42.0;
        let resp = btn(ui, "taille", rr, Genre::Icone, false, inv, "", Some(Icon::Resize), tr!("Redimensionner"), &p);
        menu_taille(&resp, acts);
        if dirty {
            x += 22.0;
            if ico(ui, &mut x, "annuler", Icon::Undo, tr!("Annuler (Ctrl+Z)")) {
                acts.push(Act::Undo);
            }
            if ico(ui, &mut x, "enreg", Icon::Save, tr!("Enregistrer une copie (Ctrl+S) · Ctrl+Maj+S : remplacer l'original")) {
                acts.push(Act::Save(false));
            }
        }
        let _ = x;
        self.a_convertir(ui, la.x1, ym, inv, acts);
    }

    /// Bouton de format de conversion + « Convertir » (A, image et documents).
    fn a_convertir(&mut self, ui: &Ui, x1: f32, ym: f32, inv: bool, acts: &mut Vec<Act>) -> Rect {
        let Some(t) = self.tabs.get(self.active) else { return Rect::NOTHING };
        let (k, ext) = (t.kind, kind::ext(&t.path));
        let targets = convert::targets(k, &ext);
        if targets.is_empty() {
            return Rect::NOTHING;
        }
        if self.target.is_none_or(|x| !targets.contains(&x)) {
            self.target = targets.first().copied();
        }
        let Some(tg) = self.target else { return Rect::NOTHING };
        let busy = self.job.is_some();
        let (fr, go, zone) = self.format_et_action(ui, x1, ym, inv, tg.label(), &tr!("Format : {f}", f = targets.iter().map(|t| t.label()).collect::<Vec<_>>().join(", ")), tr!("Convertir"), Icon::Convert, tr!("Convertir (à côté de l'original)"), 128.0);
        let mut z = zone;
        if let Some(r) = menu_formats(&fr, &targets, tg, k, acts) {
            z = z.union(r);
        }
        if go && !busy {
            acts.push(Act::Convert);
        }
        z
    }

    // ---------- Documents : la page lue, pleine hauteur ----------

    fn a_document(&mut self, ui: &mut Ui, la: &La, chrome: bool, nb: &[PathBuf], pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let ec = la.ec;
        let liste_w = if la.large() { 190.0 } else { 0.0 };
        let gauche = if ec.width() >= 900.0 { la.x0 + 380.0 * la.k.min(1.0) } else { la.x0 };
        // fenêtre étroite : pas de colonne à gauche, la page commence sous le titre
        let haut = if gauche > la.x0 { ec.top() + 24.0 } else { la.y(230.0) };
        let col = Rect::from_min_max(pos2(gauche, haut), pos2(la.x1 - liste_w - if liste_w > 0.0 { 40.0 } else { 0.0 }, ec.bottom() - if gauche > la.x0 { 24.0 } else { 90.0 }));
        let (dossier, titre, ext, size) = {
            let t = &self.tabs[self.active];
            (Self::dossier_de(&t.path), Self::stem(&t.path), kind::ext(&t.path), t.size)
        };
        let mut infos = vec![ext.to_uppercase()];
        let mut pages = (0u32, 0u32);
        {
            let hist = &mut self.s.search_history;
            match &mut self.tabs[self.active].view {
                View::Pdf(v) => {
                    pdf_pages(ui, col, v, &p, true);
                    pages = (v.page, v.pages);
                    if v.pages > 0 {
                        infos.push(tr!("{n} page|{n} pages", n = v.pages));
                    }
                    if let Some((w, h)) = v.sizes.first() {
                        infos.push(format_papier(*w, *h));
                    }
                }
                View::Docx(b) => {
                    infos.push(tr!("{n} mot|{n} mots", n = docx::word_count(b)));
                    docx_page(ui, col, b, &p);
                    self.nets.push(col);
                }
                View::DocxLoading(_) => {
                    texte(ui, col.center(), Align2::CENTER_CENTER, tr!("Ouverture du document…"), f(15.0), p.muted);
                }
                _ => {}
            }
            let _ = hist;
        }
        infos.push(kind::human_size(size));
        if !chrome {
            return;
        }
        let ic = self.icones_haut(ui, la, inv, acts, true);
        self.onglets(ui, la, (ic.left() - 20.0).min(col.left() - 20.0).max(la.x0 + 200.0), acts);
        let left_w = if gauche > la.x0 { gauche - la.x0 - 30.0 } else { la.x1 - la.x0 - 200.0 };
        self.entete(ui, la, &dossier, &titre, 66.0, left_w, &infos);
        if liste_w > 0.0 {
            self.liste(ui, la.x1 - liste_w, la.x1, la.y(104.0), 9, nb, pos, acts);
        }
        let is_pdf = matches!(self.tabs[self.active].view, View::Pdf(_));
        if is_pdf && gauche > la.x0 {
            // recherche (Ctrl+F) et bande des pages
            let ys = la.y(196.0);
            let hist = &mut self.s.search_history;
            let View::Pdf(v) = &mut self.tabs[self.active].view else { return };
            let hits = pdf_find(ui, Rect::from_min_size(pos2(la.x0, ys - 4.0), vec2(left_w, 30.0)), v, &p, hist, inv);
            let (pw, ph, g) = (40.0, 56.0, 12.0);
            let cols = (((left_w + g) / (pw + g)) as u32).clamp(2, 6);
            let y_grid = ys + 44.0;
            let y_max = la.y(748.0) - 120.0 * la.k - 70.0;
            let rows = (((y_max - y_grid) / (ph + 26.0)).floor() as u32).clamp(0, 4);
            let n = (cols * rows).min(v.pages);
            let start = if n == 0 { 0 } else { v.page.saturating_sub(n / 2).min(v.pages - n) };
            for j in 0..n {
                let i = start + j;
                let (cx, cy) = (j % cols, j / cols);
                let r = Rect::from_min_size(pos2(la.x0 + cx as f32 * (pw + g), y_grid + cy as f32 * (ph + 26.0)), vec2(pw, ph));
                match v.mini.get(&i) {
                    Some(t) => {
                        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => {
                        ui.painter().rect_filled(r, cr(1.0), Color32::from_gray(250));
                        if !v.pending.contains(&(i, MINI_PAGE)) {
                            v.pending.insert((i, MINI_PAGE));
                            let _ = v.w.req.send((i, MINI_PAGE));
                        }
                    }
                }
                if i == v.page {
                    ui.painter().rect_stroke(r.expand(4.0), cr(4.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
                }
                if hits.contains(&i) {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() + 6.0), vec2(pw, 2.5)), CornerRadius::ZERO, p.accent);
                }
                let resp = ui.interact(r, egui::Id::unique(("pg", i)), Sense::click());
                if resp.clicked() {
                    v.scroll_to = Some(i);
                }
                resp.on_hover_text(tr!("page {p}", p = i + 1));
            }
        }
        // bas à gauche : page d'affiche et navigation ; bas à droite : conversion
        let ymb = ec.bottom() - 56.0 * la.sy.min(1.0);
        if is_pdf {
            let cpt = self.compteur(ui, la, la.y(748.0), &format!("{}", pages.0 + 1), 120.0, &format!("/ {}", pages.1));
            if gauche <= la.x0 {
                // fenêtre étroite : la navigation passe par le clavier (← →, Ctrl+F, + −)
                self.a_convertir(ui, la.x1, ymb, inv, acts);
                return;
            }
            let ym = cpt.top() - 26.0;
            let mut x = la.x0;
            let View::Pdf(v) = &mut self.tabs[self.active].view else { return };
            let ico = |ui: &Ui, x: &mut f32, id: &str, ic: Icon, actif: bool, info: &str| -> bool {
                let r = Rect::from_min_size(pos2(*x, ym - 18.0), vec2(36.0, 36.0));
                *x += 42.0;
                btn(ui, id, r, Genre::Icone, actif, inv, "", Some(ic), info, &p).clicked()
            };
            if ico(ui, &mut x, "pprec", Icon::ArrowLeft, false, tr!("Page précédente (←)")) {
                v.scroll_to = Some(v.page.saturating_sub(1));
            }
            if ico(ui, &mut x, "psuiv", Icon::ArrowRight, false, tr!("Page suivante (→)")) {
                v.scroll_to = Some((v.page + 1).min(v.pages.saturating_sub(1)));
            }
            x += 22.0;
            if ico(ui, &mut x, "cherche", Icon::Search, v.find_open, tr!("Rechercher (Ctrl+F)")) {
                v.find_open = !v.find_open;
                v.focus_find = v.find_open;
            }
            if ico(ui, &mut x, "copie", Icon::Copy, false, tr!("Copier le texte de la page")) {
                v.copy_page = Some(v.page);
            }
            let zr = Rect::from_min_size(pos2(x + 8.0, ym - 16.0), vec2(64.0, 32.0));
            let z = btn(ui, "zoom", zr, Genre::Secondaire, false, inv, &tr!("{p} %", p = format!("{:.0}", v.zoom * 100.0)), None, tr!("Zoom (+ / −, Ctrl + molette) · clic : 100 %"), &p);
            if z.clicked() {
                v.zoom = 1.0;
            }
        }
        self.a_convertir(ui, la.x1, ymb, inv, acts);
    }

    // ---------- Texte et code ----------

    fn a_texte(&mut self, ui: &mut Ui, la: &La, chrome: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let inv = self.inv();
        let ec = la.ec;
        let (dossier, titre, ext, size) = {
            let t = &self.tabs[self.active];
            (Self::dossier_de(&t.path), t.name(), kind::ext(&t.path), t.size)
        };
        let ic = self.icones_haut(ui, la, inv, acts, true);
        self.onglets(ui, la, ic.left() - 20.0, acts);
        let (lines, enc, dirty, truncated) = match &self.tabs[self.active].view {
            View::Text(v) => (v.text.lines().count(), v.enc.label(), v.text != v.saved, v.truncated),
            _ => (0, "UTF-8", false, false),
        };
        let mut infos = vec![ext.to_uppercase(), tr!("{n} ligne|{n} lignes", n = lines), enc.to_string(), kind::human_size(size)];
        if truncated {
            infos.push(tr!("tronqué à 8 Mo").into());
        }
        let h = if chrome { self.entete(ui, la, &dossier, &titre, 44.0, la.x1 - la.x0 - 200.0, &infos) } else { Rect::from_min_size(ec.min, vec2(0.0, 30.0)) };
        let bas = ec.bottom() - 76.0 * la.sy.min(1.0);
        let zone = Rect::from_min_max(pos2(la.x0 - 12.0, h.bottom() + 22.0), pos2(la.x1 + 12.0, bas));
        let base = self.hab.palette_base();
        ui.painter().rect(zone, cr(self.hab.arrondi() as f32), base.code.gamma_multiply(0.94), Stroke::new(1.0, base.border), egui::StrokeKind::Inside);
        self.nets.push(zone);
        {
            let hist = &mut self.s.search_history;
            let View::Text(v) = &mut self.tabs[self.active].view else { return };
            ui.scope_builder(UiBuilder::new().max_rect(zone.shrink(1.0)), |ui| {
                ui.set_clip_rect(zone.shrink(1.0));
                let TxtV { text, lang, wrap, ed, truncated, .. } = &mut **v;
                crate::editor::show(ui, text, lang, wrap, ed, *truncated, &base, hist);
            });
        }
        if !chrome {
            return;
        }
        let ym = (bas + ec.bottom()) / 2.0;
        let z = self.a_convertir(ui, la.x1, ym, inv, acts);
        if dirty {
            let r = Rect::from_min_size(pos2(z.left() - 136.0, ym - 18.0), vec2(128.0, 36.0));
            if btn(ui, "enreg", r, Genre::Secondaire, false, inv, tr!("Enregistrer"), Some(Icon::Save), tr!("Enregistrer (Ctrl+S) · l'original est gardé 30 jours dans Documents › Viewer › Sauvegardes"), &p).clicked() {
                acts.push(Act::Save(true));
            }
        }
    }

    /// L1 : barre « chercher une phrase » (vidéo), au-dessus de la vidéo.
    pub(super) fn subs_find(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let hist = &mut self.s.search_history;
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let View::Media(m) = &mut t.view else { return };
        if let Some(r) = subs_find_bar(ctx, m, &p, hist) {
            self.occl.push(r);
            let list = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("subs_find_field").with("liste"));
            if let Some(lr) = ctx.memory(|mem| mem.areas().is_visible(&list).then(|| mem.area_rect(list.id)).flatten()) {
                self.occl.push(lr);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pièces partagées par A et B
// ---------------------------------------------------------------------------------------------

fn pl_time(t: &mut Tab) -> f64 {
    t.player().map(|p| p.time()).unwrap_or(0.0)
}

/// Format du papier d'une page PDF (« A4 », sinon en mm) ; Windows.Data.Pdf donne la taille en
/// DIP (1/96 de pouce).
pub(super) fn format_papier(w: f32, h: f32) -> String {
    let (a, b) = ((w.min(h) / 96.0 * 25.4).round(), (w.max(h) / 96.0 * 25.4).round());
    match (a as u32, b as u32) {
        (209..=211, 296..=298) => "A4".into(),
        (147..=149, 209..=211) => "A5".into(),
        (296..=298, 419..=421) => "A3".into(),
        (215..=216, 279..=280) => "Letter".into(),
        _ => format!("{a:.0} × {b:.0} mm"),
    }
}

/// Boucle sur la sélection (lecture).
pub(super) fn boucle(pl: &mut Player, sel: &(Option<f64>, Option<f64>), on: bool) {
    if let (true, (Some(a), Some(b))) = (on, *sel) {
        let t = pl.time();
        if pl.playing() && b > a && t >= b && t < b + 0.6 {
            pl.seek(a);
        }
    }
}

/// Crochets de l'extrait : traits pleins, temps au-dessus, durée au milieu. Sans coupe, des
/// crochets discrets aux deux bouts (à rapprocher pour couper).
#[allow(clippy::too_many_arguments)]
fn crochets(ui: &Ui, xi: f32, xo: f32, yh: f32, yb: f32, coupe: bool, a: f64, b: f64, acc: Color32, doux: Color32) {
    let c = if coupe { acc } else { doux.gamma_multiply(0.7) };
    for (xx, t, dx) in [(xi, a, 1.0), (xo, b, -1.0)] {
        ui.painter().vline(xx, yh..=yb, Stroke::new(1.5, c));
        ui.painter().hline(xx..=xx + 8.0 * dx, yh, Stroke::new(1.5, c));
        ui.painter().hline(xx..=xx + 8.0 * dx, yb, Stroke::new(1.5, c));
        if coupe {
            texte(ui, pos2(xx + 14.0 * dx, yh + 1.0), if dx > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, &hms(t), mono(13.0), acc);
        }
    }
    if coupe && xo - xi > 200.0 {
        texte(ui, pos2((xi + xo) / 2.0, yh + 1.0), Align2::CENTER_CENTER, &duree(b - a), fb(15.0), acc);
    }
}

/// Glisser sur l'onde ou la frise : près d'un crochet, le déplacer (la plage) ; ailleurs, se
/// déplacer dans le fichier (un clic près d'un repère y saute exactement).
#[allow(clippy::too_many_arguments)]
pub(super) fn glisser(ui: &Ui, id: &str, zone: Rect, x0: f32, x1: f32, pl: &mut Player, sel: &mut (Option<f64>, Option<f64>), crochets: (f32, f32), snaps: &[f64]) {
    let dur = pl.duration.max(0.001);
    let resp = ui.interact(zone, egui::Id::unique(("glisser", id)), Sense::click_and_drag());
    let t_of = |x: f32| (((x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64) * dur;
    let x_of = |t: f64| x0 + (x1 - x0) * (t / dur).clamp(0.0, 1.0) as f32;
    let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
    let mode_id = egui::Id::unique(("glisser-mode", id));
    let pres = |x: f32, c: f32| (x - c).abs() < 10.0;
    if resp.drag_started() || resp.clicked() {
        let q = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or_default();
        let mode: u8 = if pres(q.x, crochets.0) && (!pres(q.x, crochets.1) || q.x < crochets.0) {
            1
        } else if pres(q.x, crochets.1) {
            2
        } else {
            0
        };
        ui.data_mut(|d| d.insert_temp(mode_id, mode));
    }
    let mode: u8 = ui.data(|d| d.get_temp(mode_id)).unwrap_or(0);
    if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let t = t_of(q.x);
        let min_len = (dur * 0.005).max(0.1);
        match mode {
            1 => {
                let t = t.min(b - min_len).max(0.0);
                *sel = (Some(t), Some(b));
                pl.seek(t);
            }
            2 => {
                let t = t.max(a + min_len).min(dur);
                *sel = (Some(a), Some(t));
                pl.seek(t);
            }
            _ => {
                let snap = snaps.iter().copied().filter(|m| (x_of(*m) - q.x).abs() < 6.0).min_by(|a, b| (x_of(*a) - q.x).abs().total_cmp(&(x_of(*b) - q.x).abs()));
                pl.seek(snap.filter(|_| resp.clicked()).unwrap_or(t));
            }
        }
    }
    // plage = fichier entier : pas de coupe
    if let (Some(a), Some(b)) = *sel
        && a <= 0.01 && b >= dur - 0.01 {
            *sel = (None, None);
        }
    if let Some(h) = resp.hover_pos() {
        if pres(h.x, crochets.0) || pres(h.x, crochets.1) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let t = match mode {
            1 if resp.dragged() => a,
            2 if resp.dragged() => b,
            _ => t_of(h.x),
        };
        resp.on_hover_text_at_pointer(hms(t));
    }
}

/// Précédent, −10 s, lecture, +10 s, suivant. Renvoie la position après la rangée.
pub(super) fn transport_base(ui: &Ui, mut x: f32, ym: f32, pl: &mut Player, inv: bool, p: &Palette, acts: &mut Vec<Act>) -> f32 {
    let ico = |ui: &Ui, x: &mut f32, id: &str, ic: Icon, info: &str| -> bool {
        let r = Rect::from_min_size(pos2(*x, ym - 18.0), vec2(36.0, 36.0));
        *x += 42.0;
        btn(ui, id, r, Genre::Icone, false, inv, "", Some(ic), info, p).clicked()
    };
    if ico(ui, &mut x, "prec", Icon::StepBack, tr!("Fichier précédent (PgPréc)")) {
        acts.push(Act::Neighbour(-1));
    }
    if ico(ui, &mut x, "m10", Icon::Back10, tr!("−10 s (J)")) {
        pl.seek(pl.time() - 10.0);
    }
    let rp = Rect::from_min_size(pos2(x + 4.0, ym - 26.0), vec2(52.0, 52.0));
    let (ic, info) = if pl.playing() { (Icon::Pause, tr!("Pause (Espace)")) } else { (Icon::Play, tr!("Lecture (Espace)")) };
    if btn(ui, "lecture", rp, Genre::Principal, false, inv, "", Some(ic), info, p).clicked() {
        pl.toggle();
    }
    x += 66.0;
    if ico(ui, &mut x, "p10", Icon::Fwd10, tr!("+10 s (L)")) {
        pl.seek(pl.time() + 10.0);
    }
    if ico(ui, &mut x, "suiv", Icon::Next, tr!("Fichier suivant (PgSuiv)")) {
        acts.push(Act::Neighbour(1));
    }
    x
}

/// Rangée de lecture du son : base, boucle, vitesse, volume.
#[allow(clippy::too_many_arguments)]
fn transport(ui: &Ui, x: f32, ym: f32, pl: &mut Player, loop_sel: &mut bool, inv: bool, p: &Palette, _video: bool, acts: &mut Vec<Act>) -> f32 {
    let mut x = transport_base(ui, x, ym, pl, inv, p, acts) + 22.0;
    let info = if *loop_sel { tr!("Boucle sur l'extrait : activée") } else { tr!("Boucle sur l'extrait : désactivée") };
    if btn(ui, "boucle", Rect::from_min_size(pos2(x, ym - 18.0), vec2(36.0, 36.0)), Genre::Icone, *loop_sel, inv, "", Some(Icon::Loop), info, p).clicked() {
        *loop_sel = !*loop_sel;
    }
    x += 42.0;
    vitesse_volume(ui, x, ym, pl, inv, p)
}

/// Vitesse (clic : plus vite, clic droit : moins vite, double-clic : 1×) et volume.
pub(super) fn vitesse_volume(ui: &Ui, mut x: f32, ym: f32, pl: &mut Player, inv: bool, p: &Palette) -> f32 {
    let label = format!("{}×", kind::dec(pl.rate.to_string()));
    let rv = Rect::from_min_size(pos2(x, ym - 16.0), vec2(56.0, 32.0));
    let r = btn(ui, "vitesse", rv, Genre::Secondaire, false, inv, &label, None, tr!("Vitesse : clic pour accélérer, clic droit pour ralentir, double-clic pour 1×"), p);
    const RATES: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
    let cur = RATES.iter().position(|v| (pl.rate - v).abs() < 1e-3).unwrap_or(3);
    if r.double_clicked() {
        pl.set_rate(1.0);
    } else if r.clicked() {
        pl.set_rate(RATES[(cur + 1) % RATES.len()]);
    } else if r.secondary_clicked() {
        pl.set_rate(RATES[(cur + RATES.len() - 1) % RATES.len()]);
    }
    x += 70.0;
    let muted = pl.volume <= 0.001;
    let lvl = if muted { 0 } else { ((pl.volume * 3.0).ceil() as u8).clamp(1, 3) };
    let ri = Rect::from_center_size(pos2(x + 8.0, ym), vec2(26.0, 26.0));
    let ri_resp = ui.interact(ri, egui::Id::unique("muet"), Sense::click());
    icone(ui, ri.center(), 18.0, if muted { Icon::Mute } else { Icon::VolumeLevel(lvl) }, if ri_resp.hovered() { p.text } else { p.muted });
    if ri_resp.on_hover_text(tr!("Couper le son")).clicked() {
        pl.set_volume(if muted { 1.0 } else { 0.0 });
    }
    let vol = Rect::from_min_size(pos2(x + 26.0, ym - 1.0), vec2(80.0, 2.0));
    ui.painter().rect_filled(vol, CornerRadius::ZERO, p.muted.gamma_multiply(0.5));
    ui.painter().rect_filled(Rect::from_min_size(vol.min, vec2(80.0 * pl.volume.clamp(0.0, 1.0) as f32, 2.0)), CornerRadius::ZERO, p.text);
    let vr = ui.interact(vol.expand2(vec2(4.0, 8.0)), egui::Id::unique("volume"), Sense::click_and_drag());
    if let Some(q) = vr.interact_pointer_pos().filter(|_| vr.dragged() || vr.clicked()) {
        pl.set_volume((((q.x - vol.left()) / vol.width()).clamp(0.0, 1.0)) as f64);
    }
    vr.on_hover_text(tr!("Volume (↑ ↓)"));
    x + 110.0
}

/// Menu des formats d'extrait. Renvoie la zone du menu ouvert.
fn menu_extrait(fr: &Response, choix: &[(Extrait, String, String)], cur: Extrait, acts: &mut Vec<Act>) -> Option<Rect> {
    Popup::menu(fr)
        .show(|ui| {
            ui.set_min_width(220.0);
            for (e, lab, detail) in choix {
                if ui.selectable_label(*e == cur, format!("{lab}  ·  {detail}")).clicked() {
                    acts.push(Act::Extrait(*e));
                }
            }
        })
        .map(|r| r.response.rect)
}

/// Menu des formats de conversion. Renvoie la zone du menu ouvert.
fn menu_formats(fr: &Response, targets: &[Target], cur: Target, k: Kind, acts: &mut Vec<Act>) -> Option<Rect> {
    Popup::menu(fr)
        .show(|ui| {
            ui.set_min_width(240.0);
            for t in targets {
                if ui.selectable_label(*t == cur, format!("{}  ·  {}", t.label(), t.hint(k))).clicked() {
                    acts.push(Act::Target(*t));
                }
            }
        })
        .map(|r| r.response.rect)
}

/// Menu « Redimensionner ».
pub(super) fn menu_taille(resp: &Response, acts: &mut Vec<Act>) {
    Popup::menu(resp).show(|ui| {
        if ui.button(tr!("Réduire à 50 %")).clicked() {
            acts.push(Act::Edit("Réduire 50 %"));
        }
        if ui.button(tr!("Limiter à 1920 px")).clicked() {
            acts.push(Act::Edit("Limiter à 1920 px"));
        }
    });
}

/// La vidéo, ajustée dans `area` : rectangle d'affichage (la carte graphique ou la copie CPU
/// y dessine), sous-titres, clic = lecture / pause, double-clic = plein écran.
pub(super) fn video_dans(ui: &mut Ui, area: Rect, m: &mut MedV, p: &Palette, bas_sous_titres: Option<f32>) {
    m.vrect = None;
    if let Some(e) = &m.err {
        texte(ui, area.center(), Align2::CENTER_CENTER, &tr!("Lecture impossible : {e}", e = e), f(16.0), p.del);
        return;
    }
    let Some(pl) = m.p.as_mut() else { return };
    if pl.size.0 > 0 {
        let ppp = ui.ctx().pixels_per_point();
        let ns = vec2(pl.size.0 as f32, pl.size.1 as f32);
        let s = (area.width() / ns.x).min(area.height() / ns.y);
        let rect = Rect::from_center_size(area.center(), ns * s);
        let (w, h) = ((rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32);
        let k = ((3840.0 * 2160.0) / (w.max(1) * h.max(1)) as f32).sqrt().min(1.0);
        m.want = (((w as f32 * k) as u32) & !1, ((h as f32 * k) as u32) & !1);
        m.vrect = Some(rect);
    }
    if m.frame.is_none() && !pl.hw_render {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Chargement…"), f(16.0), p.text);
    }
    m.sub_rect = None;
    if let (true, Some((_, cues))) = (m.subs_on, &m.subs)
        && let Some(txt) = crate::subs::at(cues, pl.time() - m.sub_offset) {
            let vr = m.vrect.unwrap_or(area);
            let size = (vr.height() * 0.05).clamp(15.0, 42.0);
            let mut job = LayoutJob::simple(txt.to_string(), fb(size), Color32::WHITE, vr.width() * 0.8);
            job.halign = Align::Center;
            let g = ui.painter().layout_job(job);
            let gs = g.size();
            let bas = (vr.bottom() - vr.height() * 0.07).min(bas_sous_titres.unwrap_or(f32::MAX));
            let bx = Rect::from_center_size(pos2(vr.center().x, bas - gs.y / 2.0), gs + vec2(28.0, 14.0));
            ui.painter().rect_filled(bx, cr(8.0), if pl.hw_render { Color32::from_rgb(18, 18, 18) } else { Color32::from_black_alpha(185) });
            ui.painter().galley(pos2(bx.center().x, bx.top() + 7.0), g, Color32::WHITE);
            m.sub_rect = Some(bx);
        }
    let r = ui.interact(m.vrect.unwrap_or(area), egui::Id::unique("video_area"), Sense::click());
    if r.double_clicked() {
        ui.ctx().input_mut(|i| i.events.push(egui::Event::Key { key: Key::F11, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }));
    } else if r.clicked() {
        pl.toggle();
    }
}

/// Image dans `area` : ajustée (ou zoomée et déplaçable), damier sous la transparence. En
/// rognage (B), cadre à poignées : angles = redimensionner, dedans = déplacer, dehors = tracer
/// un nouveau cadre ; proportion imposée par `ratio` (largeur / hauteur). Renvoie (échelle en
/// pixels réels, rectangle de l'image).
pub(super) fn image_canvas(ui: &mut Ui, area: Rect, v: &mut ImgV, p: &Palette, ratio: Option<f32>, damier: bool) -> Option<(f32, Rect)> {
    let animated = v.anim.len() > 1 && v.history.is_empty();
    if animated && v.anim_tex.is_empty() {
        v.anim_tex = v.anim.iter().enumerate().map(|(i, (ci, _))| ui.ctx().load_texture(format!("gif{i}"), ci.clone(), TextureOptions::LINEAR)).collect();
    }
    if v.orig.0 == 0 {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Chargement…"), f(15.0), p.muted);
        return None;
    }
    if v.dirty || v.tex.is_none() {
        let ci = match &v.disp {
            Some(ci) => ci.clone(),
            None => ColorImage::from_rgba_unmultiplied([v.img.width() as usize, v.img.height() as usize], v.img.as_raw()),
        };
        v.tex = Some(ui.ctx().load_texture("image", ci, TextureOptions::LINEAR));
        v.dirty = false;
    }
    let tex_id = if animated {
        let total: f32 = v.anim.iter().map(|a| a.1).sum();
        let mut t = v.anim_t0.elapsed().as_secs_f32() % total.max(0.01);
        let mut idx = 0;
        for (i, (_, d)) in v.anim.iter().enumerate() {
            if t < *d {
                idx = i;
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32((d - t).max(0.01)));
                break;
            }
            t -= d;
        }
        v.anim_tex[idx].id()
    } else {
        v.tex.as_ref()?.id()
    };
    let (iw, ih) = (v.dims().0 as f32, v.dims().1 as f32);
    let ppp = ui.ctx().pixels_per_point();
    let fit = (area.width() / iw).min(area.height() / ih).min(2.0 / ppp).max(0.01);
    let scroll = ui.input(|i| if i.modifiers.ctrl { i.smooth_scroll_delta.y } else { 0.0 });
    if scroll != 0.0 && ui.rect_contains_pointer(area) {
        v.zoom = Some((v.zoom.unwrap_or(fit) * (1.0 + scroll * 0.002)).clamp(0.02, 16.0));
    }
    let scale = v.zoom.unwrap_or(fit);
    let size = vec2(iw * scale, ih * scale);
    let mut out = None;
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::both().id_salt("image").auto_shrink([false, false]).show(ui, |ui| {
            let canvas = vec2(size.x.max(area.width()), size.y.max(area.height()));
            let (rect, resp) = ui.allocate_exact_size(canvas, Sense::click_and_drag());
            let img_rect = Rect::from_center_size(rect.center(), size);
            let painter = ui.painter_at(rect);
            if damier {
                let cell = 12.0;
                let (c1, c2) = if p.dark { (Color32::from_gray(52), Color32::from_gray(62)) } else { (Color32::from_gray(238), Color32::from_gray(226)) };
                painter.rect_filled(img_rect, CornerRadius::ZERO, c1);
                let vis = img_rect.intersect(ui.clip_rect());
                let (x0, y0) = (((vis.left() - img_rect.left()) / cell).floor() as i32, ((vis.top() - img_rect.top()) / cell).floor() as i32);
                let (x1, y1) = (((vis.right() - img_rect.left()) / cell).ceil() as i32, ((vis.bottom() - img_rect.top()) / cell).ceil() as i32);
                if (x1 - x0) * (y1 - y0) < 20000 {
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            if (xx + yy) % 2 == 0 {
                                let r = Rect::from_min_size(img_rect.min + vec2(xx as f32 * cell, yy as f32 * cell), Vec2::splat(cell)).intersect(img_rect);
                                painter.rect_filled(r, CornerRadius::ZERO, c2);
                            }
                        }
                    }
                }
            }
            painter.image(tex_id, img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            out = Some((scale * ppp, img_rect.intersect(area)));
            if v.crop {
                rognage(ui, &painter, &resp, img_rect, scale, v, ratio);
            } else {
                if resp.double_clicked() {
                    v.zoom = if v.zoom.is_some() { None } else { Some(1.0 / ppp) };
                }
                if resp.dragged() {
                    ui.scroll_with_delta(resp.drag_delta());
                }
            }
        });
    });
    out
}

/// Cadre de rognage (coordonnées de l'image), poignées d'angle, tiers.
fn rognage(ui: &Ui, painter: &egui::Painter, resp: &Response, img_rect: Rect, scale: f32, v: &mut ImgV, ratio: Option<f32>) {
    let (iw, ih) = (v.dims().0 as f32, v.dims().1 as f32);
    let to_img = |q: Pos2| pos2(((q.x - img_rect.left()) / scale).clamp(0.0, iw), ((q.y - img_rect.top()) / scale).clamp(0.0, ih));
    let to_scr = |q: Pos2| pos2(img_rect.left() + q.x * scale, img_rect.top() + q.y * scale);
    // proportion dans le sens de l'image (3:2 devient 2:3 sur une photo en hauteur)
    let ratio = ratio.map(|r| if ih > iw && r > 1.0 { 1.0 / r } else { r });
    // cadre de départ : le plus grand à la proportion voulue, centré
    if v.crop_rect.is_none() {
        let (w, h) = match ratio {
            Some(r) => {
                if iw / ih > r { (ih * r, ih) } else { (iw, iw / r) }
            }
            None => (iw, ih),
        };
        v.crop_rect = Some((pos2((iw - w) / 2.0, (ih - h) / 2.0), pos2((iw + w) / 2.0, (ih + h) / 2.0)));
    }
    let id = egui::Id::unique("rognage-mode");
    let Some((a, b)) = v.crop_rect else { return };
    let r = Rect::from_two_pos(a, b);
    let sr = Rect::from_two_pos(to_scr(r.min), to_scr(r.max));
    // 0 rien, 1..=4 angles (nw, ne, sw, se), 5 déplacer, 6 nouveau cadre
    if resp.drag_started() {
        let q = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or_default();
        let coins = [sr.left_top(), sr.right_top(), sr.left_bottom(), sr.right_bottom()];
        let mode: u8 = match coins.iter().position(|c| c.distance(q) < 16.0) {
            Some(i) => i as u8 + 1,
            None if sr.contains(q) => 5,
            None => 6,
        };
        ui.data_mut(|d| d.insert_temp(id, (mode, to_img(q), r)));
    }
    if resp.dragged()
        && let (Some((mode, q0, r0)), Some(q)) = (ui.data(|d| d.get_temp::<(u8, Pos2, Rect)>(id)), resp.interact_pointer_pos()) {
            let q = to_img(q);
            let contraint = |fixe: Pos2, mobile: Pos2| -> Pos2 {
                let Some(r) = ratio else { return mobile };
                let (dx, dy) = (mobile.x - fixe.x, mobile.y - fixe.y);
                let w = dx.abs().max(dy.abs() * r);
                let (w, h) = (w, w / r);
                // reste dans l'image
                let (mx, my) = (if dx >= 0.0 { iw - fixe.x } else { fixe.x }, if dy >= 0.0 { ih - fixe.y } else { fixe.y });
                let k = (mx / w).min(my / h).min(1.0);
                pos2(fixe.x + w * k * dx.signum(), fixe.y + h * k * dy.signum())
            };
            let nouveau = match mode {
                1..=4 => {
                    let fixe = [r0.right_bottom(), r0.left_bottom(), r0.right_top(), r0.left_top()][mode as usize - 1];
                    Some((fixe, contraint(fixe, q)))
                }
                5 => {
                    let d = q - q0;
                    let d = vec2(d.x.clamp(-r0.left(), iw - r0.right()), d.y.clamp(-r0.top(), ih - r0.bottom()));
                    Some((r0.min + d, r0.max + d))
                }
                6 => Some((q0, contraint(q0, q))),
                _ => None,
            };
            if let Some((a, b)) = nouveau {
                v.crop_rect = Some((a, b));
            }
        }
    let Some((a, b)) = v.crop_rect else { return };
    let r = Rect::from_two_pos(to_scr(a), to_scr(b));
    let nuit = Color32::from_black_alpha(150);
    for z in [
        Rect::from_min_max(img_rect.min, pos2(img_rect.right(), r.top())),
        Rect::from_min_max(pos2(img_rect.left(), r.bottom()), img_rect.max),
        Rect::from_min_max(pos2(img_rect.left(), r.top()), pos2(r.left(), r.bottom())),
        Rect::from_min_max(pos2(r.right(), r.top()), pos2(img_rect.right(), r.bottom())),
    ] {
        painter.rect_filled(z, CornerRadius::ZERO, nuit);
    }
    let blanc = Color32::WHITE;
    painter.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, blanc.gamma_multiply(0.9)), egui::StrokeKind::Inside);
    for k in 1..3 {
        let fx = r.left() + r.width() * k as f32 / 3.0;
        let fy = r.top() + r.height() * k as f32 / 3.0;
        painter.vline(fx, r.y_range(), Stroke::new(1.0, blanc.gamma_multiply(0.3)));
        painter.hline(r.x_range(), fy, Stroke::new(1.0, blanc.gamma_multiply(0.3)));
    }
    let l = 20.0_f32.min(r.width() / 3.0).min(r.height() / 3.0);
    for (c, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
        let s = Stroke::new(3.0, blanc);
        painter.line_segment([c, c + vec2(l * dx, 0.0)], s);
        painter.line_segment([c, c + vec2(0.0, l * dy)], s);
    }
    if let Some(h) = resp.hover_pos() {
        let coin = [r.left_top(), r.right_bottom()].iter().any(|c| c.distance(h) < 16.0);
        let coin2 = [r.right_top(), r.left_bottom()].iter().any(|c| c.distance(h) < 16.0);
        ui.ctx().set_cursor_icon(if coin { egui::CursorIcon::ResizeNwSe } else if coin2 { egui::CursorIcon::ResizeNeSw } else if r.contains(h) { egui::CursorIcon::Move } else { egui::CursorIcon::Crosshair });
    }
}

/// Recherche dans le PDF (Ctrl+F) : champ avec autocomplétion, « 3 / 7 » (page trouvée / pages
/// trouvées) ; Entrée = page suivante avec le mot. Renvoie les pages trouvées.
pub(super) fn pdf_find(ui: &mut Ui, r: Rect, v: &mut PdfV, p: &Palette, hist: &mut socle::autocomplete::History, inv: bool) -> Vec<u32> {
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
        v.find_open = true;
        v.focus_find = true;
    }
    let hits: Vec<(u32, usize)> = match &v.texts {
        Some(t) if !v.find.trim().is_empty() => {
            let n = v.find.to_lowercase();
            t.iter().enumerate().filter_map(|(i, s)| {
                let c = s.to_lowercase().matches(n.as_str()).count();
                (c > 0).then_some((i as u32, c))
            }).collect()
        }
        _ => Vec::new(),
    };
    if v.find_hit >= hits.len() {
        v.find_hit = 0;
    }
    let mut go = 0i32;
    let fw = (r.width() - 70.0).clamp(120.0, 300.0);
    ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| {
        if let Some(t) = v.texts.as_ref().filter(|_| !v.sac.is_built()) {
            v.sac.index(&t.join("\n"), hist);
        }
        let ar = v.sac.field(ui, p, egui::Id::unique("pdf_find"), &mut v.find, tr!("Rechercher dans le PDF"), fw, hist);
        let rr = ar.response.clone();
        if v.focus_find {
            rr.request_focus();
            v.focus_find = false;
        }
        if rr.has_focus() || !v.find.is_empty() {
            v.find_open = true;
        }
        if rr.changed() || ar.completed {
            v.find_hit = 0;
            go = 2;
        }
        if ar.submitted.is_some() {
            go = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
            v.focus_find = true;
        }
        let status = match (&v.texts, hits.is_empty()) {
            (None, _) if v.find_open && !v.find.is_empty() => tr!("extraction du texte…").to_string(),
            (Some(t), _) if !v.find.is_empty() && t.iter().all(|s| s.trim().is_empty()) => tr!("pas de texte (PDF scanné)").into(),
            (_, true) if !v.find.trim().is_empty() => tr!("aucun résultat").into(),
            (_, true) => String::new(),
            (_, false) => format!("{} / {}", v.find_hit + 1, hits.len()),
        };
        ui.add_space(6.0);
        let l = ui.label(RichText::new(status).font(mono(13.0)).color(if hits.is_empty() { p.muted } else { p.accent }));
        // extrait autour de l'occurrence, en infobulle
        if let (Some(t), Some((pg, _))) = (&v.texts, hits.get(v.find_hit)) {
            let s = &t[*pg as usize];
            if let Some(b) = s.to_lowercase().find(&v.find.to_lowercase()) {
                let start = s.char_indices().map(|(i, _)| i).filter(|i| *i <= b).rev().nth(60).unwrap_or(0);
                let end = s.char_indices().map(|(i, _)| i).find(|i| *i >= b + v.find.len() + 80).unwrap_or(s.len());
                let snippet = s.get(start..end).unwrap_or("").replace('\n', " ");
                l.on_hover_text(format!("{} — … {snippet} …", tr!("page {p}", p = pg + 1)));
            }
        }
        let _ = inv;
    });
    if !hits.is_empty() && go != 0 {
        if go != 2 {
            v.find_hit = (v.find_hit as i64 + go as i64).rem_euclid(hits.len() as i64) as usize;
        }
        v.scroll_to = Some(hits[v.find_hit].0);
    }
    hits.into_iter().map(|h| h.0).collect()
}

/// Pages du PDF en continu dans `area` (zoom : Ctrl + molette, + / −). `pleine` : la page
/// remplit la hauteur (A), sinon la largeur (B).
pub(super) fn pdf_pages(ui: &mut Ui, area: Rect, v: &mut PdfV, p: &Palette, pleine: bool) {
    if let Some(e) = &v.err
        && v.pages == 0 {
            texte(ui, area.center(), Align2::CENTER_CENTER, e, f(15.0), p.del);
            return;
        }
    if v.pages == 0 {
        texte(ui, area.center(), Align2::CENTER_CENTER, tr!("Ouverture du PDF…"), f(15.0), p.muted);
        return;
    }
    let scroll = ui.input(|i| if i.modifiers.ctrl { i.smooth_scroll_delta.y } else { 0.0 });
    if scroll != 0.0 && ui.rect_contains_pointer(area) {
        v.zoom = (v.zoom * (1.0 + scroll * 0.002)).clamp(0.3, 4.0);
    }
    let ppp = ui.ctx().pixels_per_point();
    let (pw0, ph0) = v.sizes.first().copied().unwrap_or((595.0, 842.0));
    let base = if pleine { (area.height() * pw0 / ph0).min(area.width()) } else { (area.width() - 24.0).min(900.0) };
    let w = base * v.zoom;
    let mut first_visible = None;
    let scroll_to = v.scroll_to.take();
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::both().id_salt("pdf").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for i in 0..v.pages {
                    let (pw, ph) = v.sizes.get(i as usize).copied().unwrap_or((612.0, 792.0));
                    let h = w * ph / pw;
                    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                    if scroll_to == Some(i) {
                        ui.scroll_to_rect(rect, Some(Align::TOP));
                    }
                    if ui.is_rect_visible(rect) {
                        if first_visible.is_none() && rect.bottom() > area.top() + area.height() * 0.4 {
                            first_visible = Some(i);
                        }
                        ui.painter().rect_filled(rect, cr(2.0), Color32::WHITE);
                        let want = (((w * ppp) / 256.0).ceil() as u32 * 256).clamp(256, 4096);
                        match v.tex.get(&i) {
                            Some((tw, tex)) => {
                                ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                if *tw < want && !v.pending.contains(&(i, want)) {
                                    v.pending.insert((i, want));
                                    let _ = v.w.req.send((i, want));
                                }
                            }
                            None => {
                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, tr!("page {p}", p = i + 1), f(14.0), Color32::GRAY);
                                if !v.pending.contains(&(i, want)) {
                                    v.pending.insert((i, want));
                                    let _ = v.w.req.send((i, want));
                                }
                            }
                        }
                    }
                    ui.add_space(16.0);
                }
            });
        });
    });
    if let Some(i) = first_visible {
        v.page = i;
    }
}

/// Document Word dans `area` : une page blanche qui défile (titres, gras, listes, tableaux,
/// images).
pub(super) fn docx_page(ui: &mut Ui, area: Rect, blocks: &[Block], p: &Palette) {
    let paper = Color32::from_rgb(0xFB, 0xFA, 0xF7);
    let ink = Color32::from_rgb(0x1B, 0x24, 0x33);
    let _ = p;
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::vertical().id_salt("docx").auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                let w = (ui.available_width() - 16.0).clamp(300.0, 780.0);
                let m = if w < 520.0 { 24 } else { 56 };
                Frame::new().fill(paper).corner_radius(cr(2.0)).inner_margin(Margin::symmetric(m, 48)).show(ui, |ui| {
                    ui.set_width(w - 2.0 * m as f32);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        for b in blocks {
                            match b {
                                Block::Para { level, list, runs } => {
                                    let size = match level {
                                        1 => 28.0,
                                        2 => 22.0,
                                        3 => 18.0,
                                        4 => 16.0,
                                        _ => 15.0,
                                    };
                                    let mut job = LayoutJob::default();
                                    job.wrap.max_width = ui.available_width();
                                    if *list {
                                        job.append("•  ", 0.0, TextFormat::simple(f(size), ink));
                                    }
                                    for r in runs {
                                        let fam = if r.bold || *level > 0 { theme::bold() } else { FontFamily::Proportional };
                                        let mut tf = TextFormat::simple(FontId::new(size, fam), ink);
                                        tf.italics = r.italic;
                                        job.append(&r.text, 0.0, tf);
                                    }
                                    if runs.is_empty() {
                                        ui.add_space(8.0);
                                    } else {
                                        if *level > 0 {
                                            ui.add_space(10.0);
                                        }
                                        ui.label(job);
                                        ui.add_space(6.0);
                                    }
                                }
                                Block::Image(bytes) => {
                                    let key = egui::Id::unique(("docx_img", std::sync::Arc::as_ptr(bytes) as usize));
                                    let tex: Option<Option<TextureHandle>> = ui.ctx().data(|d| d.get_temp(key));
                                    let tex = match tex {
                                        Some(t) => t,
                                        None => {
                                            let t = image::load_from_memory(bytes).ok().map(|i| {
                                                let i = i.to_rgba8();
                                                let ci = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
                                                ui.ctx().load_texture("docx_img", ci, TextureOptions::LINEAR)
                                            });
                                            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
                                            t
                                        }
                                    };
                                    match tex {
                                        Some(t) => {
                                            let s = t.size_vec2();
                                            let w = s.x.min(ui.available_width());
                                            let (r, _) = ui.allocate_exact_size(vec2(w, s.y * w / s.x), Sense::hover());
                                            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                            ui.add_space(8.0);
                                        }
                                        None => {
                                            ui.label(RichText::new(tr!("[image dans un format non pris en charge]")).italics().color(Color32::GRAY));
                                        }
                                    }
                                }
                                Block::Table(rows) => {
                                    ui.add_space(6.0);
                                    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
                                    egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(cols).spacing(vec2(14.0, 6.0)).show(ui, |ui| {
                                        for (i, row) in rows.iter().enumerate() {
                                            for c in row {
                                                let t = RichText::new(c).color(ink).size(13.5);
                                                ui.label(if i == 0 { t.strong() } else { t });
                                            }
                                            ui.end_row();
                                        }
                                    });
                                    ui.add_space(10.0);
                                }
                            }
                        }
                    });
                });
                ui.add_space(16.0);
            });
        });
    });
}

/// L1 : barre « chercher une phrase » posée en haut de la vidéo. Entrée = réplique suivante,
/// Maj+Entrée = précédente, Échap ferme. Renvoie sa zone (à découper de la vidéo).
fn subs_find_bar(ctx: &egui::Context, m: &mut MedV, p: &Palette, hist: &mut socle::autocomplete::History) -> Option<Rect> {
    let cues = &m.subs.as_ref()?.1;
    if !m.sac.is_built() {
        m.sac.index(&crate::subs::all_text(cues), hist);
    }
    if m.sfind_last != m.sfind {
        m.sfind_hits = crate::subs::find(cues, &m.sfind);
        m.sfind_last = m.sfind.clone();
    }
    let top = m.vrect.map(|r| r.top()).unwrap_or(60.0).max(8.0) + 12.0;
    let mut go = 0i32;
    let mut close = false;
    let area = egui::Area::new(egui::Id::unique("subs_find")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, top)).show(ctx, |ui| {
        Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.border)).corner_radius(cr(10.0)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let ar = m.sac.field(ui, p, egui::Id::unique("subs_find_field"), &mut m.sfind, tr!("Chercher une phrase dite…"), 280.0, hist);
                if m.sfind_focus {
                    ar.response.request_focus();
                    m.sfind_focus = false;
                }
                if ar.submitted.is_some() {
                    go = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
                    m.sfind_focus = true;
                }
                if ar.response.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
                let n = m.sfind_hits.len();
                let label = if m.sfind.trim().is_empty() { String::new() } else if n == 0 { tr!("aucune réplique").into() } else { tr!("{n} réplique|{n} répliques", n = n) };
                ui.label(RichText::new(label).size(12.0).color(if n == 0 && !m.sfind.trim().is_empty() { p.del } else { p.muted }));
                let lk = icons::Look { fg: p.text, bg: Color32::TRANSPARENT, hover: p.hover_bg, round: false };
                if icons::button(ui, Icon::StepBack, 28.0, lk, tr!("Réplique précédente (Maj+Entrée)")).clicked() {
                    go = -1;
                }
                if icons::button(ui, Icon::StepFwd, 28.0, lk, tr!("Réplique suivante (Entrée)")).clicked() {
                    go = 1;
                }
                if icons::button(ui, Icon::Close, 28.0, lk, tr!("Fermer (Échap)")).clicked() {
                    close = true;
                }
            });
        });
    });
    if go != 0
        && let Some(pl) = m.p.as_mut() {
            let now = pl.time() - m.sub_offset;
            let hits = &m.sfind_hits;
            let to = if go > 0 { hits.iter().find(|&&t| t > now + 0.3).or(hits.first()) } else { hits.iter().rev().find(|&&t| t < now - 0.8).or(hits.last()) };
            if let Some(&t) = to {
                pl.seek((t + m.sub_offset - 0.2).max(0.0));
            }
        }
    if close {
        m.sfind_open = false;
    }
    Some(area.response.rect)
}

/// Repère sur une frise : instant, couleur, infobulle (points forts, résultats de recherche).
pub(super) type Mark = (f64, Color32, String);
