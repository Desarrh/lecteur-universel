//! PDF via Windows.Data.Pdf (WinRT, intégré à Windows : 0 Mo embarqué).
//! Un thread dédié garde le document ouvert et rend les pages à la demande.

use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::core::{HSTRING, Interface};

pub enum Msg {
    Opened { pages: u32, sizes: Vec<(f32, f32)> },
    Page { index: u32, width: u32, img: image::RgbaImage },
    Error(String),
    /// Demande abandonnée (trop ancienne) : l'app pourra la refaire
    Dropped { index: u32, width: u32 },
}

pub struct PdfWorker {
    pub req: Sender<(u32, u32)>,
    pub rx: Receiver<Msg>,
}

pub fn open(path: &str, wake: std::sync::Arc<dyn Fn() + Send + Sync>) -> PdfWorker {
    let (req_tx, req_rx) = channel::<(u32, u32)>();
    let (tx, rx) = channel();
    let path = path.to_string();
    std::thread::spawn(move || {
        crate::media::init_thread();
        let doc = match load(&path) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(Msg::Error(socle::tr!("PDF illisible : {e}", e = e)));
                wake();
                return;
            }
        };
        let pages = doc.PageCount().unwrap_or(0);
        let sizes = (0..pages)
            .map(|i| doc.GetPage(i).and_then(|p| p.Size()).map(|s| (s.Width, s.Height)).unwrap_or((612.0, 792.0)))
            .collect();
        let _ = tx.send(Msg::Opened { pages, sizes });
        wake();
        // Au plus les 8 demandes les plus récentes, la plus récente d'abord (défilement rapide :
        // les pages déjà quittées ne sont pas rendues). Les autres sont rendues à l'app.
        let mut queue: Vec<(u32, u32)> = Vec::new();
        loop {
            if queue.is_empty() {
                match req_rx.recv() {
                    Ok(r) => queue.push(r),
                    Err(_) => break,
                }
            }
            while let Ok(r) = req_rx.try_recv() {
                queue.push(r);
            }
            if queue.len() > 8 {
                for (index, width) in queue.drain(..queue.len() - 8) {
                    let _ = tx.send(Msg::Dropped { index, width });
                }
            }
            let Some((index, width)) = queue.pop() else { continue };
            match render(&doc, index, width) {
                Ok(img) => {
                    let _ = tx.send(Msg::Page { index, width, img });
                }
                Err(e) => {
                    let _ = tx.send(Msg::Error(socle::tr!("page {p} : {e}", p = index + 1, e = e)));
                }
            }
            wake();
        }
    });
    PdfWorker { req: req_tx, rx }
}

fn load(path: &str) -> windows::core::Result<PdfDocument> {
    // WinRT exige un chemin absolu avec des « \ ».
    let abs = std::path::absolute(path).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_else(|_| path.replace('/', "\\"));
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(abs))?.join()?;
    PdfDocument::LoadFromFileAsync(&file)?.join()
}

pub fn render(doc: &PdfDocument, index: u32, width: u32) -> Result<image::RgbaImage, String> {
    let r = || -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(index)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let opts = PdfPageRenderOptions::new()?;
        opts.SetDestinationWidth(width)?;
        page.RenderWithOptionsToStreamAsync(&stream, &opts)?.join()?;
        let size = stream.Size()? as u32;
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        let op = reader.LoadAsync(size)?;
        op.cast::<windows_future::IAsyncOperation<u32>>()?.join()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(buf)
    };
    let bytes = r().map_err(|e| e.message().to_string())?;
    image::load_from_memory(&bytes).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

/// Texte de chaque page (lopdf : Windows.Data.Pdf ne donne que des images).
/// Les PDF scannés (images seules) renvoient des pages vides.
pub fn page_texts(path: &str) -> Result<Vec<String>, String> {
    let doc = lopdf::Document::load(path).map_err(|e| socle::tr!("texte illisible : {e}", e = e))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    Ok(pages
        .iter()
        .map(|n| {
            let t = doc.extract_text(&[*n]).unwrap_or_default();
            // lopdf met souvent un retour à la ligne par fragment : on recolle les lignes.
            t.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
        })
        .collect())
}

/// Exporte toutes les pages en PNG (dossier à côté du PDF).
pub fn export_pngs(path: &str, out_dir: &std::path::Path, width: u32, progress: &dyn Fn(f32)) -> Result<usize, String> {
    let doc = load(path).map_err(|e| e.message().to_string())?;
    let n = doc.PageCount().map_err(|e| e.message().to_string())?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    for i in 0..n {
        let img = render(&doc, i, width)?;
        img.save(out_dir.join(format!("page-{:03}.png", i + 1))).map_err(|e| e.to_string())?;
        progress((i + 1) as f32 / n as f32);
    }
    Ok(n as usize)
}
