//! Markdown mis en forme : `pulldown-cmark` découpe le texte en blocs, dessinés ici avec egui.
//! Les blocs sont analysés une fois (et de nouveau 150 ms après la dernière frappe), et seuls ceux
//! qui sont à l'écran sont dessinés : un fichier de plusieurs Mo reste fluide.
//! Les images distantes ne sont jamais chargées ; un lien ne s'ouvre qu'au clic (voir `App`).

use crate::theme::Palette;
use egui::{Align, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Sense, TextureHandle, TextureOptions, Ui, vec2};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};
use socle::tr;
use std::collections::HashMap;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Inl {
    Run { text: String, bold: bool, italic: bool, strike: bool, code: bool, link: Option<String> },
    Image { src: String, alt: String },
    Break,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Inl>),
    Para(Vec<Inl>),
    Code(String, String),
    Quote(Vec<Block>),
    List(Option<u64>, Vec<Item>),
    Table(Vec<Vec<Inl>>, Vec<Vec<Vec<Inl>>>),
    Rule,
}

#[derive(Clone, Default)]
struct St {
    bold: bool,
    italic: bool,
    strike: bool,
    link: Option<String>,
}

type It<'a> = Peekable<Parser<'a>>;

fn inlines(it: &mut It, st: &St, out: &mut Vec<Inl>) {
    while let Some(ev) = it.peek() {
        match ev {
            Event::Text(_) | Event::Code(_) | Event::SoftBreak | Event::HardBreak | Event::InlineHtml(_) | Event::FootnoteReference(_) | Event::InlineMath(_) => {
                let Some(ev) = it.next() else { return };
                let run = |text: String, code: bool| Inl::Run { text, bold: st.bold, italic: st.italic, strike: st.strike, code, link: st.link.clone() };
                match ev {
                    Event::Text(t) => out.push(run(t.into_string(), false)),
                    Event::Code(t) => out.push(run(t.into_string(), true)),
                    Event::InlineMath(t) => out.push(run(t.into_string(), true)),
                    Event::SoftBreak => out.push(run(" ".into(), false)),
                    Event::HardBreak => out.push(Inl::Break),
                    Event::InlineHtml(h) if h.trim_start_matches('<').starts_with("br") => out.push(Inl::Break),
                    Event::FootnoteReference(n) => out.push(run(format!("[{n}]"), false)),
                    _ => {}
                }
            }
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Superscript | Tag::Subscript) => {
                let Some(Event::Start(tag)) = it.next() else { return };
                let mut s = st.clone();
                match tag {
                    Tag::Emphasis => s.italic = true,
                    Tag::Strong => s.bold = true,
                    Tag::Strikethrough => s.strike = true,
                    Tag::Link { dest_url, .. } => s.link = Some(dest_url.into_string()),
                    _ => {}
                }
                inlines(it, &s, out);
                it.next(); // fin de la balise
            }
            Event::Start(Tag::Image { .. }) => {
                let Some(Event::Start(Tag::Image { dest_url, .. })) = it.next() else { return };
                let mut alt = Vec::new();
                inlines(it, &St::default(), &mut alt);
                it.next();
                let alt = alt.iter().filter_map(|i| if let Inl::Run { text, .. } = i { Some(text.as_str()) } else { None }).collect::<String>();
                out.push(Inl::Image { src: dest_url.into_string(), alt });
            }
            _ => return,
        }
    }
}

fn blocks(it: &mut It) -> Vec<Block> {
    let mut v = Vec::new();
    while let Some(ev) = it.peek() {
        match ev {
            Event::End(_) => break,
            Event::Rule => {
                it.next();
                v.push(Block::Rule);
            }
            Event::Start(tag) => {
                let tag = tag.clone();
                match tag {
                    Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. } | Tag::Superscript | Tag::Subscript => implicit_para(it, &mut v),
                    Tag::Paragraph => {
                        it.next();
                        let mut o = Vec::new();
                        inlines(it, &St::default(), &mut o);
                        it.next();
                        v.push(Block::Para(o));
                    }
                    Tag::Heading { level, .. } => {
                        it.next();
                        let mut o = Vec::new();
                        inlines(it, &St::default(), &mut o);
                        it.next();
                        let n = match level {
                            HeadingLevel::H1 => 1,
                            HeadingLevel::H2 => 2,
                            HeadingLevel::H3 => 3,
                            HeadingLevel::H4 => 4,
                            HeadingLevel::H5 => 5,
                            HeadingLevel::H6 => 6,
                        };
                        v.push(Block::Heading(n, o));
                    }
                    Tag::BlockQuote(_) => {
                        it.next();
                        let inner = blocks(it);
                        it.next();
                        v.push(Block::Quote(inner));
                    }
                    Tag::CodeBlock(kind) => {
                        it.next();
                        let lang = match kind {
                            pulldown_cmark::CodeBlockKind::Fenced(l) => l.split([' ', ',', '{']).next().unwrap_or("").to_string(),
                            _ => String::new(),
                        };
                        v.push(Block::Code(lang, text_until_end(it)));
                    }
                    Tag::HtmlBlock => {
                        it.next();
                        v.push(Block::Code(String::new(), text_until_end(it)));
                    }
                    Tag::List(first) => {
                        it.next();
                        let mut items = Vec::new();
                        while matches!(it.peek(), Some(Event::Start(Tag::Item))) {
                            it.next();
                            let task = if let Some(Event::TaskListMarker(b)) = it.peek() {
                                let b = *b;
                                it.next();
                                Some(b)
                            } else {
                                None
                            };
                            let inner = blocks(it);
                            it.next();
                            items.push(Item { task, blocks: inner });
                        }
                        it.next();
                        v.push(Block::List(first, items));
                    }
                    Tag::Table(_) => {
                        it.next();
                        let mut head = Vec::new();
                        let mut rows = Vec::new();
                        while let Some(ev) = it.peek() {
                            match ev {
                                Event::Start(Tag::TableHead) => {
                                    it.next();
                                    head = cells(it);
                                    it.next();
                                }
                                Event::Start(Tag::TableRow) => {
                                    it.next();
                                    rows.push(cells(it));
                                    it.next();
                                }
                                _ => break,
                            }
                        }
                        it.next();
                        v.push(Block::Table(head, rows));
                    }
                    _ => {
                        // notes de bas de page, métadonnées… : ignorées
                        it.next();
                        blocks(it);
                        it.next();
                    }
                }
            }
            Event::Text(_) | Event::Code(_) | Event::SoftBreak | Event::HardBreak | Event::InlineHtml(_) | Event::FootnoteReference(_) | Event::InlineMath(_) => implicit_para(it, &mut v),
            _ => {
                it.next();
            }
        }
    }
    v
}

/// Texte en ligne directement dans un bloc (éléments de liste « serrés »).
fn implicit_para(it: &mut It, v: &mut Vec<Block>) {
    let mut o = Vec::new();
    inlines(it, &St::default(), &mut o);
    if o.is_empty() {
        it.next(); // événement inattendu : on avance
    } else {
        v.push(Block::Para(o));
    }
}

fn text_until_end(it: &mut It) -> String {
    let mut s = String::new();
    for ev in it.by_ref() {
        match ev {
            Event::Text(t) | Event::Html(t) => s.push_str(&t),
            Event::End(_) => break,
            _ => {}
        }
    }
    s.trim_end_matches('\n').to_string()
}

fn cells(it: &mut It) -> Vec<Vec<Inl>> {
    let mut row = Vec::new();
    while matches!(it.peek(), Some(Event::Start(Tag::TableCell))) {
        it.next();
        let mut o = Vec::new();
        inlines(it, &St::default(), &mut o);
        it.next();
        row.push(o);
    }
    row
}

pub fn parse(text: &str) -> Vec<Block> {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES;
    let mut it = Parser::new_ext(text, opts).peekable();
    let mut all = Vec::new();
    while it.peek().is_some() {
        all.extend(blocks(&mut it));
        if it.peek().is_some() {
            it.next(); // fin orpheline
        }
    }
    all
}

// ---------------------------------------------------------------------------------------------
// Affichage

#[derive(Default)]
pub struct MdView {
    blocks: Vec<Block>,
    heights: Vec<f32>,
    width: f32,
    parsed: bool,
    /// Longueur du texte analysé et date de la dernière modification (reprise 150 ms après)
    len: usize,
    changed_at: Option<Instant>,
    pending: bool,
    textures: HashMap<PathBuf, Option<TextureHandle>>,
    /// Dossier du fichier : les images et les liens relatifs partent de là
    pub base: Option<PathBuf>,
    /// Lien cliqué à traiter par l'application
    pub link: Option<String>,
}

impl MdView {
    /// Le texte a changé : l'analyse est refaite après 150 ms de calme.
    pub fn touch(&mut self) {
        self.changed_at = Some(Instant::now());
        self.pending = true;
    }
    /// Le texte a changé sans passer par la frappe (remplacement, annulation, relecture).
    pub fn check_len(&mut self, len: usize) {
        if self.parsed && !self.pending && len != self.len {
            self.touch();
        }
    }
}

fn ink_of(p: &Palette) -> Color32 {
    if p.dark { p.text } else { Color32::from_rgb(0x1B, 0x24, 0x33) }
}

fn estimate(b: &Block, w: f32) -> f32 {
    let lines = |chars: usize, per: f32| ((chars as f32 * 7.5 / w.max(120.0)).ceil().max(1.0)) * per;
    let len = |o: &[Inl]| o.iter().map(|i| if let Inl::Run { text, .. } = i { text.chars().count() } else { 20 }).sum::<usize>();
    match b {
        Block::Heading(l, o) => lines(len(o) * 2, 34.0 - *l as f32 * 2.0),
        Block::Para(o) => lines(len(o), 21.0) + 8.0,
        Block::Code(_, s) => (s.lines().count().max(1) as f32) * 17.0 + 24.0,
        Block::Quote(v) => v.iter().map(|b| estimate(b, w - 20.0)).sum::<f32>(),
        Block::List(_, items) => items.iter().map(|i| i.blocks.iter().map(|b| estimate(b, w - 24.0)).sum::<f32>() + 4.0).sum(),
        Block::Table(_, rows) => (rows.len() + 1) as f32 * 30.0 + 10.0,
        Block::Rule => 14.0,
    }
}

struct Ctx<'a> {
    p: &'a Palette,
    ink: Color32,
    code_bg: Color32,
    base: Option<&'a Path>,
    textures: &'a mut HashMap<PathBuf, Option<TextureHandle>>,
    link: &'a mut Option<String>,
}

/// Dessine le texte Markdown (analyse mise en cache dans `view`).
pub fn show(ui: &mut Ui, view: &mut MdView, text: &str, p: &Palette) {
    let due = view.changed_at.is_none_or(|t| t.elapsed() >= Duration::from_millis(150));
    if !view.parsed || (view.pending && due) {
        view.blocks = parse(text);
        view.heights = vec![0.0; view.blocks.len()];
        view.parsed = true;
        view.pending = false;
        view.len = text.len();
    } else if view.pending {
        ui.ctx().request_repaint_after(Duration::from_millis(160));
    }
    let paper = if p.dark { Color32::from_rgb(0x1A, 0x2C, 0x49) } else { Color32::WHITE };
    let ink = ink_of(p);
    let code_bg = if p.dark { Color32::from_rgb(0x0D, 0x18, 0x2A) } else { Color32::from_rgb(0xF1, 0xEC, 0xE0) };
    let MdView { blocks, heights, width, textures, base, link, .. } = view;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            let w = (ui.available_width() - 24.0).clamp(220.0, 820.0);
            let m = if w < 520.0 { 16 } else { 40 };
            Frame::new().fill(paper).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(m, 28)).show(ui, |ui| {
                ui.set_width(w - 2.0 * m as f32);
                ui.with_layout(egui::Layout::top_down(Align::Min), |ui| {
                    let inner_w = ui.available_width();
                    if (*width - inner_w).abs() > 1.0 {
                        // fenêtre redimensionnée : les hauteurs mesurées ne valent plus
                        heights.iter_mut().for_each(|h| *h = 0.0);
                        *width = inner_w;
                    }
                    let clip = ui.clip_rect();
                    let mut cx = Ctx { p, ink, code_bg, base: base.as_deref(), textures, link };
                    for (i, b) in blocks.iter().enumerate() {
                        let top = ui.cursor().top();
                        let known = heights[i] > 0.0;
                        let h = if known { heights[i] } else { estimate(b, inner_w) };
                        if top + h < clip.top() - 300.0 || top > clip.bottom() + 300.0 {
                            ui.allocate_exact_size(vec2(inner_w, h), Sense::hover());
                            continue;
                        }
                        let r = ui.scope(|ui| block(ui, b, &mut cx, 0));
                        heights[i] = r.response.rect.height().max(1.0);
                    }
                });
            });
        });
        ui.add_space(20.0);
    });
}

fn rich(t: &str, size: f32, bold: bool, italic: bool, strike: bool, code: bool, color: Color32, code_bg: Color32) -> RichText {
    let mut r = RichText::new(t).size(if code { size * 0.92 } else { size }).color(color);
    if code {
        r = r.monospace().background_color(code_bg);
    } else if bold {
        r = r.family(FontFamily::Name("bold".into()));
    }
    if italic {
        r = r.italics();
    }
    if strike {
        r = r.strikethrough();
    }
    r
}

fn texture(ui: &Ui, cx: &mut Ctx, src: &str) -> Option<TextureHandle> {
    let path = local_path(cx.base?, src)?;
    if let Some(t) = cx.textures.get(&path) {
        return t.clone();
    }
    let tex = (|| {
        if std::fs::metadata(&path).ok()?.len() > 25 << 20 {
            return None;
        }
        let img = socle::images::decode(&path, &socle::Cancel::new()).ok()?;
        let m = img.width().max(img.height());
        let img = if m > 1800 {
            let k = 1800.0 / m as f32;
            image::imageops::resize(&img, ((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        Some(ui.ctx().load_texture(format!("md:{}", path.display()), ci, TextureOptions::LINEAR))
    })();
    cx.textures.insert(path, tex.clone());
    tex
}

/// Chemin local d'une image ou d'un lien relatif ; `None` pour une adresse web, `data:`, etc.
pub fn local_path(base: &Path, src: &str) -> Option<PathBuf> {
    let src = src.split(['#', '?']).next().unwrap_or("");
    let lower = src.to_ascii_lowercase();
    if src.is_empty() || lower.starts_with("http:") || lower.starts_with("https:") || lower.starts_with("data:") || lower.starts_with("//") || lower.starts_with("mailto:") {
        return None;
    }
    let src = lower.strip_prefix("file:///").map(|_| &src[8..]).unwrap_or(src);
    let dec = percent_decode(src);
    let p = Path::new(&dec);
    Some(if p.is_absolute() { p.to_path_buf() } else { base.join(p) })
}

/// Ce que fait un clic sur un lien.
#[derive(Debug, PartialEq)]
pub enum LinkAct {
    /// Adresse web ou courriel : le navigateur par défaut, seulement parce que l'utilisateur a cliqué
    Web(String),
    /// Fichier local lu par Viewer, à ouvrir dans un onglet
    File(PathBuf),
    Ignore,
}

pub fn link_action(base: Option<&Path>, url: &str) -> LinkAct {
    let low = url.trim().to_ascii_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("mailto:") {
        return LinkAct::Web(url.trim().to_string());
    }
    match base.and_then(|b| local_path(b, url)) {
        // jamais de renvoi à Windows : ce que Viewer ne lit pas (et les pages web) est ignoré
        Some(p) if p.is_file() && crate::kind::par_defaut(&p) => LinkAct::File(p),
        _ => LinkAct::Ignore,
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn inline_row(ui: &mut Ui, o: &[Inl], size: f32, bold: bool, wrap: bool, cx: &mut Ctx) {
    let add = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
        for i in o {
            match i {
                Inl::Run { text, bold: b, italic, strike, code, link } => {
                    let t = rich(text, size, *b || bold, *italic, *strike, *code, if link.is_some() { cx.p.accent } else { cx.ink }, cx.code_bg);
                    match link {
                        Some(url) => {
                            let r = ui.add(egui::Link::new(t)).on_hover_text(url.as_str());
                            if r.clicked() {
                                *cx.link = Some(url.clone());
                            }
                        }
                        None => {
                            ui.label(t);
                        }
                    }
                }
                Inl::Image { src, alt } => match texture(ui, cx, src) {
                    Some(t) => {
                        let s = t.size_vec2();
                        let k = (ui.available_width().max(60.0) / s.x).min(1.0);
                        ui.add(egui::Image::new(&t).fit_to_exact_size(s * k));
                    }
                    None => {
                        let remote = cx.base.is_none_or(|b| local_path(b, src).is_none());
                        let t = if remote { tr!("🖼 {alt} (image distante, non chargée)", alt = alt) } else { tr!("🖼 {alt} (image introuvable)", alt = alt) };
                        ui.label(RichText::new(t).italics().size(size * 0.9).color(cx.p.muted));
                    }
                },
                Inl::Break => ui.end_row(),
            }
        }
    };
    // dans un tableau, une cellule ne se coupe pas : la colonne prend la largeur du texte
    if wrap {
        ui.horizontal_wrapped(add);
    } else {
        ui.horizontal(add);
    }
}

fn block(ui: &mut Ui, b: &Block, cx: &mut Ctx, depth: usize) {
    match b {
        Block::Heading(l, o) => {
            let size = [28.0, 23.0, 19.0, 17.0, 15.5, 15.0][(*l as usize - 1).min(5)];
            ui.add_space(if *l <= 2 { 12.0 } else { 6.0 });
            inline_row(ui, o, size, true, true, cx);
            if *l <= 2 {
                ui.separator();
            }
        }
        Block::Para(o) => {
            inline_row(ui, o, 15.0, false, true, cx);
            ui.add_space(5.0);
        }
        Block::Code(lang, s) => {
            let bg = cx.code_bg;
            Frame::new().fill(bg).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let font = FontId::monospace(13.0);
                if !lang.is_empty() && s.len() < 20_000 {
                    let theme = egui_extras::syntax_highlighting::CodeTheme::from_style(ui.style());
                    let mut job = egui_extras::syntax_highlighting::highlight(ui.ctx(), ui.style(), &theme, s, lang);
                    let clair = socle::theme::couleur::luminance(bg) > 0.5;
                    job.sections.iter_mut().for_each(|x| {
                        x.format.font_id = font.clone();
                        if clair {
                            x.format.color = crate::editor::assombrir(x.format.color, bg);
                        }
                    });
                    ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                } else {
                    ui.add(egui::Label::new(RichText::new(s.as_str()).font(font).color(cx.ink)).wrap_mode(egui::TextWrapMode::Extend));
                }
            });
            ui.add_space(6.0);
        }
        Block::Quote(v) => {
            ui.indent(("md-q", depth), |ui| {
                for b in v {
                    block(ui, b, cx, depth + 1);
                }
            });
            ui.add_space(4.0);
        }
        Block::List(first, items) => {
            for (n, it) in items.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
                    let mark = match (it.task, first) {
                        (Some(true), _) => RichText::new("☑").size(15.0).color(cx.p.accent),
                        (Some(false), _) => RichText::new("☐").size(15.0).color(cx.p.muted),
                        (None, Some(s)) => RichText::new(format!("{}.", s + n as u64)).size(15.0).color(cx.ink),
                        (None, None) => RichText::new(if depth.is_multiple_of(2) { "•" } else { "◦" }).size(15.0).color(cx.ink),
                    };
                    ui.add_space(4.0 + depth.min(3) as f32 * 2.0);
                    ui.label(mark);
                    ui.vertical(|ui| {
                        for b in &it.blocks {
                            block(ui, b, cx, depth + 1);
                        }
                    });
                });
            }
            ui.add_space(4.0);
        }
        Block::Table(head, rows) => {
            let cols = rows.iter().map(|r| r.len()).chain([head.len()]).max().unwrap_or(1).max(1);
            egui::Grid::new(ui.next_auto_id()).striped(true).num_columns(cols).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                for (i, row) in std::iter::once(head).chain(rows.iter()).enumerate() {
                    for c in row {
                        inline_row(ui, c, 14.0, i == 0, false, cx);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
        }
        Block::Rule => {
            ui.separator();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(o: &[Inl]) -> String {
        o.iter()
            .map(|i| match i {
                Inl::Run { text, bold, italic, strike, code, link } => {
                    format!("{}{}{}{}{}{}", if *bold { "B" } else { "" }, if *italic { "I" } else { "" }, if *strike { "S" } else { "" }, if *code { "C" } else { "" }, link.as_deref().map(|l| format!("<{l}>")).unwrap_or_default(), text)
                }
                Inl::Image { src, alt } => format!("[img {src} {alt}]"),
                Inl::Break => "⏎".into(),
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn mise_en_forme() {
        let b = parse("# Titre *un*\n\nDu **gras**, ~~barré~~ et `code` avec [lien](https://x.fr).\n\n---\n");
        assert_eq!(b.len(), 3);
        assert!(matches!(&b[0], Block::Heading(1, _)));
        let Block::Para(p) = &b[1] else { panic!() };
        let s = runs(p);
        assert!(s.contains("B") && s.contains("Sbarré") && s.contains("Ccode") && s.contains("<https://x.fr>lien"), "{s}");
        assert_eq!(b[2], Block::Rule);
    }

    #[test]
    fn listes_et_cases() {
        let b = parse("- [x] fait\n- [ ] à faire\n  - sous-élément\n\n1. un\n2. deux\n");
        let Block::List(None, items) = &b[0] else { panic!("{b:?}") };
        assert_eq!(items[0].task, Some(true));
        assert_eq!(items[1].task, Some(false));
        assert!(items[1].blocks.iter().any(|x| matches!(x, Block::List(None, _))));
        assert!(matches!(&b[1], Block::List(Some(1), i) if i.len() == 2));
    }

    #[test]
    fn citation_code_tableau_image() {
        let b = parse("> cité\n\n```rust\nfn x() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![logo](img/a%20b.png)\n");
        assert!(matches!(&b[0], Block::Quote(v) if v.len() == 1));
        assert!(matches!(&b[1], Block::Code(l, s) if l == "rust" && s == "fn x() {}"));
        assert!(matches!(&b[2], Block::Table(h, r) if h.len() == 2 && r.len() == 1));
        assert!(matches!(&b[3], Block::Para(p) if matches!(&p[0], Inl::Image { src, alt } if src == "img/a%20b.png" && alt == "logo")));
    }

    #[test]
    fn liens_et_images_locaux_seulement() {
        let base = Path::new(r"C:\docs");
        assert_eq!(local_path(base, "img/a%20b.png"), Some(base.join("img/a b.png")));
        assert_eq!(local_path(base, "autre.md#titre"), Some(base.join("autre.md")));
        for web in ["http://x.fr/a.png", "https://x.fr/a.png", "HTTPS://x.fr", "data:image/png;base64,AA", "//cdn/x.png", "mailto:a@b.fr", ""] {
            assert_eq!(local_path(base, web), None, "{web}");
        }
    }

    #[test]
    fn clic_sur_un_lien() {
        let d = std::env::temp_dir().join(format!("viewer-liens-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("autre.md"), "x").unwrap();
        std::fs::write(d.join("page.html"), "x").unwrap();
        std::fs::write(d.join("prog.zip"), "x").unwrap();
        assert_eq!(link_action(Some(&d), "https://x.fr/a"), LinkAct::Web("https://x.fr/a".into()));
        assert_eq!(link_action(Some(&d), "mailto:a@b.fr"), LinkAct::Web("mailto:a@b.fr".into()));
        assert_eq!(link_action(Some(&d), "autre.md#titre"), LinkAct::File(d.join("autre.md")));
        for non in ["page.html", "prog.zip", "absent.md", "javascript:alert(1)", "file:///C:/Windows/notepad.exe", ""] {
            assert_eq!(link_action(Some(&d), non), LinkAct::Ignore, "{non}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn gros_fichier_reste_rapide() {
        let mut s = String::new();
        for i in 0..40_000 {
            s.push_str(&format!("## Section {i}\n\nUn paragraphe avec du **gras**, de l'*italique* et un [lien](https://x.fr/{i}).\n\n- point un\n- point deux\n\n"));
        }
        assert!(s.len() > 4_000_000);
        let t = Instant::now();
        let b = parse(&s);
        let d = t.elapsed();
        assert_eq!(b.len(), 120_000);
        assert!(d < Duration::from_secs(3), "{d:?}");
        eprintln!("analyse de {} Mo : {d:?}", s.len() / 1_000_000);
    }

    #[test]
    fn texte_hostile_sans_panique() {
        for s in ["", "[", "![", "| a |\n", "> > > > x", "- - - -", "```\nnon fermé", "<div>html</div>\n\ntexte", "[^1]: note\n\ntexte[^1]", "\u{0}\u{1}", "* * *\n"] {
            let _ = parse(s);
        }
    }
}
