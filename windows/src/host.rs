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
