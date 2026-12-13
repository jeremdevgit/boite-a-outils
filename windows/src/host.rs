// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Ce que la garde (guard.rs) demande à Windows : services, dossiers protégés, chemins réels, catégories de
//! nettoyage. Séparé pour que guard.rs reste une logique pure testable (tests/ameliorations a sa version factice).

use std::path::{Path, PathBuf};

/// Le service existe (clé Services du registre ; le nom validé ne contient ni `\` ni `/`).
pub fn service_exists(name: &str) -> bool {
    use windows_sys::Win32::System::Registry::*;
    let key = crate::win::w(&format!("SYSTEM\\CurrentControlSet\\Services\\{name}"));
    let mut h: HKEY = std::ptr::null_mut();
    let r = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, KEY_READ, &mut h) };
    if r == 0 {
        unsafe { RegCloseKey(h) };
        true
    } else {
        false
    }
}

/// Dossiers qu'aucune action de fichiers ne doit toucher, même par erreur.
pub fn is_protected_path(p: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::*;
    let s = p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string();
    if s.len() <= 3 {
        return true; // racine d'un lecteur
    }
    // dossiers lus par l'API : %SystemRoot%, %ProgramFiles%… sont modifiables par l'utilisateur
    let low = |p: Option<PathBuf>| p.map(|p| p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string()).unwrap_or_default();
    let win = low(Some(crate::win::windows_dir()));
    let exact = [win.clone(), low(crate::win::known_folder(&FOLDERID_ProgramFiles)), low(crate::win::known_folder(&FOLDERID_ProgramFilesX86)), low(crate::win::known_folder(&FOLDERID_ProgramData)), low(crate::win::known_folder(&FOLDERID_Profile)), low(crate::win::known_folder(&FOLDERID_RoamingAppData)), low(crate::win::known_folder(&FOLDERID_LocalAppData)), low(crate::win::known_folder(&FOLDERID_UserProfiles)), format!("{}\\users", crate::win::system_drive().to_lowercase())];
    if exact.iter().any(|e| !e.is_empty() && *e == s) {
        return true;
    }
    !win.is_empty() && (s.starts_with(&format!("{win}\\system32")) || s.starts_with(&format!("{win}\\winsxs")) || s.starts_with(&format!("{win}\\syswow64")))
}

/// Le chemin existe et désigne exactement lui-même : ni jonction, ni lien symbolique, ni nom court 8.3,
/// ni lecteur réseau (la forme canonique serait différente).
pub fn path_is_direct(p: &Path) -> bool {
    let Ok(c) = std::fs::canonicalize(p) else { return false };
    let c = c.to_string_lossy().to_string();
    let c = c.strip_prefix(r"\\?\").unwrap_or(&c);
    if c.starts_with("UNC\\") {
        return false;
    }
    c.trim_end_matches('\\').to_lowercase() == p.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

/// Dossiers Démarrage de l'utilisateur et communs.
pub fn startup_dirs() -> Vec<String> {
    use windows_sys::Win32::UI::Shell::*;
    [FOLDERID_Startup, FOLDERID_CommonStartup].iter().filter_map(crate::win::known_folder).map(|p| p.to_string_lossy().to_string()).collect()
}

/// (identifiant, libellé) des catégories de nettoyage.
pub fn clean_cats() -> Vec<(&'static str, &'static str)> {
    crate::clean::CATS.iter().map(|c| (c.id, c.label)).collect()
}

pub fn system_drive() -> String {
    crate::win::system_drive()
}

/// Nom affiché d'un programme installé, lu dans le registre par l'hôte (jamais fourni par la page).
pub fn uninstall_name(key: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::*;
    let (root, sub) = if let Some(r) = key.strip_prefix("HKEY_LOCAL_MACHINE\\") {
        (HKEY_LOCAL_MACHINE, r)
    } else if let Some(r) = key.strip_prefix("HKEY_CURRENT_USER\\") {
        (HKEY_CURRENT_USER, r)
    } else {
        return None;
    };
    let (k, n) = (crate::win::w(sub), crate::win::w("DisplayName"));
    let mut buf = [0u16; 260];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut size) };
    if r != 0 {
        return None;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..len])).filter(|s| !s.is_empty())
}

/// Identifiants winget qui ont une mise à jour (pour la confirmation de « tout mettre à jour »).
pub fn winget_pending() -> Result<Vec<String>, String> {
    let v = crate::winget::upgrades()?;
    Ok(v["items"].as_array().map(|a| a.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect()).unwrap_or_default())
}

/// Script d'annulation d'une entrée de l'Historique et, s'il y a lieu, sa cible lue dans le Journal de l'hôte.
pub fn journal_entry(id: u64) -> Option<(String, Option<String>)> {
    let e = crate::journal::load().into_iter().find(|e| e.id == id)?;
    let target = ["name", "guid", "key"].iter().find_map(|k| e.undo_args[k].as_str().map(String::from));
    Some((e.undo_script, target))
}

/// Dossier ouvert sans partage de suppression ni de renommage : tant qu'il est tenu, il ne peut plus être
/// remplacé par une jonction.
pub struct Pin(windows_sys::Win32::Foundation::HANDLE);
impl Drop for Pin {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

fn pin_dir(dir: &Path) -> Result<Pin, String> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let w = crate::win::w(&dir.to_string_lossy());
    // FILE_FLAG_OPEN_REPARSE_POINT : ouvre le point d'analyse lui-même au lieu de le suivre
    let h = unsafe { CreateFileW(w.as_ptr(), FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut()) };
    if h as isize == -1 || h.is_null() {
        return Err("dossier parent inaccessible".into());
    }
    let pin = Pin(h);
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h, &mut info) } == 0 || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("jonction ou lien refusé dans le chemin".into());
    }
    Ok(pin)
}

/// Revalide chaque chemin APRÈS la confirmation : ouvre et garde tous ses dossiers parents (de la racine du
/// lecteur au parent direct) puis recontrôle le chemin. À garder jusqu'à la fin de l'opération.
pub fn verify_and_pin(paths: &[PathBuf], include_self: bool) -> Result<Vec<Pin>, String> {
    let mut pins = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for p in paths {
        let s = p.to_string_lossy().to_string();
        if include_self {
            crate::guard::plain_path_syntax(&s)?;
        } else {
            crate::guard::safe_target(&s)?;
        }
        let mut chain: Vec<&Path> = p.ancestors().skip(usize::from(!include_self)).filter(|a| a.parent().is_some() || a.to_string_lossy().len() >= 3).collect();
        chain.reverse();
        for a in chain {
            let key = a.to_string_lossy().to_lowercase();
            if !seen.contains(&key) {
                pins.push(pin_dir(a)?);
                seen.push(key);
            }
        }
        if !path_is_direct(p) {
            return Err("chemin modifié depuis la confirmation : opération refusée".into());
        }
    }
    Ok(pins)
}
