//! Deux fenêtres modales : « Supprimer les infos » (GPS, appareil, date…) d'une ou plusieurs
//! images, et « Convertir un dossier ». Elles montrent d'abord ce qui va se passer, puis le bilan.

use super::*;
use crate::{lot, meta};
use egui::Color32;

pub(super) struct InfosDlg {
    items: Vec<(PathBuf, Result<meta::Found, String>)>,
    remplacer: bool,
    resultats: Option<Vec<(PathBuf, Result<meta::Done, String>)>>,
}

pub(super) struct LotDlg {
    dir: PathBuf,
    recursif: bool,
    liste: lot::Liste,
    formats: Vec<(Target, usize)>,
    choix: usize,
    run: Option<Arc<lot::Avancement>>,
    cible: Option<Target>,
    bilan: Option<lot::Bilan>,
}

impl LotDlg {
    /// Une conversion de dossier tourne.
    pub(super) fn en_cours(&self) -> bool {
        self.run.is_some() && self.bilan.is_none()
    }
}

fn nom(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// Libellé lisible d'un élément « autre » de `meta::Found`.
fn autre(k: &str) -> String {
    match k {
        "xmp" => tr!("XMP (données ajoutées par des logiciels)"),
        "iptc" => tr!("IPTC (légende, mots-clés, crédits)"),
        "commentaire" => tr!("commentaires"),
        "miniature" => tr!("miniature intégrée"),
        "fabricant" => tr!("données propres au fabricant"),
        "texte" => tr!("textes intégrés (descriptions, paramètres…)"),
        "secondaires" => tr!("images secondaires (aperçus, cartes de profondeur)"),
        "apres" => tr!("données cachées après l'image"),
        _ => k,
    }
    .to_string()
}

impl App {
    /// Fichiers visés par « Supprimer les infos » : l'image ouverte, ou tous les onglets image si le lot est coché.
    pub(super) fn ouvrir_infos(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        if t.kind != Kind::Image {
            self.toasts.info(tr!("Ouvrez d'abord une image."));
            return;
        }
        let paths: Vec<PathBuf> = if self.batch && self.table { self.same_kind().into_iter().map(|i| self.tabs[i].path.clone()).collect() } else { vec![t.path.clone()] };
        let items = paths.into_iter().map(|p| (p.clone(), std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| meta::analyse(&b)))).collect();
        self.infos = Some(InfosDlg { items, remplacer: false, resultats: None });
    }

    pub(super) fn dialogue_dossier(&mut self) {
        if let Some(d) = winx::folder_dialog() {
            self.ouvrir_lot(d);
        }
    }

    pub(super) fn ouvrir_lot(&mut self, dir: PathBuf) {
        let dir = PathBuf::from(dir.to_string_lossy().replace('/', "\\"));
        let mut d = LotDlg { dir, recursif: false, liste: lot::Liste::default(), formats: Vec::new(), choix: 0, run: None, cible: None, bilan: None };
        d.relister();
        self.lot = Some(d);
    }

    /// Réglage de test (mode discret seulement) : ouvre une fenêtre au démarrage.
    pub(super) fn modale_de_test(&mut self) {
        let Ok(m) = std::env::var("LECTEUR_MODALE") else { return };
        if !crate::discret() || self.modale_test || (m.starts_with("infos") && self.tabs.is_empty()) {
            return;
        }
        self.modale_test = true;
        // bandeau d'installation du socle (captures) : maj-dispo, maj-cours, maj-echec
        if m.starts_with("maj-") {
            use socle::update::{Erreur, Etape, Etat};
            let r = socle::update::Release { version: "9.9.9".into(), tag: "v9.9.9".into(), url: String::new(), page: "https://github.com/Desarrh/viewer/releases".into(), notes: String::new(), sha256: String::new() };
            let etat = match m.as_str() {
                "maj-cours" => Etat::EnCours { etape: Etape::Telechargement, part: 0.4 },
                "maj-echec" => Etat::Echec(Erreur::Connexion),
                _ => Etat::Repos,
            };
            self.maj.montrer(Some(r), etat, true);
            return;
        }
        if m.starts_with("infos") {
            self.ouvrir_infos();
            if m == "infos-lance" {
                self.lancer_infos();
            }
        } else if let Some(r) = m.strip_prefix("dossier-lance:").or_else(|| m.strip_prefix("dossier:")) {
            self.ouvrir_lot(PathBuf::from(r));
            if m.starts_with("dossier-lance:")
                && let Some(d) = self.lot.as_mut() {
                    d.recursif = true;
                    d.relister();
                    self.lancer_lot();
                }
        }
    }

    fn lancer_infos(&mut self) {
        let Some(d) = self.infos.as_mut() else { return };
        let remplacer = d.remplacer;
        let r = d.items.iter().filter(|(_, f)| f.as_ref().is_ok_and(|f| !f.is_empty())).map(|(p, _)| (p.clone(), meta::clean_file(p, remplacer, &backup_original))).collect();
        d.resultats = Some(r);
    }

    fn lancer_lot(&mut self) {
        let Some(d) = self.lot.as_mut() else { return };
        let Some(&(t, _)) = d.formats.get(d.choix) else { return };
        let sortie = lot::dossier_sortie(&d.dir, t);
        // la sortie ne doit pas être reparcourue si elle tombe dans le dossier source
        let liste = lot::lister(&d.dir, d.recursif, Some(&sortie));
        let av = Arc::new(lot::Avancement::default());
        d.run = Some(av.clone());
        d.cible = Some(t);
        lot::demarrer(liste, t, sortie, self.opts.clone(), av, self.wake.clone());
    }

    pub(super) fn draw_dialogues(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let warn = if p.dark { Color32::from_rgb(0xFF, 0x8A, 0x7A) } else { Color32::from_rgb(0xB0, 0x2A, 0x1E) };
        // ---- Supprimer les infos
        if let Some(mut d) = self.infos.take() {
            let (mut lancer, mut explorer) = (false, None::<PathBuf>);
            let peut = d.items.iter().any(|(_, f)| f.as_ref().is_ok_and(|f| !f.is_empty()));
            let m = socle::ui::modal(ctx, "infos", &p, 580.0, 70.0, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(tr!("Supprimer les infos cachées")).size(20.0).family(FontFamily::Name("bold".into())).color(p.text));
                match &d.resultats {
                    None => {
                        ui.label(RichText::new(tr!("Voici ce que contiennent les images et ce qui sera retiré :")).color(p.muted));
                        egui::ScrollArea::vertical().max_height(330.0).auto_shrink([true, true]).show(ui, |ui| {
                            for (path, f) in d.items.iter().take(30) {
                                ui.add_space(4.0);
                                ui.label(RichText::new(nom(path)).strong().color(p.text));
                                match f {
                                    Err(e) => {
                                        ui.label(RichText::new(format!("⚠ {e}")).color(p.muted));
                                    }
                                    Ok(f) if f.is_empty() => {
                                        ui.label(RichText::new(tr!("Aucune info cachée : rien à supprimer.")).color(p.muted));
                                    }
                                    Ok(f) => {
                                        if let Some(g) = &f.gps {
                                            // la position est ce qui compte le plus : bien visible
                                            ui.label(RichText::new(tr!("⚠ Position GPS : {g}", g = g)).strong().size(15.0).color(warn));
                                        }
                                        for (cle, v) in [(tr!("Appareil"), &f.camera), (tr!("Date"), &f.date), (tr!("Logiciel"), &f.software), (tr!("Auteur, propriétaire"), &f.author)] {
                                            if let Some(v) = v {
                                                ui.label(RichText::new(format!("{cle} : {v}")).color(p.text));
                                            }
                                        }
                                        if !f.other.is_empty() {
                                            ui.label(RichText::new(f.other.iter().map(|k| autre(k)).collect::<Vec<_>>().join(" · ")).color(p.text));
                                        }
                                    }
                                }
                            }
                            if d.items.len() > 30 {
                                ui.label(RichText::new(tr!("… et {n} autres", n = d.items.len() - 30)).color(p.muted));
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(tr!("Les pixels ne sont pas recompressés. L'orientation et le profil de couleur sont conservés. JPEG, PNG et WebP seulement.")).size(12.5).color(p.muted));
                        ui.checkbox(&mut d.remplacer, tr!("Remplacer l'original (une sauvegarde est gardée 30 jours)"));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let b = egui::Button::new(RichText::new(if d.remplacer { tr!("Supprimer les infos et remplacer") } else { tr!("Supprimer les infos (copie à côté)") }).color(p.on_accent).strong()).fill(p.accent);
                            if ui.add_enabled(peut, b).clicked() {
                                lancer = true;
                            }
                        });
                    }
                    Some(res) => {
                        for (path, r) in res.iter().take(30) {
                            match r {
                                Ok(done) => match &done.out {
                                    Some(o) if o == path => ui.label(RichText::new(format!("✓ {}", tr!("{f} : infos supprimées (original remplacé)", f = nom(path)))).color(p.text)),
                                    Some(o) => {
                                        explorer.get_or_insert(o.clone());
                                        ui.label(RichText::new(format!("✓ {}", tr!("{f} : infos supprimées → {o}", f = nom(path), o = nom(o)))).color(p.text))
                                    }
                                    None => ui.label(RichText::new(tr!("{f} : rien à supprimer", f = nom(path))).color(p.muted)),
                                },
                                Err(e) => ui.label(RichText::new(tr!("{a} : {b}", a = nom(path), b = e)).color(warn)),
                            };
                        }
                        ui.add_space(6.0);
                        if let Some(o) = &explorer
                            && ui.button(tr!("Afficher dans l'Explorateur")).clicked() {
                                let _ = std::process::Command::new("explorer").arg(format!("/select,{}", o.display())).spawn();
                            }
                    }
                }
                if ui.button(if d.resultats.is_some() { tr!("Fermer") } else { tr!("Abandonner") }).clicked() {
                    d.items.clear();
                }
            });
            if lancer {
                self.infos = Some(d);
                self.lancer_infos();
            } else if !m.close && !d.items.is_empty() {
                self.infos = Some(d);
            }
        }
        // ---- Convertir un dossier
        if let Some(mut d) = self.lot.take() {
            if let Some(av) = &d.run
                && d.bilan.is_none() {
                    if let Some(b) = av.bilan.lock().ok().and_then(|mut g| g.take()) {
                        d.bilan = Some(b);
                    } else {
                        ctx.request_repaint_after(std::time::Duration::from_millis(120));
                    }
                }
            let (mut lancer, mut fermer, mut relister) = (false, false, false);
            let m = socle::ui::modal(ctx, "lot", &p, 600.0, 70.0, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(tr!("Convertir un dossier")).size(20.0).family(FontFamily::Name("bold".into())).color(p.text));
                ui.label(RichText::new(d.dir.to_string_lossy()).size(12.5).color(p.muted));
                if let Some(b) = &d.bilan {
                    let n = b.convertis;
                    ui.add_space(4.0);
                    ui.label(RichText::new(if b.annule { tr!("Annulé : {n} fichier converti|Annulé : {n} fichiers convertis", n = n) } else { tr!("Terminé : {n} fichier converti|Terminé : {n} fichiers convertis", n = n) }).size(16.0).strong().color(p.text));
                    if b.ignores > 0 {
                        ui.label(RichText::new(tr!("{n} fichier ignoré (autre type)|{n} fichiers ignorés (autres types)", n = b.ignores)).color(p.muted));
                    }
                    if !b.echecs.is_empty() {
                        ui.label(RichText::new(tr!("{n} échec|{n} échecs", n = b.echecs.len())).strong().color(warn));
                        egui::ScrollArea::vertical().max_height(220.0).auto_shrink([true, true]).show(ui, |ui| {
                            for (path, e) in b.echecs.iter().take(200) {
                                let rel = path.strip_prefix(&d.dir).unwrap_or(path);
                                ui.label(RichText::new(tr!("{a} : {b}", a = rel.display(), b = e)).size(12.5).color(warn));
                            }
                        });
                    }
                    ui.label(RichText::new(tr!("Sortie : {d}", d = b.racine.display())).size(12.5).color(p.muted));
                    ui.horizontal(|ui| {
                        if b.racine.is_dir() && ui.button(tr!("Afficher le dossier")).clicked() {
                            let _ = std::process::Command::new("explorer").arg(&b.racine).spawn();
                        }
                        if ui.button(tr!("Fermer")).clicked() {
                            fermer = true;
                        }
                    });
                } else if let Some(av) = &d.run {
                    let (fait, total) = (av.fait.load(Ordering::Relaxed), av.total.load(Ordering::Relaxed));
                    let f = if total == 0 { 0.0 } else { fait as f32 / total as f32 };
                    ui.add(egui::ProgressBar::new(f).fill(p.accent).text(format!("{fait} / {total}")));
                    ui.label(RichText::new(tr!("Un fichier en cours (une vidéo peut être longue) ne s'interrompt qu'une fois terminé.")).size(12.5).color(p.muted));
                    if ui.button(tr!("Annuler la conversion")).clicked() {
                        av.annuler.store(true, Ordering::Relaxed);
                    }
                } else if d.formats.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr!("Rien à convertir dans ce dossier.")).color(p.muted));
                    if ui.checkbox(&mut d.recursif, tr!("Inclure les sous-dossiers")).changed() {
                        relister = true;
                    }
                    if ui.button(tr!("Fermer")).clicked() {
                        fermer = true;
                    }
                } else {
                    ui.label(RichText::new(tr!("{n} fichier reconnu|{n} fichiers reconnus", n = d.liste.fichiers.len())).color(p.text));
                    if ui.checkbox(&mut d.recursif, tr!("Inclure les sous-dossiers (la structure est conservée)")).changed() {
                        relister = true;
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(tr!("Convertir vers :")).color(p.muted));
                    ui.horizontal_wrapped(|ui| {
                        for (i, (t, n)) in d.formats.iter().enumerate() {
                            ui.selectable_value(&mut d.choix, i, format!("{} · {n}", t.label()));
                        }
                    });
                    if let Some((t, n)) = d.formats.get(d.choix) {
                        ui.label(RichText::new(tr!("{n} fichier sera converti|{n} fichiers seront convertis", n = *n)).color(p.text));
                        ui.label(RichText::new(tr!("Sortie : {d}", d = lot::dossier_sortie(&d.dir, *t).display())).size(12.5).color(p.muted));
                    }
                    ui.label(RichText::new(tr!("Les originaux ne sont pas touchés et rien n'est écrasé.")).size(12.5).color(p.muted));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let b = egui::Button::new(RichText::new(tr!("Convertir")).color(p.on_accent).strong()).fill(p.accent);
                        if ui.add(b).clicked() {
                            lancer = true;
                        }
                        if ui.button(tr!("Abandonner")).clicked() {
                            fermer = true;
                        }
                    });
                }
            });
            let en_cours = d.run.is_some() && d.bilan.is_none();
            if relister {
                d.relister();
            }
            // Échap ou clic à côté ne ferme pas une conversion en cours : elle s'annule par son bouton
            if fermer || (m.close && !en_cours) {
                // fin
            } else {
                self.lot = Some(d);
                if lancer {
                    self.lancer_lot();
                }
            }
        }
    }
}

impl LotDlg {
    fn relister(&mut self) {
        self.liste = lot::lister(&self.dir, self.recursif, None);
        self.formats = lot::formats(&self.liste);
        self.choix = 0;
    }
}
