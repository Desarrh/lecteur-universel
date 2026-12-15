//! Intégration Windows : boîte « Ouvrir », inscription dans « Ouvrir avec ».
//! (L'instance unique est dans le socle : `socle::instance`.)

use std::path::PathBuf;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::core::*;

/// Boîte de dialogue « Ouvrir » native (sélection multiple).
pub fn open_dialog() -> Vec<PathBuf> {
    let mut out = Vec::new();
    unsafe {
        let Ok(d): Result<IFileOpenDialog> = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) else { return out };
        let _ = d.SetOptions(FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST);
        let n1 = HSTRING::from(socle::tr!("Fichiers pris en charge"));
        let p1 = HSTRING::from(crate::kind::dialog_pattern());
        let n2 = HSTRING::from(socle::tr!("Tous les fichiers"));
        let p2 = HSTRING::from("*.*");
        let specs = [
            COMDLG_FILTERSPEC { pszName: PCWSTR(n1.as_ptr()), pszSpec: PCWSTR(p1.as_ptr()) },
            COMDLG_FILTERSPEC { pszName: PCWSTR(n2.as_ptr()), pszSpec: PCWSTR(p2.as_ptr()) },
        ];
        let _ = d.SetFileTypes(&specs);
        if d.Show(None).is_err() {
            return out;
        }
        if let Ok(items) = d.GetResults() {
            let n = items.GetCount().unwrap_or(0);
            for i in 0..n {
                if let Ok(it) = items.GetItemAt(i) {
                    if let Ok(p) = it.GetDisplayName(SIGDN_FILESYSPATH) {
                        out.push(PathBuf::from(p.to_string().unwrap_or_default()));
                        CoTaskMemFree(Some(p.0 as _));
                    }
                }
            }
        }
    }
    out
}

/// Boîte « Choisir un dossier » native.
pub fn folder_dialog() -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = d.SetOptions(FOS_PICKFOLDERS | FOS_PATHMUSTEXIST);
        d.Show(None).ok()?;
        let it = d.GetResult().ok()?;
        let p = it.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

fn set_str(root: HKEY, sub: &str, name: Option<&str>, val: &str) -> bool {
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyExW(root, &HSTRING::from(sub), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None).is_err() {
            return false;
        }
        let w: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
        let nm = name.map(HSTRING::from);
        let r = match &nm {
            Some(n) => RegSetValueExW(k, n, None, REG_SZ, Some(bytes)),
            None => RegSetValueExW(k, PCWSTR::null(), None, REG_SZ, Some(bytes)),
        };
        let _ = RegCloseKey(k);
        r.is_ok()
    }
}

/// Inscrit le lecteur dans « Ouvrir avec » (HKCU, sans droits admin).
pub fn register_open_with() -> std::result::Result<usize, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    let cmd = format!("\"{exe}\" \"%1\"");
    let progid = "LecteurUniversel.Fichier";
    let base = format!(r"Software\Classes\{progid}");
    // clé « Applications » au nom de l'exe (Viewer.exe, ou lecteur-universel.exe d'avant le renommage)
    let nom_exe = std::path::Path::new(&*exe).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| "Viewer.exe".into());
    let appli = format!(r"Software\Classes\Applications\{nom_exe}");
    let mut ok = set_str(HKEY_CURRENT_USER, &base, None, socle::tr!("Fichier (Viewer)"));
    ok &= set_str(HKEY_CURRENT_USER, &format!(r"{base}\shell\open\command"), None, &cmd);
    ok &= set_str(HKEY_CURRENT_USER, &appli, Some("FriendlyAppName"), "Viewer");
    ok &= set_str(HKEY_CURRENT_USER, &format!(r"{appli}\shell\open\command"), None, &cmd);
    let mut n = 0;
    for ext in crate::kind::all_exts() {
        let e = format!(".{ext}");
        set_str(HKEY_CURRENT_USER, &format!(r"Software\Classes\{e}\OpenWithProgids"), Some(progid), "");
        set_str(HKEY_CURRENT_USER, &format!(r"{appli}\SupportedTypes"), Some(&e), "");
        n += 1;
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    if ok { Ok(n) } else { Err(socle::tr!("écriture dans le registre refusée").into()) }
}

fn get_str(sub: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(sub), PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

/// Commande « Ouvrir avec » inscrite pour un ancien exe de ce lecteur (`lecteur-universel.exe`,
/// `Lecteur.exe`) rangé dans le même dossier que l'exe en cours : à réécrire vers ce dernier.
pub fn commande_a_renommer(cmd: &str, exe: &std::path::Path) -> bool {
    let cible = cmd.trim().trim_start_matches('"').split('"').next().unwrap_or("");
    let cible = std::path::Path::new(cible);
    let ancien = cible.file_name().is_some_and(|f| f.eq_ignore_ascii_case("lecteur-universel.exe") || f.eq_ignore_ascii_case("Lecteur.exe"));
    ancien && !cible.as_os_str().eq_ignore_ascii_case(exe.as_os_str()) && cible.parent().zip(exe.parent()).is_some_and(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

/// Renommage Lecteur universel → Viewer : les inscriptions « Ouvrir avec » déjà présentes qui
/// lancent l'ancien exe lancent maintenant celui-ci (mêmes clés ; rien n'est créé).
pub fn renommer_inscriptions() {
    let Ok(exe) = std::env::current_exe() else { return };
    let cmd = format!("\"{}\" \"%1\"", exe.display());
    for k in [r"Software\Classes\LecteurUniversel.Fichier\shell\open\command", r"Software\Classes\Applications\lecteur-universel.exe\shell\open\command"] {
        if get_str(k).is_some_and(|v| commande_a_renommer(&v, &exe)) {
            set_str(HKEY_CURRENT_USER, k, None, &cmd);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn commande_ancien_exe() {
        let exe = std::path::Path::new(r"C:\Dev\lecteur-universel\dist\Viewer.exe");
        assert!(super::commande_a_renommer(r#""C:\Dev\lecteur-universel\dist\lecteur-universel.exe" "%1""#, exe));
        assert!(!super::commande_a_renommer(r#""C:\Dev\lecteur-universel\dist\Viewer.exe" "%1""#, exe));
        assert!(!super::commande_a_renommer(r#""D:\Autre\lecteur-universel.exe" "%1""#, exe));
        assert!(!super::commande_a_renommer(r#""C:\Dev\lecteur-universel\dist\autre.exe" "%1""#, exe));
    }

    /// Renommage : profil factice aux anciens noms (réglages, points forts, cache des fonds)
    /// réuni dans « Viewer », anciens dossiers gardés en `.migre`.
    #[test]
    fn migration_vers_viewer() {
        use socle::paths::{Migration, migrer_dans};
        let r = std::env::temp_dir().join(format!("viewer-renommage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let (roaming, local) = (r.join("Roaming"), r.join("Local"));
        let ecrire = |p: std::path::PathBuf, c: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        };
        ecrire(roaming.join("lecteur-universel").join("settings.json"), "{\"langue\":\"fr\"}");
        ecrire(local.join("lecteur-universel").join("points-forts").join("a.json"), "[1]");
        ecrire(local.join("LecteurUniversel").join("fonds").join("b.qoi"), "fond");
        let racines = [roaming.clone(), local.clone()];
        assert_eq!(migrer_dans(&racines, "lecteur-universel", "Viewer"), Migration::Faite);
        assert_eq!(migrer_dans(&racines, "LecteurUniversel", "Viewer"), Migration::Faite);
        assert_eq!(std::fs::read_to_string(roaming.join("Viewer").join("settings.json")).unwrap(), "{\"langue\":\"fr\"}");
        assert_eq!(std::fs::read_to_string(local.join("Viewer").join("points-forts").join("a.json")).unwrap(), "[1]");
        assert_eq!(std::fs::read_to_string(local.join("Viewer").join("fonds").join("b.qoi")).unwrap(), "fond");
        for d in [roaming.join("lecteur-universel.migre"), local.join("lecteur-universel.migre"), local.join("LecteurUniversel.migre")] {
            assert!(d.is_dir(), "{}", d.display());
        }
        assert_eq!(migrer_dans(&racines, "lecteur-universel", "Viewer"), Migration::Rien);
        let _ = std::fs::remove_dir_all(&r);
    }
}
