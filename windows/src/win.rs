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
    let base = known_folder(&FOLDERID_LocalAppData)
        .unwrap_or_else(|| PathBuf::from(r"\\?\invalid-local-appdata"));
    let d = base.join(app_dir_name());
    // En mode élevé, ce dossier appartient à l'utilisateur et reste modifiable par lui :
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

/// Où tourne le navigateur de WebView2, donc qui doit pouvoir écrire son dossier de données.
pub enum WebViewBrowser {
    /// Mode limité : le navigateur a le jeton de l'utilisateur.
    Limited,
    /// Hôte élevé et Explorateur élevé (UAC désactivé, compte Administrateur intégré) :
    /// le navigateur garde les droits administrateur.
    Elevated,
    /// Hôte élevé par l'invite UAC : WebView2 lance son navigateur avec le jeton de
    /// l'Explorateur (utilisateur du bureau, sans droits). Dossier local de cet utilisateur.
    Deelevated(PathBuf),
}

/// Dossier des données de WebView2 (cache et stockage de l'interface), sous-dossier `name`.
///
/// Il doit appartenir à l'identité sous laquelle WebView2 fait tourner son navigateur, sinon
/// Edge affiche « ne peut pas lire ni écrire dans son répertoire de données ». Mesuré sur un
/// serveur Windows avec UAC actif : hôte élevé (jeton scindé) → navigateur lancé avec le jeton
/// de l'Explorateur de la session. Le magasin privé (SYSTEM + Administrateurs) n'est donc
/// utilisable que si l'Explorateur est lui-même élevé.
pub fn webview_data_dir(name: &str) -> Result<PathBuf, String> {
    let browser = webview_browser()?;
    let dir = webview_data_dir_for(name, &browser)?;
    if let WebViewBrowser::Deelevated(_) = browser {
        // créé sous le jeton de l'Explorateur, jamais avec les droits administrateur
        let token = shell_token().ok_or_else(|| crate::install_security::PERMISSIONS_FAILED.to_string())?;
        prepare_user_dir(&dir, |op| as_token(token.0, op))?;
    }
    Ok(dir)
}

pub fn webview_browser() -> Result<WebViewBrowser, String> {
    if !is_elevated() {
        return Ok(WebViewBrowser::Limited);
    }
    match shell_token() {
        Some(t) if token_elevated(t.0) == Some(false) => shell_local_appdata(t.0)
            .map(WebViewBrowser::Deelevated)
            .ok_or_else(|| crate::install_security::PERMISSIONS_FAILED.to_string()),
        // Explorateur élevé, ou absent (autre shell, session sans bureau) : repli sûr,
        // le magasin privé protégé
        _ => Ok(WebViewBrowser::Elevated),
    }
}

/// Choix du dossier (testable sur la CI, où l'Explorateur est élevé).
pub fn webview_data_dir_for(name: &str, browser: &WebViewBrowser) -> Result<PathBuf, String> {
    match browser {
        WebViewBrowser::Limited => Ok(data_dir().join(name)),
        WebViewBrowser::Elevated => operation_data_dir().map(|d| d.join(name)),
        // distinct du mode limité : deux fenêtres (élevée et limitée) ne partagent pas un navigateur
        WebViewBrowser::Deelevated(local) if local.is_absolute() => {
            Ok(local.join(app_dir_name()).join(format!("{name}-Admin")))
        }
        WebViewBrowser::Deelevated(_) => Err(crate::install_security::PERMISSIONS_FAILED.into()),
    }
}

/// Crée `dir` sous l'identité fournie (`run_as`), puis vérifie qu'aucun élément du chemin
/// n'est un point d'analyse (jonction, lien) : WebView2 n'a ensuite plus rien à créer depuis
/// le processus élevé, et une jonction déposée par l'utilisateur est refusée.
pub fn prepare_user_dir(
    dir: &Path,
    run_as: impl FnOnce(&mut dyn FnMut() -> std::io::Result<()>) -> std::io::Result<std::io::Result<()>>,
) -> Result<(), String> {
    let target = dir.to_path_buf();
    let mut create = || std::fs::create_dir_all(&target);
    run_as(&mut create)
        .and_then(|r| r)
        .map_err(|_| crate::install_security::PERMISSIONS_FAILED.to_string())?;
    // depuis le dossier de l'application (…\BoiteAOutils) jusqu'au dossier WebView2
    for p in [dir, dir.parent().unwrap_or(dir)] {
        use std::os::windows::fs::MetadataExt;
        let m = std::fs::symlink_metadata(p).map_err(|_| crate::install_security::UNSAFE_DIRECTORY.to_string())?;
        if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
            return Err(crate::install_security::UNSAFE_DIRECTORY.into());
        }
    }
    Ok(())
}

fn app_dir_name() -> &'static str {
    if cfg!(feature = "test-hooks") && std::env::var_os("BAO_TEST").is_some() {
        "BoiteAOutilsTest"
    } else {
        "BoiteAOutils"
    }
}

/// Jeton (lecture, emprunt) d'un processus, fermé automatiquement.
pub struct Token(pub windows_sys::Win32::Foundation::HANDLE);
impl Drop for Token {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Jeton de l'Explorateur de la session (celui que WebView2 donne à son navigateur).
pub fn shell_token() -> Option<Token> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_IMPERSONATE, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let hwnd = unsafe { GetShellWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut token = std::ptr::null_mut();
    let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_DUPLICATE, &mut token) };
    unsafe { CloseHandle(process) };
    (ok != 0 && !token.is_null()).then_some(Token(token))
}

/// Vrai si le jeton est élevé (Administrateurs actif), faux s'il est filtré ou standard.
pub fn token_elevated(token: windows_sys::Win32::Foundation::HANDLE) -> Option<bool> {
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION};
    let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut len = 0;
    let ok = unsafe {
        GetTokenInformation(token, TokenElevation, (&mut e as *mut TOKEN_ELEVATION).cast(), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len)
    };
    (ok != 0).then_some(e.TokenIsElevated != 0)
}

/// %LOCALAPPDATA% de l'utilisateur du jeton (suit un dossier déplacé, comptes de domaine ou Entra).
pub fn shell_local_appdata(token: windows_sys::Win32::Foundation::HANDLE) -> Option<PathBuf> {
    known_folder_for(&FOLDERID_LocalAppData, token)
}

/// Dossier connu de Windows pour le processus courant, lu par l'API et jamais par une variable
/// d'environnement (HKCU\Environment, environnement hérité avant une élévation).
/// Attention : seuls Windows, System32, Program Files et ProgramData sont fiables. Les dossiers
/// du compte (LocalAppData, RoamingAppData, Profile…) suivent HKCU\…\User Shell Folders,
/// que l'utilisateur peut modifier : ils restent des dossiers de l'utilisateur (jamais un endroit
/// où le processus élevé écrit ou exécute en confiance).
pub fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    known_folder_for(id, std::ptr::null_mut())
}

fn known_folder_for(id: &windows_sys::core::GUID, token: windows_sys::Win32::Foundation::HANDLE) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    let mut p = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, 0, token, &mut p) };
    if hr != 0 || p.is_null() {
        return None;
    }
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    let path = PathBuf::from(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) }));
    unsafe { CoTaskMemFree(p.cast()) };
    path.is_absolute().then_some(path)
}

/// Exécute `op` en empruntant l'identité du jeton (moins privilégié que le processus).
pub fn as_token(
    token: windows_sys::Win32::Foundation::HANDLE,
    op: &mut dyn FnMut() -> std::io::Result<()>,
) -> std::io::Result<std::io::Result<()>> {
    use windows_sys::Win32::Security::{ImpersonateLoggedOnUser, RevertToSelf};
    if unsafe { ImpersonateLoggedOnUser(token) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    struct Revert;
    impl Drop for Revert {
        fn drop(&mut self) {
            if unsafe { RevertToSelf() } == 0 {
                std::process::abort();
            }
        }
    }
    let _revert = Revert;
    Ok(op())
}

/// Lecteur de Windows, sans barre oblique (« C: » le plus souvent), tiré du dossier de Windows.
pub fn system_drive() -> String {
    let w = windows_dir().to_string_lossy().into_owned();
    match w.as_bytes() {
        [l, b':', ..] if l.is_ascii_alphabetic() => w[..2].to_string(),
        _ => "C:".into(),
    }
}

/// Dossier de Windows (C:\Windows) par GetSystemWindowsDirectoryW, comme `system_tool` :
/// jamais %SystemRoot% ni %windir%, modifiables par l'utilisateur.
pub fn windows_dir() -> PathBuf {
    let mut buf = vec![0u16; 32768];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32)
    } as usize;
    if n == 0 || n >= buf.len() {
        return PathBuf::from(r"\\?\invalid-windows-directory");
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

/// Commande pour un programme lancé par ce processus. En mode élevé, l'enfant ne reçoit
/// **rien** de l'environnement de l'utilisateur (HKCU\Environment, variables posées avant la
/// relance en administrateur) : `$env:SystemRoot`, `%TEMP%`, PATH… viendraient sinon de lui
/// (reg.exe, powercfg, suppressions récursives des scripts…). Environnement reconstruit par
/// `elevated_env` à partir de l'API Windows. Seul point de création de processus (garde statique).
pub fn command(exe: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut c = std::process::Command::new(exe);
    if is_elevated() {
        c.env_clear().envs(elevated_env().iter().map(|(k, v)| (k.as_str(), v.as_os_str())));
    }
    c
}

/// Dossier temporaire de l'utilisateur (LocalAppData\Temp, dossier du compte : modifiable par lui).
pub fn user_temp() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData).map(|d| d.join("Temp"))
}

/// Environnement minimal des enfants du processus élevé (calculé une fois). Windows, System32,
/// Program Files et ProgramData sont fiables ; APPDATA, LOCALAPPDATA et USERPROFILE suivent
/// User Shell Folders (modifiables par l'utilisateur) et ne servent qu'aux outils qui en ont besoin.
pub fn elevated_env() -> &'static [(String, std::ffi::OsString)] {
    static ENV: std::sync::OnceLock<Vec<(String, std::ffi::OsString)>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| {
        let mut v: Vec<(String, std::ffi::OsString)> = Vec::new();
        let mut put = |k: &str, p: Option<PathBuf>| {
            if let Some(p) = p {
                v.push((k.to_string(), p.into_os_string()));
            }
        };
        let win = windows_dir();
        let sys = system_tool("");
        let sys = PathBuf::from(sys.to_string_lossy().trim_end_matches('\\'));
        put("SystemRoot", Some(win.clone()));
        put("windir", Some(win.clone()));
        put("SystemDrive", Some(PathBuf::from(system_drive())));
        put("ComSpec", Some(sys.join("cmd.exe")));
        let path = [sys.clone(), win.clone(), sys.join("Wbem"), sys.join(r"WindowsPowerShell\v1.0")]
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(";");
        put("PATH", Some(PathBuf::from(path)));
        put("PATHEXT", Some(PathBuf::from(".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC;.CPL")));
        put("PSModulePath", Some(sys.join(r"WindowsPowerShell\v1.0\Modules")));
        // dossier temporaire dans le dossier des opérations (magasin privé vérifié en mode élevé)
        let temp = operation_data_dir()
            .ok()
            .map(|d| d.join("Temp"))
            .filter(|t| std::fs::create_dir_all(t).is_ok())
            .unwrap_or_else(|| win.join("Temp"));
        put("TEMP", Some(temp.clone()));
        put("TMP", Some(temp));
        let program_files = known_folder(&FOLDERID_ProgramFiles);
        put("ProgramFiles", program_files.clone());
        put("ProgramW6432", program_files);
        put("ProgramFiles(x86)", known_folder(&FOLDERID_ProgramFilesX86));
        let common = known_folder(&FOLDERID_ProgramFilesCommon);
        put("CommonProgramFiles", common.clone());
        put("CommonProgramW6432", common);
        put("CommonProgramFiles(x86)", known_folder(&FOLDERID_ProgramFilesCommonX86));
        let program_data = known_folder(&FOLDERID_ProgramData);
        put("ProgramData", program_data.clone());
        put("ALLUSERSPROFILE", program_data);
        put("PUBLIC", known_folder(&FOLDERID_Public));
        // dossiers du compte (winget en a besoin) ; même compte que ce processus
        put("APPDATA", known_folder(&FOLDERID_RoamingAppData));
        put("LOCALAPPDATA", known_folder(&FOLDERID_LocalAppData));
        let profile = known_folder(&FOLDERID_Profile);
        if let Some(p) = profile.as_ref().map(|p| p.to_string_lossy().into_owned()) {
            if p.len() > 2 && p.as_bytes()[1] == b':' {
                put("HOMEDRIVE", Some(PathBuf::from(&p[..2])));
                put("HOMEPATH", Some(PathBuf::from(&p[2..])));
            }
        }
        put("USERPROFILE", profile);
        put("OS", Some(PathBuf::from("Windows_NT")));
        put("PROCESSOR_ARCHITECTURE", Some(PathBuf::from(if cfg!(target_arch = "aarch64") { "ARM64" } else { "AMD64" })));
        let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        put("NUMBER_OF_PROCESSORS", Some(PathBuf::from(cpus.to_string())));
        // noms affichés seulement (jamais un chemin)
        for k in ["USERNAME", "USERDOMAIN", "COMPUTERNAME"] {
            if let Some(val) = std::env::var_os(k).filter(|x| !x.to_string_lossy().contains(['\\', '/', ':', '%'])) {
                v.push((k.to_string(), val));
            }
        }
        v
    })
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
    let explorer = windows_dir().join("explorer.exe");
    let mut command = command(explorer);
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
    let explorer = windows_dir().join("explorer.exe");
    let _ = command(explorer)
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
        let _ = command(exe).raw_arg(args).spawn();
        return;
    }
    // runas.exe tourne élevé : environnement reconstruit (elevated_env), jamais celui de
    // l'utilisateur (PATH, SystemRoot de HKCU\Environment) ; seul TEMP/TMP devient le dossier
    // temporaire de l'utilisateur, où l'enfant sans droits peut écrire
    let mut runas = command(system_tool("runas.exe"));
    if let Some(t) = user_temp() {
        runas.env("TEMP", &t).env("TMP", &t);
    }
    let _ = runas
        .raw_arg(format!(
            "/trustlevel:0x20000 \"\\\"{exe}\\\" {}\"",
            args.replace('"', "\\\"")
        ))
        .creation_flags(NO_WINDOW)
        .spawn();
}
