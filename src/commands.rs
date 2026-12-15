//! Palette de commandes Ctrl+K (socle) et aide F1 : toutes les actions du lecteur au clavier,
//! filtrées en flou (« webp », « pivo », « sombre »…). La liste dépend de l'onglet actif et
//! n'est construite que quand la palette ou l'aide est ouverte.

use super::*;
use socle::icons::Icon;
use socle::tr;
use socle::ui::Command;

impl App {
    pub(crate) fn commands(&self) -> Vec<Command> {
        let mut v = Vec::new();
        let has = !self.tabs.is_empty();
        let kind = self.tabs.get(self.active).map(|t| t.kind);
        let f = tr!("Fichier");
        v.push(Command::new("open", tr!("Ouvrir un fichier…")).group(f).keys(self.touche("ouvrir")).icon(Icon::Open));
        v.push(Command::new("close", tr!("Fermer l'onglet")).group(f).keys(self.touche("fermer")).icon(Icon::Close).enabled(has));
        v.push(Command::new("next", tr!("Fichier suivant du dossier")).group(f).keys("PgSuiv").icon(Icon::Next).enabled(has));
        v.push(Command::new("prev", tr!("Fichier précédent du dossier")).group(f).keys("PgPréc").icon(Icon::Back).enabled(has));
        v.push(Command::new("openwith", tr!("Ajouter à « Ouvrir avec » de Windows")).group(f));
        v.push(Command::new("dossier", tr!("Convertir un dossier…")).group(f).icon(Icon::Folder));
        v.push(Command::new("update", tr!("Vérifier les mises à jour")).group(f).icon(Icon::Refresh));
        v.push(Command::new("autoupdate", if self.s.no_auto_update { tr!("Vérifier les mises à jour chaque jour : activer") } else { tr!("Vérifier les mises à jour chaque jour : couper") }).group(f).icon(Icon::Clock));
        let g = tr!("Vue");
        let sombre = self.hab.sombre();
        v.push(Command::new("table", if self.table { tr!("Regarder (A)") } else { tr!("Retoucher, convertir (B)") }).group(g).keys(self.touche("table")).icon(if self.table { Icon::Eye } else { Icon::Crop }).enabled(has));
        v.push(Command::new("theme", if sombre { tr!("Thème clair") } else { tr!("Thème sombre") }).group(g).icon(if sombre { Icon::Sun } else { Icon::Moon }));
        v.push(Command::new("clean", tr!("Vue épurée / normale")).group(g).keys(self.touche("epuree")).icon(Icon::Clean).enabled(has));
        v.push(Command::new("full", tr!("Plein écran")).group(g).keys(self.touche("plein")).icon(Icon::Fullscreen).enabled(has));
        v.push(Command::new("reglages", tr!("Réglages…")).group(g).icon(Icon::Settings));
        v.push(Command::new("help", tr!("Tous les raccourcis")).group(g).keys("F1").icon(Icon::Keyboard));
        match kind {
            Some(Kind::Image) => {
                let g = tr!("Image");
                v.push(Command::new("img:Pivoter à gauche", tr!("Pivoter à gauche")).group(g).keys(self.touche("pivoterg")).icon(Icon::RotL));
                v.push(Command::new("img:Pivoter à droite", tr!("Pivoter à droite")).group(g).keys(self.touche("pivoterd")).icon(Icon::RotR));
                v.push(Command::new("img:Miroir horizontal", tr!("Miroir horizontal")).group(g).icon(Icon::FlipH));
                v.push(Command::new("img:Miroir vertical", tr!("Miroir vertical")).group(g).icon(Icon::FlipV));
                v.push(Command::new("crop", tr!("Rogner")).group(g).icon(Icon::Crop));
                v.push(Command::new("img:Réduire 50 %", tr!("Réduire à 50 %")).group(g));
                v.push(Command::new("img:Limiter à 1920 px", tr!("Limiter à 1920 px")).group(g));
                v.push(Command::new("infos", tr!("Supprimer les infos (GPS, appareil, date)…")).group(g).icon(Icon::Shield));
                v.push(Command::new("undo", tr!("Annuler la modification")).group(g).keys(self.touche("annuler")).icon(Icon::Undo));
                v.push(Command::new("savecopy", tr!("Enregistrer une copie")).group(g).keys("Ctrl+S").icon(Icon::Save));
                v.push(Command::new("replace", tr!("Remplacer l'original")).group(g).keys("Ctrl+Maj+S"));
            }
            Some(Kind::Text) => {
                v.push(Command::new("save", tr!("Enregistrer")).group(tr!("Texte")).keys("Ctrl+S").icon(Icon::Save));
                v.push(Command::new("savecopy", tr!("Enregistrer une copie")).group(tr!("Texte")).keys("Ctrl+Maj+S"));
            }
            Some(Kind::Audio) | Some(Kind::Video) => {
                let g = tr!("Lecture");
                v.push(Command::new("play", tr!("Lecture / pause")).group(g).keys(self.touche("lecture")).icon(Icon::Play));
                v.push(Command::new("back10", tr!("Reculer de 10 s")).group(g).keys(self.touche("recul10")).icon(Icon::Back10));
                v.push(Command::new("fwd10", tr!("Avancer de 10 s")).group(g).keys(self.touche("avance10")).icon(Icon::Fwd10));
                v.push(Command::new("in", tr!("Début de la coupe ici")).group(tr!("Montage")).keys(self.touche("debut")).icon(Icon::MarkIn));
                v.push(Command::new("out", tr!("Fin de la coupe ici")).group(tr!("Montage")).keys(self.touche("fin")).icon(Icon::MarkOut));
                v.push(Command::new("keepall", tr!("Tout garder (annuler la sélection)")).group(tr!("Montage")).keys(self.touche("toutgarder")));
                v.push(Command::new("loop", tr!("Boucle sur la sélection")).group(tr!("Montage")).icon(Icon::Loop));
                v.push(Command::new("extract", tr!("Extraire la sélection")).group(tr!("Montage")).keys("Ctrl+S").icon(Icon::Scissors));
                v.push(Command::new("cut_fast", tr!("Couper la sélection (rapide)")).group(tr!("Montage")).icon(Icon::Scissors));
                v.push(Command::new("cut_exact", tr!("Couper la sélection (précis)")).group(tr!("Montage")).icon(Icon::Scissors));
                if kind == Some(Kind::Video) {
                    v.push(Command::new("capture", tr!("Capturer l'image en PNG")).group(g).keys(self.touche("capture")).icon(Icon::Camera));
                    v.push(Command::new("subs", tr!("Sous-titres oui / non")).group(g).keys(self.touche("soustitres")).icon(Icon::Subs));
                    v.push(Command::new("sfind", tr!("Chercher une phrase dans les sous-titres")).group(g).keys("Ctrl+F").icon(Icon::Search));
                    v.push(Command::new("mom_next", tr!("Point fort suivant")).group(tr!("Points forts")).keys(self.touche("fortsuiv")).icon(Icon::Bolt));
                    v.push(Command::new("mom_prev", tr!("Point fort précédent")).group(tr!("Points forts")).keys(self.touche("fortprec")).icon(Icon::Bolt));
                    v.push(Command::new("mom_export", tr!("Exporter ce moment (±10 s)")).group(tr!("Points forts")).keys(self.touche("exporter")).icon(Icon::Scissors));
                }
            }
            _ => {}
        }
        // Conversions possibles pour l'onglet actif
        if let Some(t) = self.tabs.get(self.active) {
            for (i, tg) in convert::targets(t.kind, &kind::ext(&t.path)).iter().enumerate() {
                v.push(Command::new(format!("conv:{i}"), tr!("Convertir en {f}", f = tg.label())).group(tr!("Convertir")).icon(Icon::Convert));
            }
        }
        v.extend(socle::i18n::commands());
        v.extend(self.hab.commandes());
        v
    }

    pub(crate) fn run_command(&mut self, ctx: &egui::Context, id: &str) {
        if let Some(code) = socle::i18n::run_command(id) {
            self.s.langue = code.into();
            return;
        }
        match self.hab.executer(ctx, id) {
            Some(socle::theme::Retour::OuvrirApparence) => {
                self.reglages = true;
                return;
            }
            Some(socle::theme::Retour::Fait) => return,
            None => {}
        }
        match id {
            "open" => {
                let p = winx::open_dialog();
                self.open_paths(ctx, p);
            }
            "close" => self.close(self.active),
            "next" => self.neighbour(ctx, 1),
            "prev" => self.neighbour(ctx, -1),
            "openwith" => match winx::register_open_with() {
                Ok(n) => self.toasts.ok(tr!("Inscrit pour {n} extensions : clic droit › Ouvrir avec › Viewer", n = n)),
                Err(e) => self.toasts.error(e),
            },
            "update" => self.check_updates(true),
            "theme" => self.toggle_theme(ctx),
            "table" => self.set_table(!self.table),
            "reglages" => self.reglages = true,
            "autoupdate" => self.s.no_auto_update = !self.s.no_auto_update,
            "extract" => self.extraire(),
            "clean" => self.panels = !self.panels,
            "full" => self.want_fullscreen = Some(!self.fullscreen),
            "help" => self.help_open = true,
            "crop" => {
                self.set_table(true);
                if let Some(View::Image(v)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    v.crop = true;
                    v.crop_rect = None;
                }
            }
            "undo" => self.undo_image(),
            "infos" => self.ouvrir_infos(),
            "dossier" => self.dialogue_dossier(),
            "save" => self.save_current(false),
            "savecopy" => {
                let is_text = matches!(self.tabs.get(self.active).map(|t| &t.view), Some(View::Text(_)));
                self.save_current(is_text);
            }
            "replace" => self.save_current(true),
            "capture" => self.capture(),
            "cut_fast" => self.cut_media(false),
            "cut_exact" => self.cut_media(true),
            "mom_export" => self.export_moment(),
            "sfind" => {
                if let Some(View::Media(m)) = self.tabs.get_mut(self.active).map(|t| &mut t.view) {
                    if m.subs.is_some() {
                        m.sfind_open = true;
                        m.sfind_focus = true;
                        m.sac.reset();
                        return;
                    }
                }
                self.toasts.error(tr!("Pas de sous-titres : glissez un fichier .srt ou .vtt sur la vidéo pour y chercher une phrase."));
            }
            _ => {
                if let Some(what) = id.strip_prefix("img:") {
                    self.edit_image(what);
                } else if let Some(i) = id.strip_prefix("conv:").and_then(|i| i.parse::<usize>().ok()) {
                    let tg = self.tabs.get(self.active).and_then(|t| convert::targets(t.kind, &kind::ext(&t.path)).get(i).copied());
                    if let Some(tg) = tg {
                        self.start_convert(tg, vec![self.active]);
                    }
                } else {
                    self.media_command(id);
                }
            }
        }
    }

    fn media_command(&mut self, id: &str) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        if id == "subs" {
            if let View::Media(m) = &mut t.view {
                m.subs_on = !m.subs_on;
            }
            return;
        }
        if id == "keepall" {
            t.sel = (None, None);
            return;
        }
        if id == "loop" {
            if let View::Media(m) = &mut t.view {
                m.loop_sel = !m.loop_sel;
            }
            return;
        }
        let moments: Vec<f64> = match &t.view {
            View::Media(m) => m.moments.iter().flatten().map(|x| x.t).collect(),
            _ => Vec::new(),
        };
        let Some(p) = t.player() else { return };
        let (now, dur) = (p.time(), p.duration);
        match id {
            "mom_next" => {
                if let Some(&x) = moments.iter().find(|&&x| x > now + 0.5) {
                    p.seek(x);
                }
            }
            "mom_prev" => {
                if let Some(&x) = moments.iter().rev().find(|&&x| x < now - 1.0) {
                    p.seek(x);
                }
            }
            "play" => p.toggle(),
            "back10" => p.seek(now - 10.0),
            "fwd10" => p.seek(now + 10.0),
            "in" => t.sel = (Some(now), Some(t.sel.1.filter(|b| *b > now + 0.05).unwrap_or(dur))),
            "out" => t.sel = (Some(t.sel.0.filter(|a| *a < now - 0.05).unwrap_or(0.0)), Some(now)),
            _ => {}
        }
    }

    /// Ctrl+K (palette) et F1 (aide) : à appeler à chaque image, après le reste de l'interface.
    pub(crate) fn draw_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.is_open() && !self.help_open {
            return;
        }
        let cmds = self.commands();
        let p = self.pal;
        if self.palette.is_open() {
            if let Some(id) = self.palette.show(ctx, &p, &cmds) {
                self.run_command(ctx, &id);
                self.s.palette_recent = self.palette.recent.clone();
            }
        }
        if self.help_open {
            socle::ui::help_window(ctx, &p, &mut self.help_open, &cmds);
        }
        // En lecture GPU, la vidéo est une sous-fenêtre au-dessus de l'interface : on y découpe
        // la palette et l'aide pour qu'elles restent visibles.
        for (id, open) in [("socle-palette", self.palette.is_open()), ("socle-aide", self.help_open)] {
            if let Some(r) = ctx.memory(|m| m.area_rect(egui::Id::unique(id))).filter(|_| open) {
                self.occl.push(r);
            }
        }
    }
}
