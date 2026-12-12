// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Petites fonctions Windows : droits administrateur, Corbeille, explorateur,
//! outils système lancés sans fenêtre.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::*;

pub const NO_WINDOW: u32 = 0x0800_0000; // CREATE_NO_WINDOW

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Dossier de données : %LOCALAPPDATA%\BoiteAOutils (historique, sauvegardes .reg).
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let d = base.join(app_dir_name());
    // En mode élevé, le chemin dérive d'une variable d'environnement modifiable par l'utilisateur :
    // jamais de création avec les droits administrateur (seulement sous jeton utilisateur).
    if is_elevated() {
        let dir = d.clone();
        let _ = crate::user_context::as_standard_user(move || std::fs::create_dir_all(dir));
    } else {
        let _ = std::fs::create_dir_all(&d);
    }
    d
}

/// State that may authorize elevated replay/execution never lives in LOCALAPPDATA.
/// Limited mode keeps its own user state; elevated mode uses a new private store.
pub fn operation_data_dir() -> Result<PathBuf, String> {
    if !is_elevated() {
        return Ok(data_dir());
    }
    static ROOT: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    let result = ROOT
        .get_or_init(|| {
            use windows_sys::Win32::System::Com::CoTaskMemFree;
            let mut p = std::ptr::null_mut();
            if unsafe {
                SHGetKnownFolderPath(&FOLDERID_ProgramData, 0, std::ptr::null_mut(), &mut p)
            } != 0
                || p.is_null()
            {
                return Err(crate::install_security::PERMISSIONS_FAILED.into());
            }
            let mut n = 0;
            while unsafe { *p.add(n) } != 0 {
                n += 1;
            }
            let base = PathBuf::from(String::from_utf16_lossy(unsafe {
                std::slice::from_raw_parts(p, n)
            }));
            unsafe {
                CoTaskMemFree(p.cast());
            }
            let sid = crate::user_context::current_user_sid()
                .map_err(|_| crate::install_security::PERMISSIONS_FAILED.to_string())?;
            let name = if cfg!(feature = "test-hooks") && std::env::var_os("BAO_TEST").is_some() {
                "BoiteAOutilsTest-Privileged"
            } else {
                "BoiteAOutils-Privileged"
            };
            let dir = base.join(name).join(sid);
            crate::install_security::prepare_private(&dir)?;
            Ok(dir)
        })
        .clone()?;
    if !crate::install_security::trusted(&result) {
        return Err(crate::install_security::UNSAFE_DIRECTORY.into());
    }
    Ok(result)
}

/// Dossier des données de WebView2 (cache et stockage de l'interface), sous-dossier `name`.
///
/// Il doit appartenir à l'identité sous laquelle WebView2 fait tourner son navigateur,
/// sinon Edge affiche « ne peut pas lire ni écrire dans son répertoire de données » :
/// - mode limité : le navigateur a le jeton de l'utilisateur → %LOCALAPPDATA%\BoiteAOutils ;
/// - administrateur sans jeton scindé (UAC désactivé, compte Administrateur intégré) :
///   le navigateur garde les droits administrateur → magasin privé protégé ;
/// - administrateur via l'invite UAC (jeton scindé) : WebView2 relance son navigateur sans
///   les droits, sous l'utilisateur du bureau (intégrité moyenne) ; le magasin privé lui est
///   fermé → dossier local de cet utilisateur. Rien n'y est créé ni lu avec les droits
///   administrateur : seul le navigateur dé-élevé y écrit, et le magasin privé reste fermé.
pub fn webview_data_dir(name: &str) -> Result<PathBuf, String> {
    let elevated = is_elevated();
    webview_data_dir_for(name, elevated, elevated && split_token())
}

/// Choix du dossier selon l'élévation et la présence d'un jeton scindé (testable sur la CI,
/// dont les serveurs n'ont pas de jeton scindé).
pub fn webview_data_dir_for(name: &str, elevated: bool, split: bool) -> Result<PathBuf, String> {
    if !elevated {
        return Ok(data_dir().join(name));
    }
    if !split {
        return operation_data_dir().map(|d| d.join(name));
    }
    let local = session_user_sid()
        .and_then(|sid| profile_dir(&sid))
        .map(|p| p.join("AppData").join("Local"))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .filter(|p| p.is_absolute())
        .ok_or_else(|| crate::install_security::PERMISSIONS_FAILED.to_string())?;
    // distinct du mode limité : deux fenêtres (élevée et limitée) ne partagent pas un navigateur
    Ok(local.join(app_dir_name()).join(format!("{name}-Admin")))
}

fn app_dir_name() -> &'static str {
    if cfg!(feature = "test-hooks") && std::env::var_os("BAO_TEST").is_some() {
        "BoiteAOutilsTest"
    } else {
        "BoiteAOutils"
    }
}

/// Vrai si le processus est élevé par l'invite UAC (jeton lié non élevé disponible).
fn split_token() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevationType, TokenElevationTypeFull, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let mut kind: i32 = 0;
    let mut len = 0;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevationType,
            (&mut kind as *mut i32).cast(),
            std::mem::size_of::<i32>() as u32,
            &mut len,
        )
    };
    unsafe {
        CloseHandle(token);
    }
    ok != 0 && kind == TokenElevationTypeFull
}

/// SID de l'utilisateur ouvert sur le bureau de cette session. Il diffère du compte élevé
/// quand un utilisateur standard saisit les identifiants d'un administrateur, ou avec la
/// « Protection administrateur » de Windows 11 (compte administrateur distinct).
pub fn session_user_sid() -> Option<String> {
    use windows_sys::Win32::Security::{LookupAccountNameW, SID_NAME_USE};
    use windows_sys::Win32::System::RemoteDesktop::{
        WTSDomainName, WTSFreeMemory, WTSQuerySessionInformationW, WTSUserName,
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_INFO_CLASS,
    };
    fn query(class: WTS_INFO_CLASS) -> Option<String> {
        let mut buf = std::ptr::null_mut();
        let mut bytes = 0;
        if unsafe {
            WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, class, &mut buf, &mut bytes)
        } == 0
            || buf.is_null()
        {
            return None;
        }
        let units = (bytes as usize / 2).min(1024);
        let slice = unsafe { std::slice::from_raw_parts(buf, units) };
        let text = String::from_utf16_lossy(&slice[..slice.iter().position(|c| *c == 0).unwrap_or(units)]);
        unsafe { WTSFreeMemory(buf.cast()) };
        Some(text)
    }
    let user = query(WTSUserName).filter(|u| !u.is_empty())?;
    let domain = query(WTSDomainName).unwrap_or_default();
    let account = w(&if domain.is_empty() { user } else { format!("{domain}\\{user}") });
    let (mut sid_len, mut dom_len, mut kind): (u32, u32, SID_NAME_USE) = (0, 0, 0);
    unsafe {
        LookupAccountNameW(std::ptr::null(), account.as_ptr(), std::ptr::null_mut(), &mut sid_len, std::ptr::null_mut(), &mut dom_len, &mut kind);
    }
    if sid_len == 0 || sid_len > 256 || dom_len > 1024 {
        return None;
    }
    let mut sid = vec![0u8; sid_len as usize];
    let mut dom = vec![0u16; dom_len.max(1) as usize];
    if unsafe {
        LookupAccountNameW(std::ptr::null(), account.as_ptr(), sid.as_mut_ptr().cast(), &mut sid_len, dom.as_mut_ptr(), &mut dom_len, &mut kind)
    } == 0
    {
        return None;
    }
    unsafe { crate::user_context::sid_text(sid.as_mut_ptr().cast()) }.ok()
}

/// Dossier de profil d'un compte, lu dans HKLM (non modifiable par l'utilisateur ;
/// une valeur REG_EXPAND_SZ y est développée par RegGetValueW).
fn profile_dir(sid: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    if !sid.starts_with("S-1-") || !sid.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'S') {
        return None;
    }
    let key = w(&format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{sid}"));
    let value = w("ProfileImagePath");
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    if unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size)
    } != 0
    {
        return None;
    }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    path.is_absolute().then_some(path)
}

/// Lecteur de Windows, sans barre oblique (« C: » le plus souvent).
pub fn system_drive() -> String {
    std::env::var("SystemDrive")
        .ok()
        .filter(|d| d.len() == 2)
        .unwrap_or_else(|| "C:".into())
}

/// Chemin complet d'un outil de System32 : jamais résolu par le PATH ni par le
/// dossier courant (un exécutable déposé à côté ne peut pas se faire passer pour lui).
pub fn system_tool(name: &str) -> PathBuf {
    let mut buf = vec![0u16; 32768];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    // Never search PATH or use caller-controlled SystemRoot after an API failure.
    if n == 0 || n >= buf.len() {
        return PathBuf::from(r"\\?\invalid-system-directory").join(name);
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..n])).join(name)
}

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Relance l'application en administrateur (invite UAC). Faux si refusé.
pub fn relaunch_elevated() -> bool {
    relaunch_elevated_with("--eleve")
}

/// Relance l'exécutable en administrateur avec ces arguments. Faux si refusé.
pub fn relaunch_elevated_with(args: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = w("runas");
    let file = w(&exe.to_string_lossy());
    let params = w(args);
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = 1; // SW_SHOWNORMAL
        ShellExecuteExW(&mut info) != 0
    }
}

/// Envoie des fichiers ou dossiers à la Corbeille (récupérables).
/// Renvoie le nombre d'éléments qui n'ont pas pu y aller.
pub fn recycle(paths: &[PathBuf]) -> usize {
    let mut failed = 0;
    // par paquets : une liste trop longue est refusée par l'API
    for chunk in paths.chunks(200) {
        let mut from: Vec<u16> = Vec::new();
        for p in chunk {
            from.extend(p.to_string_lossy().encode_utf16());
            from.push(0);
        }
        from.push(0);
        unsafe {
            let mut op: SHFILEOPSTRUCTW = std::mem::zeroed();
            op.wFunc = FO_DELETE;
            op.pFrom = from.as_ptr();
            op.fFlags = (FOF_ALLOWUNDO
                | FOF_NOCONFIRMATION
                | FOF_SILENT
                | FOF_NOERRORUI
                | FOF_WANTNUKEWARNING) as u16;
            if SHFileOperationW(&mut op) != 0 || op.fAnyOperationsAborted != 0 {
                failed += chunk.iter().filter(|p| p.exists()).count();
            }
        }
    }
    failed
}

/// Taille et nombre d'éléments de la Corbeille (tous les lecteurs).
pub fn recycle_bin_info() -> (u64, u64) {
    unsafe {
        let mut q: SHQUERYRBINFO = std::mem::zeroed();
        q.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
        if SHQueryRecycleBinW(std::ptr::null(), &mut q) == 0 {
            (q.i64Size.max(0) as u64, q.i64NumItems.max(0) as u64)
        } else {
            (0, 0)
        }
    }
}

pub fn empty_recycle_bin() -> bool {
    unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        ) == 0
    }
}

/// Affiche un fichier ou un dossier dans l'explorateur.
pub fn reveal(path: &Path) {
    let explorer = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
        .join("explorer.exe");
    let mut command = std::process::Command::new(explorer);
    if path.is_dir() {
        command.arg(path);
    } else {
        command.arg(format!("/select,{}", path.display()));
    }
    let _ = command.spawn();
}

/// Ouvre une page des Paramètres de Windows ou un outil (ms-settings:…, mdsched…).
pub fn shell_open(target: &str) {
    let verb = w("open");
    let t = w(target);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            t.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

/// Mémoire physique totale et disponible (octets).
pub fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::*;
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            (m.ullTotalPhys, m.ullAvailPhys)
        } else {
            (0, 0)
        }
    }
}

/// Lecteurs fixes : (lettre, total, libre).
pub fn drives() -> Vec<(String, u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i as u8) as char);
        let wr = w(&root);
        unsafe {
            if GetDriveTypeW(wr.as_ptr()) != 3 {
                continue; // DRIVE_FIXED uniquement
            }
            let (mut free, mut total, mut _all) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(wr.as_ptr(), &mut free, &mut total, &mut _all) != 0 {
                out.push((root, total, free));
            }
        }
    }
    out
}

/// Date et heure locales : « 2026-12-03 14:05 ».
pub fn local_stamp() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

pub fn uptime_secs() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() / 1000 }
}

/// Ouvre un fichier ou un lien avec le programme par défaut, sans les droits
/// administrateur (l'Explorateur déjà ouvert de l'utilisateur s'en charge).
/// Ouvre une adresse https dans le navigateur de l'utilisateur. En processus élevé, jamais par
/// ShellExecute (associations HKCU modifiables par l'utilisateur → programme lancé en administrateur) :
/// délégué à l'Explorateur de la session, sans droits. Refuse tout ce qui n'est pas une URL https simple.
pub fn open_url(url: &str) -> bool {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"') {
        return false;
    }
    if is_elevated() {
        open_as_user(url);
    } else {
        shell_open(url);
    }
    true
}

pub fn open_as_user(target: &str) {
    let explorer = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("explorer.exe");
    let _ = std::process::Command::new(explorer)
        .raw_arg(format!("\"{target}\""))
        .spawn();
}

/// Redémarre le pilote graphique comme Win+Ctrl+Maj+B (écran noir une seconde).
pub fn restart_gpu_driver() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let keys = [VK_LWIN, VK_LCONTROL, VK_LSHIFT, 0x42 /* B */];
    let input = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let mut seq: Vec<INPUT> = keys.iter().map(|k| input(*k, false)).collect();
    seq.extend(keys.iter().rev().map(|k| input(*k, true)));
    unsafe {
        SendInput(
            seq.len() as u32,
            seq.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
}

/// Lance un programme avec des arguments, sans les droits administrateur
/// (jeton d'utilisateur standard), même depuis une instance élevée.
pub fn open_as_user_args(exe: &str, args: &str) {
    if !is_elevated() {
        let _ = std::process::Command::new(exe).raw_arg(args).spawn();
        return;
    }
    let _ = std::process::Command::new(system_tool("runas.exe"))
        .raw_arg(format!(
            "/trustlevel:0x20000 \"\\\"{exe}\\\" {}\"",
            args.replace('"', "\\\"")
        ))
        .creation_flags(NO_WINDOW)
        .spawn();
}
