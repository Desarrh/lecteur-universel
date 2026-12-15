//! B « Table » (touche T) : retoucher et convertir. Grand aperçu (rognage à poignées), outils
//! en colonne, informations, Convertir (la seule surface de verre), planche contact du dossier
//! aux vraies proportions. Vignettes du dossier (aussi la bande de A sous une image).

use super::ui::{Act, Genre, Mark, btn, cr, f, fb, icone, mono, texte, texte_max};
use super::*;
use crate::icons::Icon;
use egui::{Response, UiBuilder};
use socle::tr;

/// Proportions du rognage : (libellé, largeur / hauteur ; `None` = libre, NaN = celle de l'original).
pub(super) const RATIOS: [(&str, Option<f32>); 6] = [("Libre", None), ("1:1", Some(1.0)), ("4:3", Some(4.0 / 3.0)), ("3:2", Some(1.5)), ("16:9", Some(16.0 / 9.0)), ("Orig.", Some(f32::NAN))];

// ---------------------------------------------------------------------------------------------
// Vignettes du dossier
// ---------------------------------------------------------------------------------------------

pub(super) struct Vignette {
    pub kind: Kind,
    pub tex: Option<TextureHandle>,
    /// largeur / hauteur (connue une fois la vignette faite)
    pub ratio: f32,
}

/// Vignettes du dossier, faites dans un fil en priorité basse (les plus proches du fichier
/// ouvert d'abord, au plus 80 images), annulées quand le dossier change.
pub(super) struct Planche {
    /// dossier et nombre de fichiers (la liste est relue à chaque fichier ouvert)
    liste: (PathBuf, usize),
    centre: usize,
    pub items: Vec<Vignette>,
    rx: Receiver<(usize, image::RgbaImage)>,
    _job: crate::moments::CancelOnDrop,
}

const MAX_VIGNETTES: usize = 80;

impl Planche {
    fn new(nb: &[PathBuf], centre: usize, wake: Arc<dyn Fn() + Send + Sync>) -> Planche {
        let items: Vec<Vignette> = nb.iter().map(|p| {
            let kind = kind::of(p);
            Vignette { kind, tex: None, ratio: if kind == Kind::Image { 1.5 } else { 0.75 } }
        }).collect();
        let mut ordre: Vec<usize> = (0..nb.len()).filter(|i| items[*i].kind == Kind::Image).collect();
        ordre.sort_by_key(|i| i.abs_diff(centre));
        ordre.truncate(MAX_VIGNETTES);
        let chemins: Vec<(usize, PathBuf)> = ordre.into_iter().map(|i| (i, nb[i].clone())).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = socle::Cancel::new();
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            unsafe {
                use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            }
            for (i, p) in chemins {
                if c2.is_cancelled() {
                    return;
                }
                if let Ok(img) = socle::images::thumbnail(&p, 240, &c2) {
                    if tx.send((i, img)).is_err() {
                        return;
                    }
                    wake();
                }
            }
        });
        let dossier = nb.first().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
        Planche { liste: (dossier, nb.len()), centre, items, rx, _job: crate::moments::CancelOnDrop(cancel) }
    }

    fn recevoir(&mut self, ctx: &egui::Context) {
        while let Ok((i, img)) = self.rx.try_recv() {
            if let Some(v) = self.items.get_mut(i) {
                v.ratio = (img.width() as f32 / img.height().max(1) as f32).clamp(0.3, 4.0);
                v.tex = Some(ctx.load_texture(format!("vignette{i}"), socle::images::to_color_image(&img), TextureOptions::LINEAR));
            }
        }
    }
}

fn icone_de(k: Kind) -> Icon {
    match k {
        Kind::Image => Icon::Image,
        Kind::Pdf => Icon::Pdf,
        Kind::Audio => Icon::Audio,
        Kind::Video => Icon::Video,
        Kind::Docx | Kind::Text | Kind::Unknown => Icon::TextFile,
    }
}

impl App {
    /// Vignettes du dossier de l'onglet actif (refaites si le dossier change ou si l'on s'éloigne
    /// des vignettes déjà faites).
    pub(super) fn assurer_planche(&mut self, ctx: &egui::Context, nb: &[PathBuf], pos: Option<usize>) {
        let c = pos.unwrap_or(0);
        let refaire = match &self.planche {
            Some(pl) => pl.liste.1 != nb.len() || nb.first().and_then(|p| p.parent()) != Some(pl.liste.0.as_path()) || c.abs_diff(pl.centre) > MAX_VIGNETTES / 3,
            None => true,
        };
        if refaire {
            self.planche = Some(Planche::new(nb, c, self.wake.clone()));
        }
        if let Some(pl) = self.planche.as_mut() {
            pl.recevoir(ctx);
        }
    }

    /// Bande du dossier sous une image (A) : une ligne, vraies proportions, hauteur au plus `h`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bande(&mut self, ui: &Ui, x0: f32, x1: f32, y: f32, h: f32, nb: &[PathBuf], pos: Option<usize>, acts: &mut Vec<Act>) {
        let p = self.pal;
        let Some(pl) = self.planche.as_ref().filter(|pl| pl.items.len() == nb.len()) else { return };
        let g = 8.0;
        let w = x1 - x0;
        let c = pos.unwrap_or(0);
        // fenêtre autour du fichier ouvert : on ajoute à droite puis à gauche tant que ça tient
        let (mut a, mut b) = (c, c + 1);
        let largeur = |a: usize, b: usize| (a..b).map(|i| pl.items[i].ratio * h).sum::<f32>() + g * (b - a).saturating_sub(1) as f32;
        loop {
            let mut grew = false;
            if b < nb.len() && largeur(a, b + 1) <= w {
                b += 1;
                grew = true;
            }
            if a > 0 && largeur(a - 1, b) <= w {
                a -= 1;
                grew = true;
            }
            if !grew {
                break;
            }
        }
        if b - a < 2 && nb.len() < 2 {
            return;
        }
        // justifiée si elle remplit presque la largeur, sinon à gauche
        let somme: f32 = (a..b).map(|i| pl.items[i].ratio).sum();
        let hh = if b - a >= 6 { ((w - g * (b - a - 1) as f32) / somme).min(h * 1.2) } else { h };
        let mut x = x0;
        for i in a..b {
            let it = &pl.items[i];
            let r = Rect::from_min_size(pos2(x, y), vec2(it.ratio * hh, hh));
            x = r.right() + g;
            vignette(ui, r, it, &nb[i], &p, 2.0);
            let resp = ui.interact(r, egui::Id::unique(("bande", i)), Sense::click());
            if i == c {
                ui.painter().rect_stroke(r.expand(4.0), cr(5.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_stroke(r, cr(2.0), Stroke::new(1.5, p.text), egui::StrokeKind::Inside);
            }
            if resp.clicked() && i != c {
                acts.push(Act::OpenPath(nb[i].clone()));
            }
            resp.on_hover_text(nb[i].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        }
    }

    /// Couleurs de B : l'accent ambre de A passe au rouge (si l'utilisateur garde cet accent).
    pub(super) fn pal_b(&self) -> Palette {
        let mut p = self.pal;
        if self.hab.apparence.accent == socle::theme::ModeAccent::Perso(ACCENT_A) {
            use socle::theme::couleur::{accent_lisible, contraste};
            let a = accent_lisible(theme::hex(ACCENT_B), self.hab.palette_base().surface);
            p.accent = a;
            p.on_accent = if contraste(Color32::WHITE, a) >= contraste(theme::hex(0x111111), a) { Color32::WHITE } else { theme::hex(0x111111) };
            p.sel_bg = a.gamma_multiply(if p.dark { 0.28 } else { 0.20 });
        }
        p
    }

    // -----------------------------------------------------------------------------------------
    // B
    // -----------------------------------------------------------------------------------------

    pub(super) fn draw_b(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal_b();
        let ec = ui.max_rect();
        let m = 32.0;
        let large = ec.width() >= 1000.0;
        let ap = if large {
            let mut w = (ec.width() * 0.6125).round();
            let mut h = (w * 9.0 / 16.0).round();
            if h > ec.height() * 0.56 {
                h = (ec.height() * 0.56).round();
                w = (h * 16.0 / 9.0).round();
            }
            Rect::from_min_size(ec.min + vec2(m, m), vec2(w, h))
        } else {
            Rect::from_min_max(ec.min + vec2(m, m), pos2(ec.right() - m - 48.0, ec.top() + (ec.height() * 0.5).max(260.0)))
        };
        let nb = self.neighbours(self.active);
        let pos = nb.iter().position(|q| *q == self.tabs[self.active].path);
        self.b_apercu(ui, ap, &p, acts);
        let tx = ap.right() + 14.0;
        self.b_outils(ui, tx, ap, &p, acts);
        let (cx, cx1, y0) = if large { (tx + 68.0, ec.right() - m, ap.top()) } else { (ec.left() + m, ec.right() - m, ap.bottom() + 24.0) };
        let y = self.b_infos(ui, cx, cx1, y0, &nb, pos, &p, acts);
        let bas = if large { ap.bottom() } else { ec.bottom() - m };
        let haut = (y + 30.0).min(bas - 176.0).max(y0);
        let cv = Rect::from_min_max(pos2(cx - 18.0, haut), pos2(cx1 + 14.0, bas));
        self.b_convertir(ui, cv, cx, cx1, &p, acts);
        if large {
            self.assurer_planche(ui.ctx(), &nb, pos);
            let r = Rect::from_min_max(pos2(ec.left() + m, ap.bottom() + 30.0), pos2(ec.right() - m, ec.bottom() - m));
            if r.height() > 50.0 {
                self.b_planche(ui, r, &nb, pos, &p, acts);
            }
        }
    }

    /// Le contenu, au format de l'aperçu (image rognable, vidéo et frise, onde, pages, texte).
    fn b_apercu(&mut self, ui: &mut Ui, ap: Rect, p: &Palette, acts: &mut Vec<Act>) {
        let ratio = match RATIOS[self.ratio.min(RATIOS.len() - 1)].1 {
            Some(r) if r.is_nan() => match &self.tabs[self.active].view {
                View::Image(v) => Some(v.dims().0 as f32 / v.dims().1.max(1) as f32),
                _ => None,
            },
            r => r,
        };
        let hist = &mut self.s.search_history;
        let t = &mut self.tabs[self.active];
        let kind = t.kind;
        let Tab { view, sel, .. } = t;
        match view {
            View::Image(v) => {
                super::ui::image_canvas(ui, ap, v, p, ratio, true);
            }
            View::Media(m) => {
                let row = Rect::from_min_max(pos2(ap.left(), ap.bottom() - 36.0), ap.max);
                let strip = Rect::from_min_max(pos2(ap.left(), row.top() - 70.0), pos2(ap.right(), row.top() - 8.0));
                if kind == Kind::Video {
                    let area = Rect::from_min_max(ap.min, pos2(ap.right(), strip.top() - 10.0));
                    super::ui::video_dans(ui, area, m, p, None);
                } else if let Some(pl) = &m.p {
                    texte(ui, ap.left_top() + vec2(0.0, 8.0), Align2::LEFT_TOP, &format!("{}  /  {}", hms(pl.time()), hms(pl.duration)), mono(22.0), p.text);
                }
                let marks: Vec<Mark> = m.moments.iter().flatten().map(|x| (x.t, p.live, tr!("Point fort à {t} · +{g} dB   (N suivant · E exporter ±10 s)", t = hms(x.t), g = format!("{:.0}", x.gain)))).collect();
                let wave = kind == Kind::Audio;
                let strip = if wave { Rect::from_min_max(pos2(ap.left(), ap.top() + 56.0), strip.max) } else { strip };
                let Some(pl) = m.p.as_mut() else { return };
                super::ui::boucle(pl, sel, m.loop_sel);
                let content = if wave { Strip::Wave(m.peaks.as_deref()) } else { Strip::Thumbs(&m.thumbs) };
                trim_strip(ui, strip, pl, sel, content, p, &marks);
                let mut x = row.left();
                let ico = |ui: &Ui, x: &mut f32, id: &str, ic: Icon, info: &str| -> bool {
                    let r = Rect::from_min_size(pos2(*x, row.top()), vec2(36.0, 36.0));
                    *x += 40.0;
                    btn(ui, id, r, Genre::Icone, false, false, "", Some(ic), info, p).clicked()
                };
                if ico(ui, &mut x, "b-m5", Icon::Back5, tr!("−5 s (←)")) {
                    pl.seek(pl.time() - 5.0);
                }
                let (ic, info) = if pl.playing() { (Icon::Pause, tr!("Pause (Espace)")) } else { (Icon::Play, tr!("Lecture (Espace)")) };
                if btn(ui, "b-lecture", Rect::from_min_size(pos2(x, row.top()), vec2(44.0, 36.0)), Genre::Principal, false, false, "", Some(ic), info, p).clicked() {
                    pl.toggle();
                }
                x += 50.0;
                if ico(ui, &mut x, "b-p5", Icon::Fwd5, tr!("+5 s (→)")) {
                    pl.seek(pl.time() + 5.0);
                }
                if kind == Kind::Video {
                    texte(ui, pos2(x + 8.0, row.center().y), Align2::LEFT_CENTER, &format!("{}  /  {}", hms(pl.time()), hms(pl.duration)), mono(13.0), p.text);
                    x += 180.0;
                }
                let x = super::ui::vitesse_volume(ui, (x + 12.0).min(row.right() - 200.0), row.center().y, pl, false, p);
                let _ = x;
            }
            View::Pdf(v) => super::ui::pdf_pages(ui, ap, v, p, false),
            View::Docx(b) => super::ui::docx_page(ui, ap, b, p),
            View::DocxLoading(_) => {
                texte(ui, ap.center(), Align2::CENTER_CENTER, tr!("Ouverture du document…"), f(15.0), p.muted);
            }
            View::Text(v) => {
                let base = self.hab.palette_base();
                ui.painter().rect(ap, cr(self.hab.arrondi() as f32), base.code.gamma_multiply(0.94), Stroke::new(1.0, base.border), egui::StrokeKind::Inside);
                ui.scope_builder(UiBuilder::new().max_rect(ap.shrink(1.0)), |ui| {
                    ui.set_clip_rect(ap.shrink(1.0));
                    let TxtV { text, lang, wrap, ed, truncated, .. } = &mut **v;
                    crate::editor::show(ui, text, lang, wrap, ed, *truncated, &base, hist);
                });
            }
            View::Error(e) => {
                let g = ui.painter().layout(e.clone(), f(16.0), p.muted, ap.width());
                ui.painter().galley(ap.min, g, p.muted);
            }
        }
        if matches!(kind, Kind::Text | Kind::Docx | Kind::Unknown) {
            self.nets.push(ap);
        }
        let _ = acts;
    }

    /// Colonne d'outils collée à l'aperçu ; en bas, retour à A.
    fn b_outils(&mut self, ui: &Ui, tx: f32, ap: Rect, p: &Palette, acts: &mut Vec<Act>) {
        let mut ty = ap.top();
        let t = &mut self.tabs[self.active];
        let kind = t.kind;
        let out = |ui: &Ui, ty: &mut f32, id: &str, ic: Icon, actif: bool, info: &str, apres: f32| -> Response {
            let r = Rect::from_min_size(pos2(tx, *ty), vec2(34.0, 34.0));
            *ty += 40.0 + apres;
            btn(ui, id, r, Genre::Icone, actif, false, "", Some(ic), info, p)
        };
        match &mut t.view {
            View::Image(v) => {
                if out(ui, &mut ty, "rotg", Icon::RotL, false, tr!("Pivoter à gauche (Maj+R)"), 0.0).clicked() {
                    acts.push(Act::Edit("Pivoter à gauche"));
                }
                if out(ui, &mut ty, "rotd", Icon::RotR, false, tr!("Pivoter à droite (R)"), 0.0).clicked() {
                    acts.push(Act::Edit("Pivoter à droite"));
                }
                if out(ui, &mut ty, "mirh", Icon::FlipH, false, tr!("Miroir horizontal"), 0.0).clicked() {
                    acts.push(Act::Edit("Miroir horizontal"));
                }
                if out(ui, &mut ty, "mirv", Icon::FlipV, false, tr!("Miroir vertical"), 14.0).clicked() {
                    acts.push(Act::Edit("Miroir vertical"));
                }
                if out(ui, &mut ty, "rogner", Icon::Crop, v.crop, tr!("Rogner (Entrée : appliquer, Échap : annuler)"), 0.0).clicked() {
                    v.crop = !v.crop;
                    v.crop_rect = None;
                }
                let r = out(ui, &mut ty, "taille", Icon::Resize, false, tr!("Redimensionner"), 14.0);
                super::ui::menu_taille(&r, acts);
                if out(ui, &mut ty, "infos", Icon::Shield, false, tr!("Supprimer les infos (GPS, appareil, date)…"), 14.0).clicked() {
                    acts.push(Act::Infos);
                }
                if !v.history.is_empty() {
                    if out(ui, &mut ty, "annuler", Icon::Undo, false, tr!("Annuler (Ctrl+Z)"), 0.0).clicked() {
                        acts.push(Act::Undo);
                    }
                    if out(ui, &mut ty, "copie", Icon::Save, false, tr!("Enregistrer une copie (Ctrl+S) · les métadonnées (EXIF, GPS) sont retirées"), 0.0).clicked() {
                        acts.push(Act::Save(false));
                    }
                    if out(ui, &mut ty, "remplacer", Icon::Copy, false, tr!("Remplacer l'original (Ctrl+Maj+S) · gardé 30 jours dans Documents › Viewer › Sauvegardes"), 0.0).clicked() {
                        acts.push(Act::Save(true));
                    }
                }
            }
            View::Media(m) => {
                let cur = m.p.as_ref().map(|p| (p.time(), p.duration)).unwrap_or((0.0, 0.0));
                if out(ui, &mut ty, "in", Icon::MarkIn, false, tr!("Début ici (I)"), 0.0).clicked() {
                    t.sel = (Some(cur.0), Some(t.sel.1.filter(|b| *b > cur.0 + 0.05).unwrap_or(cur.1)));
                }
                if out(ui, &mut ty, "out", Icon::MarkOut, false, tr!("Fin ici (O)"), 0.0).clicked() {
                    t.sel = (Some(t.sel.0.filter(|a| *a < cur.0 - 0.05).unwrap_or(0.0)), Some(cur.0));
                }
                if out(ui, &mut ty, "tout", Icon::Reset, false, tr!("Tout garder (X)"), 14.0).clicked() {
                    t.sel = (None, None);
                }
                if kind == Kind::Video {
                    if out(ui, &mut ty, "ip", Icon::StepBack, false, tr!("Image précédente ( , )"), 0.0).clicked() {
                        if let Some(pl) = m.p.as_mut() {
                            pl.step(false);
                        }
                    }
                    if out(ui, &mut ty, "is", Icon::StepFwd, false, tr!("Image suivante ( . )"), 0.0).clicked() {
                        if let Some(pl) = m.p.as_mut() {
                            pl.step(true);
                        }
                    }
                    if out(ui, &mut ty, "cap", Icon::Camera, false, tr!("Capturer l'image (C) · PNG + presse-papiers"), 14.0).clicked() {
                        acts.push(Act::Capture);
                    }
                    if out(ui, &mut ty, "st", Icon::Subs, m.subs.is_some() && m.subs_on, tr!("Sous-titres (V)"), 0.0).clicked() {
                        m.subs_on = !m.subs_on;
                    }
                    if out(ui, &mut ty, "stch", Icon::Open, false, tr!("Charger des sous-titres…"), 0.0).clicked() {
                        acts.push(Act::LoadSubs);
                    }
                }
                let info = if m.loop_sel { tr!("Boucle sur la sélection : activée") } else { tr!("Boucle sur la sélection : désactivée") };
                if out(ui, &mut ty, "boucle", Icon::Loop, m.loop_sel, info, 0.0).clicked() {
                    m.loop_sel = !m.loop_sel;
                }
            }
            View::Pdf(v) => {
                if out(ui, &mut ty, "cherche", Icon::Search, v.find_open, tr!("Rechercher (Ctrl+F)"), 0.0).clicked() {
                    v.find_open = !v.find_open;
                    v.focus_find = v.find_open;
                }
                if out(ui, &mut ty, "copiep", Icon::Copy, false, &tr!("Copier le texte de la page {p}", p = v.page + 1), 14.0).clicked() {
                    v.copy_page = Some(v.page);
                }
                if out(ui, &mut ty, "zplus", Icon::Plus, false, tr!("Zoom + (+)"), 0.0).clicked() {
                    v.zoom = (v.zoom * 1.2).min(4.0);
                }
                if out(ui, &mut ty, "zlarg", Icon::Resize, false, tr!("Largeur (100 %)"), 0.0).clicked() {
                    v.zoom = 1.0;
                }
            }
            View::Text(v) => {
                let dirty = v.text != v.saved && !v.truncated;
                if dirty && out(ui, &mut ty, "enreg", Icon::Save, false, tr!("Enregistrer (Ctrl+S) · l'original est gardé 30 jours dans Documents › Viewer › Sauvegardes"), 0.0).clicked() {
                    acts.push(Act::Save(true));
                }
                if dirty && out(ui, &mut ty, "copie", Icon::Copy, false, tr!("Enregistrer une copie (Ctrl+Maj+S)"), 0.0).clicked() {
                    acts.push(Act::Save(false));
                }
                if dirty && out(ui, &mut ty, "revert", Icon::Reset, false, tr!("Annuler les modifications"), 14.0).clicked() {
                    acts.push(Act::Revert);
                }
                if out(ui, &mut ty, "cherche", Icon::Search, v.ed.find_open, tr!("Rechercher (Ctrl+F) · remplacer (Ctrl+H)"), 0.0).clicked() {
                    v.ed.open_find();
                }
            }
            View::Docx(_) | View::DocxLoading(_) | View::Error(_) => {}
        }
        let r = Rect::from_min_size(pos2(tx, ap.bottom() - 34.0), vec2(34.0, 34.0));
        if r.top() > ty && btn(ui, "regarder", r, Genre::Icone, false, false, "", Some(Icon::Eye), tr!("Regarder (T ou Échap)"), p).clicked() {
            acts.push(Act::Table(false));
        }
    }

    /// Nom en grand, données, puis la partie propre au type. Renvoie le bas.
    #[allow(clippy::too_many_arguments)]
    fn b_infos(&mut self, ui: &mut Ui, cx: f32, cx1: f32, y0: f32, nb: &[PathBuf], pos: Option<usize>, p: &Palette, acts: &mut Vec<Act>) -> f32 {
        let (doux, fort) = (p.muted, p.text);
        let (path, size, modified) = {
            let t = &self.tabs[self.active];
            (t.path.clone(), t.size, t.modified)
        };
        let dossier = path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let posr = if nb.len() > 1 { texte(ui, pos2(cx1, y0 + 2.0), Align2::RIGHT_TOP, &format!("{} / {}", pos.map_or(1, |i| i + 1), nb.len()), mono(13.0), doux) } else { Rect::from_min_size(pos2(cx1, y0), Vec2::ZERO) };
        texte_max(ui, pos2(cx, y0 + 2.0), Align2::LEFT_TOP, &dossier, fb(13.0), doux, posr.left() - cx - 12.0);
        let ext = kind::ext(&path);
        let ext_w = ui.painter().layout_no_wrap(format!(".{ext}"), f(20.0), doux).size().x;
        let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let nom = texte_max(ui, pos2(cx - 2.0, y0 + 22.0), Align2::LEFT_TOP, &stem, fb(36.0), fort, cx1 - cx - ext_w - 8.0);
        texte(ui, pos2(nom.right() + 2.0, nom.bottom() - 7.0), Align2::LEFT_BOTTOM, &format!(".{ext}"), f(20.0), doux);
        let mut y = nom.bottom() + 10.0;
        let (date, heure) = super::ui::date_heure(modified).unwrap_or_default();
        let lignes: Vec<(String, String)> = {
            let t = &mut self.tabs[self.active];
            match &t.view {
                View::Image(v) => {
                    let (w, h) = v.dims();
                    vec![(format!("{w} × {h}"), format!("{} Mpx", kind::dec(format!("{:.1}", w as f64 * h as f64 / 1e6)))), (ext.to_uppercase(), kind::human_size(size)), (date, heure)]
                }
                View::Media(m) => {
                    let (d, def) = m.p.as_ref().map(|pl| (pl.duration, pl.size)).unwrap_or((0.0, (0, 0)));
                    let debit = if d > 0.0 { format!("{:.0} kbit/s", size as f64 * 8.0 / d / 1000.0) } else { String::new() };
                    let a = if def.0 > 0 { format!("{} × {}", def.0, def.1) } else { super::ui::mmss(d) };
                    let b = if def.0 > 0 { super::ui::mmss(d) } else { debit.clone() };
                    let mut v = vec![(a, b), (ext.to_uppercase(), kind::human_size(size))];
                    v.push(if def.0 > 0 { (debit, date) } else { (date, heure) });
                    v
                }
                View::Pdf(v) => {
                    let fmt = v.sizes.first().map(|(w, h)| super::ui::format_papier(*w, *h)).unwrap_or_default();
                    vec![(tr!("{n} page|{n} pages", n = v.pages), fmt), ("PDF".into(), kind::human_size(size)), (date, heure)]
                }
                View::Docx(b) => vec![
                    (tr!("{n} mot|{n} mots", n = docx::word_count(b)), tr!("{n} tableau|{n} tableaux", n = b.iter().filter(|x| matches!(x, Block::Table(_))).count())),
                    ("DOCX".into(), kind::human_size(size)),
                    (date, heure),
                ],
                View::Text(v) => vec![
                    (tr!("{n} ligne|{n} lignes", n = v.text.lines().count()), tr!("{n} caractère|{n} caractères", n = v.text.chars().count())),
                    (ext.to_uppercase(), v.enc.label().into()),
                    (kind::human_size(size), date),
                ],
                _ => vec![(ext.to_uppercase(), kind::human_size(size))],
            }
        };
        let col2 = cx + ((cx1 - cx) * 0.42).clamp(110.0, 160.0);
        for (a, b) in &lignes {
            texte_max(ui, pos2(cx, y), Align2::LEFT_TOP, a, mono(13.0), fort, col2 - cx - 10.0);
            texte_max(ui, pos2(col2, y), Align2::LEFT_TOP, b, mono(13.0), doux, cx1 - col2 - 70.0);
            y += 21.0;
        }
        // chemin : copier, montrer dans l'Explorateur
        let yi = y - 21.0 * lignes.len() as f32;
        if btn(ui, "chemin", Rect::from_min_size(pos2(cx1 - 26.0, yi), vec2(26.0, 26.0)), Genre::Icone, false, false, "", Some(Icon::Folder), tr!("Afficher dans l'Explorateur"), p).clicked() {
            acts.push(Act::Explorer(path.clone()));
        }
        if btn(ui, "copier-chemin", Rect::from_min_size(pos2(cx1 - 58.0, yi), vec2(26.0, 26.0)), Genre::Icone, false, false, "", Some(Icon::Link), tr!("Copier le chemin"), p).clicked() {
            acts.push(Act::CopyPath);
        }
        y += 18.0;
        let kind = self.tabs[self.active].kind;
        match kind {
            Kind::Image => y = self.b_rognage(ui, cx, cx1, y, p, acts),
            Kind::Audio | Kind::Video => y = self.b_coupe(ui, cx, cx1, y, p, acts),
            Kind::Pdf => {
                let hist = &mut self.s.search_history;
                if let View::Pdf(v) = &mut self.tabs[self.active].view {
                    if v.find_open {
                        super::ui::pdf_find(ui, Rect::from_min_size(pos2(cx, y), vec2(cx1 - cx, 30.0)), v, p, hist, false);
                        y += 36.0;
                    }
                    texte(ui, pos2(cx, y), Align2::LEFT_TOP, &format!("{} · {}", tr!("page {p}", p = v.page + 1), tr!("{p} %", p = format!("{:.0}", v.zoom * 100.0))), mono(13.0), doux);
                    y += 22.0;
                }
            }
            Kind::Text | Kind::Unknown => {
                if let View::Text(v) = &mut self.tabs[self.active].view {
                    ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(pos2(cx, y), pos2(cx1, y + 60.0))), |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut v.wrap, tr!("Retour à la ligne"));
                            if matches!(v.lang.as_str(), "md" | "markdown") {
                                ui.checkbox(&mut v.ed.preview, tr!("Aperçu (Ctrl+E)"));
                            }
                        });
                        if v.truncated {
                            ui.label(RichText::new(tr!("Tronqué à 8 Mo : lecture seule.")).color(p.del));
                        }
                    });
                    y += 30.0 + if v.truncated { 20.0 } else { 0.0 };
                }
            }
            _ => {}
        }
        y
    }

    /// Rognage : proportions en onglets typographiques, taille obtenue, « Rogner ».
    fn b_rognage(&mut self, ui: &mut Ui, cx: f32, cx1: f32, mut y: f32, p: &Palette, acts: &mut Vec<Act>) -> f32 {
        let t = &mut self.tabs[self.active];
        let View::Image(v) = &mut t.view else { return y };
        let mut x = cx;
        for (i, (s, _)) in RATIOS.iter().enumerate() {
            let sel = v.crop && i == self.ratio;
            let lab = tr!(s);
            let font = if sel { fb(14.0) } else { f(14.0) };
            let g = ui.painter().layout_no_wrap(lab.to_string(), font.clone(), p.text);
            let r = Rect::from_min_size(pos2(x, y), g.size());
            let resp = ui.interact(r.expand(4.0), egui::Id::unique(("ratio", i)), Sense::click());
            texte(ui, r.min, Align2::LEFT_TOP, lab, font, if sel || resp.hovered() { p.text } else { p.muted });
            if sel {
                ui.painter().hline(r.x_range(), r.bottom() + 5.0, Stroke::new(2.0, p.accent));
            }
            if resp.clicked() {
                self.ratio = i;
                v.crop = true;
                v.crop_rect = None;
            }
            x = r.right() + 16.0;
        }
        ui.painter().hline(cx..=cx1, y + 26.0, Stroke::new(1.0, p.border.gamma_multiply(0.8)));
        y += 42.0;
        let taille = match (v.crop, v.crop_rect) {
            (true, Some((a, b))) => {
                let r = Rect::from_two_pos(a, b);
                format!("{:.0} × {:.0}", r.width(), r.height())
            }
            _ => format!("{} × {}", v.dims().0, v.dims().1),
        };
        texte(ui, pos2(cx, y), Align2::LEFT_TOP, &taille, mono(22.0), p.text);
        if v.crop && v.crop_rect.is_some() {
            let rr = Rect::from_min_size(pos2(cx1 - 104.0, y - 4.0), vec2(104.0, 34.0));
            if btn(ui, "rogner-ok", rr, Genre::Secondaire, false, false, tr!("Rogner"), Some(Icon::Check), tr!("Rogner (Entrée)"), p).clicked() {
                acts.push(Act::Edit("Rogner"));
            }
        } else if !v.history.is_empty() {
            let h = format!("{} {} × {} · {}", tr!("Original"), v.orig.0, v.orig.1, v.history.iter().map(|h| tr!(h.as_str())).collect::<Vec<_>>().join(" · "));
            texte_max(ui, pos2(cx, y + 30.0), Align2::LEFT_TOP, &h, f(12.0), p.muted, cx1 - cx);
            y += 18.0;
        }
        y + 30.0
    }

    /// Coupe d'un son ou d'une vidéo : bornes, durée, boutons ; sous-titres (vidéo).
    fn b_coupe(&mut self, ui: &mut Ui, cx: f32, cx1: f32, mut y: f32, p: &Palette, acts: &mut Vec<Act>) -> f32 {
        let t = &mut self.tabs[self.active];
        let kind = t.kind;
        let ext = kind::ext(&t.path);
        let dur = t.player().map(|p| p.duration).unwrap_or(0.0);
        let (a, b) = (t.sel.0.unwrap_or(0.0), t.sel.1.unwrap_or(dur));
        let coupe = t.range().is_some();
        let mut x = cx;
        for (lab, val) in [(tr!("Début"), hms(a)), (tr!("Fin"), hms(b))] {
            let l = texte(ui, pos2(x, y + 4.0), Align2::LEFT_TOP, lab, f(13.0), p.muted);
            let r = texte(ui, pos2(l.right() + 8.0, y), Align2::LEFT_TOP, &val, mono(17.0), if coupe { p.accent } else { p.text });
            x = r.right() + 22.0;
        }
        y += 30.0;
        texte(ui, pos2(cx, y), Align2::LEFT_TOP, &super::ui::duree(b - a), mono(22.0), p.text);
        let w2 = 150.0;
        if kind == Kind::Video {
            let r1 = Rect::from_min_size(pos2(cx1 - 112.0, y - 4.0), vec2(112.0, 34.0));
            if btn(ui, "couper", r1, Genre::Principal, false, false, tr!("Couper"), Some(Icon::Scissors), tr!("Coupe rapide, sans réencodage : instantanée, qualité intacte ; démarre sur l'image clé la plus proche"), p).clicked() {
                acts.push(Act::Extrait(Extrait::Copie));
                acts.push(Act::Extract);
            }
            let r2 = Rect::from_min_size(pos2(r1.left() - w2 - 8.0, y - 4.0), vec2(w2, 34.0));
            if btn(ui, "precis", r2, Genre::Secondaire, false, false, tr!("À l'image près"), None, tr!("Coupe exacte, réencodée en H.264 (plus long)"), p).clicked() {
                acts.push(Act::Extrait(Extrait::Precis));
                acts.push(Act::Extract);
            }
        } else {
            let r1 = Rect::from_min_size(pos2(cx1 - 116.0, y - 4.0), vec2(116.0, 34.0));
            let info = if ext == "mp3" { tr!("Extrait MP3, sans réencodage") } else { tr!("Extrait en WAV") };
            if btn(ui, "extraire", r1, Genre::Principal, false, false, tr!("Extraire"), Some(Icon::Scissors), info, p).clicked() {
                acts.push(Act::Extrait(Extrait::Copie));
                acts.push(Act::Extract);
            }
        }
        y += 40.0;
        if kind == Kind::Video {
            let View::Media(m) = &mut self.tabs[self.active].view else { return y };
            match &m.subs {
                Some((name, cues)) => {
                    let l = texte_max(ui, pos2(cx, y), Align2::LEFT_TOP, &format!("{name} · {}", tr!("{n} réplique|{n} répliques", n = cues.len())), f(12.5), p.muted, cx1 - cx - 150.0);
                    let _ = l;
                    let rm = Rect::from_min_size(pos2(cx1 - 128.0, y - 6.0), vec2(28.0, 26.0));
                    if btn(ui, "dec-", rm, Genre::Secondaire, false, false, "−", None, tr!("Sous-titres plus tôt (G)"), p).clicked() {
                        m.sub_offset -= 0.1;
                    }
                    texte(ui, pos2(cx1 - 64.0, y + 7.0), Align2::CENTER_CENTER, &kind::dec(format!("{:+.1} s", m.sub_offset)), mono(12.5), p.text);
                    let rp = Rect::from_min_size(pos2(cx1 - 28.0, y - 6.0), vec2(28.0, 26.0));
                    if btn(ui, "dec+", rp, Genre::Secondaire, false, false, "+", None, tr!("Sous-titres plus tard (H)"), p).clicked() {
                        m.sub_offset += 0.1;
                    }
                }
                None => {
                    texte(ui, pos2(cx, y), Align2::LEFT_TOP, tr!("Pas de sous-titres (.srt, .vtt)"), f(12.5), p.muted);
                }
            }
            y += 24.0;
        }
        y
    }

    /// Convertir : la seule surface de verre. Formats en onglets typographiques, réglages du
    /// format, taille avant → après (réelle, une fois converti), lot, bouton.
    fn b_convertir(&mut self, ui: &mut Ui, cv: Rect, cx: f32, cx1: f32, p: &Palette, acts: &mut Vec<Act>) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let (k, ext, size, range) = (t.kind, kind::ext(&t.path), t.size, t.range());
        let targets = convert::targets(k, &ext);
        // verre (marqué pour le socle) avec un liseré
        let rayon = self.hab.arrondi() as f32;
        self.hab.marquer(ui.ctx(), cv, rayon);
        if !self.hab.avec_image() {
            ui.painter().rect_filled(cv, cr(rayon), self.hab.palette_base().surface);
        }
        let reflet = if !self.hab.avec_image() { p.border } else if self.hab.sombre() { Color32::WHITE.gamma_multiply(0.14) } else { Color32::WHITE.gamma_multiply(0.75) };
        ui.painter().rect_stroke(cv, cr(rayon), Stroke::new(1.0, reflet), egui::StrokeKind::Inside);
        let mut y = cv.top() + 18.0;
        texte(ui, pos2(cx, y), Align2::LEFT_TOP, tr!("Convertir"), fb(15.0), p.text);
        if targets.is_empty() {
            texte(ui, pos2(cx, y + 34.0), Align2::LEFT_TOP, tr!("Aucune conversion pour ce type de fichier."), f(13.0), p.muted);
            return;
        }
        if self.target.is_none_or(|x| !targets.contains(&x)) {
            self.target = targets.first().copied();
        }
        let Some(tg) = self.target else { return };
        y += 34.0;
        let mut x = cx;
        for (i, t) in targets.iter().enumerate() {
            let sel = *t == tg;
            let font = if sel { fb(13.0) } else { f(13.0) };
            let g = ui.painter().layout_no_wrap(t.label().to_string(), font.clone(), p.text);
            if x + g.size().x > cx1 {
                x = cx;
                y += 24.0;
            }
            let r = Rect::from_min_size(pos2(x, y), g.size());
            let resp = ui.interact(r.expand(4.0), egui::Id::unique(("cible", i)), Sense::click());
            texte(ui, r.min, Align2::LEFT_TOP, t.label(), font, if sel || resp.hovered() { p.text } else { p.muted });
            if sel {
                ui.painter().hline(r.x_range(), r.bottom() + 4.0, Stroke::new(2.0, p.accent));
            }
            if resp.on_hover_text(t.hint(k)).clicked() {
                acts.push(Act::Target(*t));
            }
            x = r.right() + 14.0;
        }
        y += 34.0;
        // réglages du format
        let opts = &mut self.opts;
        let puces = |ui: &Ui, y: f32, x: &mut f32, id: &str, vals: &[(u32, &str)], cur: u32| -> Option<u32> {
            let mut r = None;
            for (i, (v, l)) in vals.iter().enumerate() {
                let sel = *v == cur;
                let font = if sel { fb(12.5) } else { f(12.5) };
                let g = ui.painter().layout_no_wrap(l.to_string(), font.clone(), p.text);
                let rr = Rect::from_min_size(pos2(*x, y), g.size());
                let resp = ui.interact(rr.expand(3.0), egui::Id::unique((id, i)), Sense::click());
                texte(ui, rr.min, Align2::LEFT_TOP, l, font, if sel || resp.hovered() { p.text } else { p.muted });
                if sel {
                    ui.painter().hline(rr.x_range(), rr.bottom() + 3.0, Stroke::new(1.5, p.accent));
                }
                if resp.clicked() {
                    r = Some(*v);
                }
                *x = rr.right() + 12.0;
            }
            *x += 10.0;
            r
        };
        let mut x = cx;
        let mut ligne_options = true;
        match tg {
            Target::Mp3 => {
                if let Some(v) = puces(ui, y, &mut x, "kbps", &[(128, "128"), (192, "192"), (320, "320 kbit/s")], opts.mp3_kbps) {
                    opts.mp3_kbps = v;
                }
            }
            Target::Mp4 => {
                if let Some(v) = puces(ui, y, &mut x, "mp4h", &[(0, tr!("native")), (1080, "1080p"), (720, "720p"), (480, "480p")], opts.mp4_height) {
                    opts.mp4_height = v;
                }
                if let Some(v) = puces(ui, y, &mut x, "mp4q", &[(2500, tr!("légère")), (6000, tr!("bonne")), (12000, tr!("haute"))], opts.mp4_kbps) {
                    opts.mp4_kbps = v;
                }
            }
            Target::Pdf if k == Kind::Image => {
                if let Some(v) = puces(ui, y, &mut x, "scan", &[(0, tr!("Couleur")), (1, tr!("Document scanné"))], opts.pdf_scan as u32) {
                    opts.pdf_scan = v == 1;
                }
            }
            Target::Gif if k == Kind::Video => {
                if let Some(v) = puces(ui, y, &mut x, "gifw", &[(320, "320"), (480, "480"), (720, "720 px")], opts.gif_width) {
                    opts.gif_width = v;
                }
                if let Some(v) = puces(ui, y, &mut x, "gifr", &[(10, "10"), (12, "12"), (15, "15"), (24, tr!("24 i/s"))], opts.gif_fps as u32) {
                    opts.gif_fps = v as f64;
                }
            }
            _ => ligne_options = false,
        }
        if ligne_options {
            y += 26.0;
        }
        // taille avant → après (après : celle du dernier fichier produit, s'il vient d'ici)
        let fait = self.last_out.first().filter(|o| kind::ext(o) == tg.ext()).and_then(|o| std::fs::metadata(o).ok()).map(|m| m.len());
        let a = texte(ui, pos2(cx, y + 9.0), Align2::LEFT_TOP, &kind::human_size(size), mono(15.0), p.muted);
        icone(ui, pos2(a.right() + 14.0, a.center().y), 14.0, Icon::ArrowRight, p.muted);
        let apres = fait.map(kind::human_size).unwrap_or_else(|| tg.label().to_string());
        texte_max(ui, pos2(a.right() + 28.0, y), Align2::LEFT_TOP, &apres, fb(28.0), p.text, cx1 - a.right() - 150.0);
        // qualité (JPG, WEBP) : glisser sur la valeur
        let q = match tg {
            Target::Jpg => Some(&mut opts.jpg_quality),
            Target::Webp => Some(&mut opts.webp_quality),
            _ => None,
        };
        if let Some(q) = q {
            let r = Rect::from_min_size(pos2(cx1 - 120.0, y + 6.0), vec2(120.0, 22.0));
            let aide = if *q >= 100 && tg == Target::Webp { tr!("100 : sans perte") } else { tr!("Glisser pour changer") };
            ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)), |ui| {
                ui.add(egui::DragValue::new(q).range(40..=100).prefix(format!("{} ", tr!("qualité"))).speed(0.5)).on_hover_text(aide);
            });
        }
        y += 40.0;
        if matches!(k, Kind::Audio | Kind::Video) && matches!(tg, Target::Mp3 | Target::Wav | Target::Gif | Target::Mp4) {
            let txt = match (range, tg) {
                (Some((a, b)), _) => tr!("Sélection : {a} → {b}", a = hms(a), b = hms(b)),
                (None, Target::Gif) => tr!("5 s à partir de la position actuelle").into(),
                (None, _) => tr!("Fichier entier").into(),
            };
            texte(ui, pos2(cx, y), Align2::LEFT_TOP, &txt, f(12.5), p.muted);
        }
        // boutons
        let busy = self.job.is_some();
        let rb = Rect::from_min_size(pos2(cx1 - 128.0, cv.bottom() - 52.0), vec2(128.0, 36.0));
        if btn(ui, "convertir", rb, Genre::Principal, false, false, tr!("Convertir"), Some(Icon::Convert), &tr!("Convertir en {f} (à côté de l'original, sans l'écraser)", f = tg.label()), p).clicked() && !busy {
            acts.push(Act::Convert);
        }
        let same = self.same_kind().len();
        let mut gauche = rb.left();
        if same > 1 {
            let lab = tr!("Les {n}", n = same);
            let w = ui.painter().layout_no_wrap(lab.clone(), f(14.0), p.text).size().x + 48.0;
            let rl = Rect::from_min_size(pos2(rb.left() - w - 8.0, rb.top()), vec2(w, 36.0));
            let info = if tg == Target::Pdf && k == Kind::Image { tr!("Prendre les {c} images ouvertes (ordre des onglets)", c = same) } else { tr!("Appliquer aux {c} onglets « {k} »", c = same, k = kind::label(k).to_lowercase()) };
            if btn(ui, "lot", rl, Genre::Secondaire, self.batch, false, &lab, Some(Icon::Grid), &info, p).clicked() {
                acts.push(Act::Batch);
            }
            gauche = rl.left();
            if self.batch && tg == Target::Pdf && k == Kind::Image {
                ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(pos2(cx, rb.top() - 30.0), pos2(cx1, rb.top() - 4.0))), |ui| {
                    ui.checkbox(&mut self.opts.pdf_merge, tr!("Dans un seul PDF"));
                });
            }
        }
        // résultat : à glisser vers l'Explorateur, Discord, un mail… ; clic : ouvrir ici
        if let Some(o) = self.last_out.first().cloned() {
            let name = o.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let n = self.last_out.len();
            let lab = if n > 1 { format!("{name}  +{}", n - 1) } else { name };
            let rr = Rect::from_min_max(pos2(cx, rb.top()), pos2(gauche - 40.0, rb.bottom()));
            if rr.width() > 60.0 {
                let resp = ui.interact(rr, egui::Id::unique("resultat"), Sense::click_and_drag());
                icone(ui, pos2(rr.left() + 8.0, rr.center().y), 16.0, Icon::Drag, p.add);
                texte_max(ui, pos2(rr.left() + 24.0, rr.center().y), Align2::LEFT_CENTER, &lab, f(13.0), if resp.hovered() { p.text } else { p.muted }, rr.width() - 28.0);
                let resp = resp.on_hover_text(tr!("Glissez vers l'Explorateur, Discord, un mail… — clic : ouvrir ici"));
                if resp.drag_started() {
                    acts.push(Act::DragOut);
                } else if resp.clicked() && o.is_file() && kind::supported(&o) {
                    acts.push(Act::OpenPath(o.clone()));
                }
                if btn(ui, "montrer", Rect::from_min_size(pos2(rr.right() + 4.0, rr.center().y - 15.0), vec2(30.0, 30.0)), Genre::Icone, false, false, "", Some(Icon::Folder), tr!("Afficher dans l'Explorateur"), p).clicked() {
                    acts.push(Act::Explorer(o));
                }
            }
        }
        let _ = cv;
    }

    /// Planche contact : lignes justifiées aux vraies proportions, sans légende ; les fichiers qui
    /// ne sont pas des images sont des fiches nettes (icône, nom, taille).
    #[allow(clippy::too_many_arguments)]
    fn b_planche(&mut self, ui: &Ui, r: Rect, nb: &[PathBuf], pos: Option<usize>, p: &Palette, acts: &mut Vec<Act>) {
        let n = nb.len();
        if n == 0 {
            return;
        }
        let tailles: Vec<u64> = {
            let c = pos.unwrap_or(0);
            let lo = c.saturating_sub(4);
            (0..n).map(|i| if i >= lo && i < lo + 40 { self.taille(&nb[i]) } else { 0 }).collect()
        };
        let Some(pl) = self.planche.as_ref().filter(|pl| pl.items.len() == n) else { return };
        let g = 10.0;
        let th = ((r.height() - g) / 2.0).clamp(70.0, 220.0);
        let lignes = (((r.height() + g) / (th + g)).floor() as usize).max(1);
        let c = pos.unwrap_or(0);
        let mut i = c.saturating_sub(2);
        let mut y = r.top();
        for _ in 0..lignes {
            if i >= n {
                break;
            }
            let mut j = i;
            let mut somme = 0.0;
            while j < n && (somme + pl.items[j].ratio) * th + g * (j - i) as f32 <= r.width() {
                somme += pl.items[j].ratio;
                j += 1;
            }
            if j == i {
                somme = pl.items[i].ratio;
                j = i + 1;
            }
            let plein = j < n;
            let h = if plein { (r.width() - g * (j - i - 1) as f32) / somme } else { th };
            let mut x = r.left();
            for k in i..j {
                let it = &pl.items[k];
                let rr = Rect::from_min_size(pos2(x, y), vec2(it.ratio * h, h));
                x = rr.right() + g;
                vignette(ui, rr, it, &nb[k], p, 3.0);
                let resp = ui.interact(rr, egui::Id::unique(("planche", k)), Sense::click());
                if k == c {
                    ui.painter().rect_stroke(rr.expand(4.0), cr(6.0), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_stroke(rr, cr(3.0), Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.85)), egui::StrokeKind::Inside);
                }
                if resp.clicked() && k != c {
                    acts.push(Act::OpenPath(nb[k].clone()));
                }
                let nom = nb[k].file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                resp.on_hover_text(if tailles[k] > 0 { format!("{nom} · {}", kind::human_size(tailles[k])) } else { nom });
            }
            i = j;
            y += h + g;
            if y + 40.0 > r.bottom() {
                break;
            }
        }
    }
}

/// Une vignette : l'image (aux vraies proportions), sinon une fiche nette.
fn vignette(ui: &Ui, r: Rect, it: &Vignette, path: &Path, p: &Palette, rayon: f32) {
    match &it.tex {
        Some(t) => {
            egui::Image::new((t.id(), r.size())).corner_radius(cr(rayon)).paint_at(ui, r);
        }
        None if it.kind == Kind::Image => {
            ui.painter().rect_filled(r, cr(rayon), p.soft);
        }
        None => {
            ui.painter().rect(r, cr(rayon), p.surface, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            let grand = r.height() > 90.0;
            icone(ui, pos2(r.center().x, r.top() + r.height() * if grand { 0.36 } else { 0.42 }), if grand { 26.0 } else { 18.0 }, icone_de(it.kind), p.muted);
            if grand {
                let nom = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                texte_max(ui, pos2(r.center().x, r.bottom() - 30.0), Align2::CENTER_CENTER, &nom, f(11.0), p.text, r.width() - 10.0);
            }
            texte(ui, pos2(r.center().x, r.bottom() - if grand { 15.0 } else { 10.0 }), Align2::CENTER_CENTER, &kind::ext(path).to_uppercase(), mono(10.5), p.muted);
        }
    }
}

pub(super) enum Strip<'a> {
    Thumbs(&'a [Option<TextureHandle>]),
    Wave(Option<&'a [f32]>),
}

/// Frise de montage (B) : vignettes ou forme d'onde, cadre à poignées qu'on rapproche pour
/// couper, tête de lecture, repères. Glisser ailleurs = se déplacer.
pub(super) fn trim_strip(ui: &mut Ui, r: Rect, pl: &mut Player, sel: &mut (Option<f64>, Option<f64>), content: Strip, p: &Palette, marks: &[Mark]) {
    const HW: f32 = 16.0;
    let dur = pl.duration.max(0.001);
    let id = egui::Id::unique("trim_strip");
    let resp = ui.interact(r, id, Sense::click_and_drag());
    let inner = r.shrink2(vec2(HW, 4.0));
    let x_of = |t: f64| inner.left() + (t / dur).clamp(0.0, 1.0) as f32 * inner.width();
    let t_of = |x: f32| (((x - inner.left()) / inner.width()).clamp(0.0, 1.0) as f64) * dur;
    let (a, b) = (sel.0.unwrap_or(0.0), sel.1.unwrap_or(dur));
    ui.painter().rect_filled(inner, cr(6.0), Color32::from_black_alpha(70));
    let painter = ui.painter_at(inner);
    match content {
        Strip::Thumbs(th) => {
            let n = th.len();
            let aspect = th.iter().flatten().next().map(|t| t.size_vec2().x / t.size_vec2().y).unwrap_or(16.0 / 9.0);
            let tile_aspect = aspect.min(1.25);
            let tile_w = (inner.height() * tile_aspect).max(24.0);
            let u = (tile_aspect / aspect).min(1.0);
            let uv = Rect::from_min_max(pos2(0.5 - u / 2.0, 0.0), pos2(0.5 + u / 2.0, 1.0));
            let tiles = (inner.width() / tile_w).ceil().max(1.0) as usize;
            for k in 0..tiles {
                let x0 = inner.left() + k as f32 * tile_w;
                let tr = Rect::from_min_size(pos2(x0, inner.top()), vec2(tile_w, inner.height()));
                let tc = ((x0 + tile_w / 2.0 - inner.left()) / inner.width()).clamp(0.0, 0.999);
                let idx = (tc * n as f32) as usize;
                let tex = (0..n).flat_map(|d| [idx.saturating_sub(d), (idx + d).min(n.saturating_sub(1))]).find_map(|i| th.get(i).and_then(|t| t.as_ref()));
                if let Some(t) = tex {
                    painter.image(t.id(), tr.shrink2(vec2(0.5, 0.0)), uv, Color32::WHITE);
                }
            }
        }
        Strip::Wave(Some(pk)) => {
            let n = pk.len().max(1);
            let bw = inner.width() / n as f32;
            let px = x_of(pl.time());
            for (i, v) in pk.iter().enumerate() {
                let x = inner.left() + i as f32 * bw;
                let hh = (v.sqrt() * inner.height() * 0.92).max(2.0);
                let c = if x < px { p.accent } else { p.text.gamma_multiply(0.45) };
                painter.rect_filled(Rect::from_center_size(pos2(x + bw / 2.0, inner.center().y), vec2((bw - 1.0).max(1.0), hh)), CornerRadius::ZERO, c);
            }
        }
        Strip::Wave(None) => {
            painter.text(inner.center(), Align2::CENTER_CENTER, tr!("Analyse de la forme d'onde…"), f(13.0), p.muted);
        }
    }
    let (xa, xb) = (x_of(a), x_of(b));
    let dim = Color32::from_black_alpha(140);
    if xa > inner.left() {
        painter.rect_filled(Rect::from_min_max(inner.min, pos2(xa, inner.max.y)), CornerRadius::ZERO, dim);
    }
    if xb < inner.right() {
        painter.rect_filled(Rect::from_min_max(pos2(xb, inner.min.y), inner.max), CornerRadius::ZERO, dim);
    }
    let frame = Rect::from_min_max(pos2(xa - HW, r.top()), pos2(xb + HW, r.bottom()));
    let trimmed = sel.0.is_some() || sel.1.is_some();
    let fc = if trimmed { p.accent } else { p.text };
    ui.painter().rect_stroke(frame, cr(8.0), Stroke::new(3.0, fc), egui::StrokeKind::Inside);
    let hl = Rect::from_min_max(frame.min, pos2(xa, frame.max.y));
    let hr = Rect::from_min_max(pos2(xb, frame.min.y), frame.max);
    for (h, left) in [(hl, true), (hr, false)] {
        let c = if left { CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 } } else { CornerRadius { nw: 0, sw: 0, ne: 8, se: 8 } };
        ui.painter().rect_filled(h, c, fc);
        ui.painter().rect_filled(Rect::from_center_size(h.center(), vec2(3.0, (h.height() * 0.36).max(10.0))), cr(2.0), if trimmed { p.on_accent } else { p.popup });
    }
    let x = x_of(pl.time());
    ui.painter().line_segment([pos2(x, r.top() - 5.0), pos2(x, r.bottom() + 5.0)], Stroke::new(3.0, Color32::WHITE));
    ui.painter().line_segment([pos2(x, r.top() - 5.0), pos2(x, r.bottom() + 5.0)], Stroke::new(1.0, Color32::from_black_alpha(90)));
    ui.painter().circle_filled(pos2(x, r.top() - 5.0), 4.0, Color32::WHITE);
    let hover = ui.input(|i| i.pointer.hover_pos());
    let mut tip: Option<&str> = None;
    for (t, c, label) in marks {
        let mx = x_of(*t);
        ui.painter().line_segment([pos2(mx, inner.top()), pos2(mx, inner.bottom())], Stroke::new(2.0, c.gamma_multiply(0.85)));
        let tri = vec![pos2(mx - 5.0, r.top() - 1.0), pos2(mx + 5.0, r.top() - 1.0), pos2(mx, r.top() + 6.0)];
        ui.painter().add(egui::Shape::convex_polygon(tri, *c, Stroke::new(1.0, Color32::from_black_alpha(80))));
        if hover.is_some_and(|h| r.expand2(vec2(0.0, 6.0)).contains(h) && (h.x - mx).abs() < 6.0) {
            tip = Some(label.as_str());
        }
    }
    if let Some(tip) = tip {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("repere"), egui::PopupAnchor::Pointer).show(|ui| ui.label(tip));
    }
    let mode_id = id.with("mode");
    if resp.drag_started() || resp.clicked() {
        let q = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or_default();
        let mode: u8 = if hl.expand2(vec2(8.0, 4.0)).contains(q) {
            1
        } else if hr.expand2(vec2(8.0, 4.0)).contains(q) {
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
                let snap = marks.iter().map(|m| m.0).filter(|m| (x_of(*m) - q.x).abs() < 6.0).min_by(|a, b| (x_of(*a) - q.x).abs().total_cmp(&(x_of(*b) - q.x).abs()));
                pl.seek(snap.filter(|_| resp.clicked()).unwrap_or(t));
            }
        }
    }
    if resp.drag_stopped() {
        if let (Some(a), Some(b)) = *sel {
            if a <= 0.01 && b >= dur - 0.01 {
                *sel = (None, None);
            }
        }
    }
    let hp = ui.input(|i| i.pointer.hover_pos()).unwrap_or_default();
    if hl.expand(6.0).contains(hp) || hr.expand(6.0).contains(hp) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if let Some(q) = resp.hover_pos() {
        let t = match mode {
            1 if resp.dragged() => a,
            2 if resp.dragged() => b,
            _ => t_of(q.x),
        };
        resp.on_hover_text_at_pointer(hms(t));
    }
}
