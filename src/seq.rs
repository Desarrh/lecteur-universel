//! Captures de la bande-annonce (`--features capture`, absent de l'exe distribué) :
//! `LECTEUR_SEQ=dossier` écrit chaque image rendue différente de la précédente (`NNNN.png`) avec
//! son horodatage (`seq.json`), pendant que `LECTEUR_EVENTS` rejoue son scénario. Temps réel.
//! `LECTEUR_SEQ_DEBUT` / `LECTEUR_SEQ_MS` : début et fin, en ms depuis le lancement.
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

pub struct Seq {
    dir: String,
    debut: u64,
    fin: u64,
    avant: Vec<u32>,
    tx: Option<mpsc::SyncSender<(usize, u32, u32, Vec<u32>)>>,
    fils: Vec<std::thread::JoinHandle<()>>,
    images: Vec<serde_json::Value>,
    faits: Vec<serde_json::Value>,
    taille: (u32, u32),
    dernier: Option<Instant>,
    pire_ecart: u128,
    ecart_travail: u128,
}

impl Seq {
    pub fn from_env() -> Option<Seq> {
        let dir = std::env::var("LECTEUR_SEQ").ok()?;
        let _ = std::fs::create_dir_all(&dir);
        let ms = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        // l'encodage PNG ne retarde pas le rendu : deux threads d'écriture
        let (tx, rx) = mpsc::sync_channel::<(usize, u32, u32, Vec<u32>)>(256);
        let rx = Arc::new(Mutex::new(rx));
        let fils = (0..2)
            .map(|_| {
                let (rx, dir) = (rx.clone(), dir.clone());
                std::thread::spawn(move || {
                    loop {
                        let Ok((i, w, h, px)) = ({ rx.lock().unwrap().recv() }) else { break };
                        let rgba: Vec<u8> = px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
                        let _ = image::save_buffer(format!("{dir}/{i:04}.png"), &rgba, w, h, image::ColorType::Rgba8);
                    }
                })
            })
            .collect();
        Some(Seq { dir, debut: ms("LECTEUR_SEQ_DEBUT", 0), fin: ms("LECTEUR_SEQ_MS", 6000), avant: Vec::new(), tx: Some(tx), fils, images: Vec::new(), faits: Vec::new(), taille: (0, 0), dernier: None, pire_ecart: 0, ecart_travail: 0 })
    }

    /// Un événement du scénario vient d'être posé (`pos` en points).
    pub fn note(&mut self, ms: u64, cmd: &str, pos: egui::Pos2, ppp: f32) {
        let t = ms.saturating_sub(self.debut);
        let at = [(pos.x * ppp).round(), (pos.y * ppp).round()];
        let mut m = cmd.split_whitespace();
        match m.next() {
            Some("move") => self.faits.push(serde_json::json!({"t": t, "type": "move", "to": at})),
            Some("down") => self.faits.push(serde_json::json!({"t": t, "type": "click", "at": at})),
            Some(k @ ("key" | "ctrl" | "shift")) => {
                let touche = m.next().unwrap_or_default();
                let label = match k {
                    "ctrl" => format!("Ctrl+{touche}"),
                    "shift" => format!("Shift+{touche}"),
                    _ => touche.to_string(),
                };
                self.faits.push(serde_json::json!({"t": t, "type": "key", "label": label}));
            }
            Some("text") => self.faits.push(serde_json::json!({"t": t, "type": "text", "char": cmd["text ".len()..]})),
            _ => {}
        }
    }

    /// L'image vient d'être rendue (`ms` : instant du début de cette image). Vrai à la fin.
    pub fn image(&mut self, buf: &[u32], w: u32, h: u32, ms: u64, travail: bool) -> bool {
        if ms < self.debut {
            return false;
        }
        if let Some(d) = self.dernier.replace(Instant::now()) {
            self.pire_ecart = self.pire_ecart.max(d.elapsed().as_millis());
            if travail {
                self.ecart_travail = self.ecart_travail.max(d.elapsed().as_millis());
            }
        }
        if buf != &self.avant[..] {
            self.avant.clear();
            self.avant.extend_from_slice(buf);
            self.taille = (w, h);
            if let Some(tx) = &self.tx {
                let _ = tx.send((self.images.len(), w, h, buf.to_vec()));
            }
            let t = if self.images.is_empty() { 0 } else { ms - self.debut };
            self.images.push(serde_json::json!({"t": t, "f": format!("{:04}.png", self.images.len())}));
        }
        ms >= self.fin
    }

    /// Fin : attend les écritures, puis `seq.json`.
    pub fn finir(&mut self, etat: &str) {
        self.tx = None;
        for f in self.fils.drain(..) {
            let _ = f.join();
        }
        let j = serde_json::json!({"size": [self.taille.0, self.taille.1], "frames": self.images, "events": self.faits, "pire_ecart_ms": self.pire_ecart as u64, "pire_ecart_travail_ms": self.ecart_travail as u64, "etat": etat});
        let _ = std::fs::write(format!("{}/seq.json", self.dir), serde_json::to_string_pretty(&j).unwrap_or_default());
    }
}
