use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::Registry::*;
fn unique() -> String {
    format!(
        "BaoSecurityFixture-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}
fn program_files() -> PathBuf {
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};
    let mut p = std::ptr::null_mut();
    assert_eq!(
        unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p) },
        0
    );
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    let root = PathBuf::from(String::from_utf16_lossy(unsafe {
        std::slice::from_raw_parts(p, n)
    }));
    unsafe { windows_sys::Win32::System::Com::CoTaskMemFree(p.cast()) };
    root
}
fn literal(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}
fn encoded(script: &str) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let n = ((part[0] as u32) << 16)
            | ((part.get(1).copied().unwrap_or(0) as u32) << 8)
            | part.get(2).copied().unwrap_or(0) as u32;
        out.push(CHARS[((n >> 18) & 63) as usize] as char);
        out.push(CHARS[((n >> 12) & 63) as usize] as char);
        out.push(if part.len() > 1 {
            CHARS[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if part.len() > 2 {
            CHARS[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
fn ps_standard(script: &str) -> String {
    let result = user_context::output(
        &win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"),
        &[
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encoded(script),
        ],
        &[],
        Duration::from_secs(30),
    )
    .unwrap();
    assert!(
        result.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8_lossy(&result.stdout).trim().to_string()
}
#[test]
fn restricted_primary_token_and_thread_cannot_modify_protected_state() {
    assert!(
        win::is_elevated(),
        "native fixtures require elevated CI runner"
    );
    let root = program_files().join(unique());
    install_security::prepare_private(&root).unwrap();
    let witness = root.join("private.txt");
    std::fs::write(&witness, b"unchanged").unwrap();
    let (admin, write, read) = user_context::as_standard_user(|| {
        (
            win::is_elevated(),
            std::fs::write(&witness, b"changed").is_ok(),
            std::fs::read(&witness).is_ok(),
        )
    })
    .unwrap();
    assert!(!admin);
    assert!(!write);
    assert!(!read);
    assert!(win::is_elevated());
    let result=ps_standard(&format!("$p=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent());$p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator);try{{[IO.File]::WriteAllText('{}','changed');'wrote'}}catch{{'denied'}}",literal(&witness)));
    assert_eq!(result.replace('\r', ""), "False\ndenied");
    assert_eq!(std::fs::read(&witness).unwrap(), b"unchanged");
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn cleanup_rejects_root_and_ancestor_junctions_and_preserves_controls() {
    let protected = program_files().join(unique());
    install_security::prepare(&protected).unwrap();
    let target = protected.join("outside");
    std::fs::create_dir(&target).unwrap();
    let witness = target.join("witness.txt");
    std::fs::write(&witness, b"keep").unwrap();
    let user = win::user_temp().expect("LocalAppData\\Temp").join(unique());
    std::fs::create_dir(&user).unwrap();
    let link = user.join("junction");
    let script=format!("$ErrorActionPreference='Stop';New-Item -ItemType Junction -Path '{}' -Target '{}'|Out-Null",literal(&link),literal(&target));
    let status =
        std::process::Command::new(win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encoded(&script),
            ])
            .status()
            .unwrap();
    assert!(status.success());
    assert_eq!(files::clear_dir(&link, 0).1, 0);
    assert!(witness.exists());
    let nested = target.join("nested");
    std::fs::create_dir(&nested).unwrap();
    std::fs::write(nested.join("kept.txt"), b"keep").unwrap();
    assert_eq!(files::clear_dir(&link.join("nested"), 0).1, 0);
    assert!(nested.join("kept.txt").exists());
    std::fs::remove_dir(&link).unwrap();
    std::fs::write(user.join("ordinary.tmp"), b"ordinary").unwrap();
    assert_eq!(files::clear_dir(&user, 0).1, 1);
    let system_cache = protected.join("system-cache");
    install_security::prepare(&system_cache).unwrap();
    std::fs::write(system_cache.join("ordinary.tmp"), b"ordinary").unwrap();
    assert_eq!(files::clear_dir(&system_cache, 0).1, 1);
    assert_eq!(std::fs::read(&witness).unwrap(), b"keep");
    std::fs::remove_dir_all(user).unwrap();
    std::fs::remove_dir_all(protected).unwrap();
}
#[test]
fn individual_cleanup_file_rejects_reparse_parent_and_deletes_user_file_safely() {
    let protected = program_files().join(unique());
    install_security::prepare(&protected).unwrap();
    let target = protected.join("witness.tmp");
    std::fs::write(&target, b"keep").unwrap();
    let user = win::user_temp().expect("LocalAppData\\Temp").join(unique());
    std::fs::create_dir(&user).unwrap();
    let link = user.join("junction");
    let script = format!(
        "$ErrorActionPreference='Stop';New-Item -ItemType Junction -Path '{}' -Target '{}'|Out-Null",
        literal(&link), literal(&protected)
    );
    let status = std::process::Command::new(win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded(&script)])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(files::remove_file(&link.join("witness.tmp")).is_none());
    assert_eq!(std::fs::read(&target).unwrap(), b"keep");
    let ordinary = user.join("ordinary.tmp");
    std::fs::write(&ordinary, b"remove").unwrap();
    assert_eq!(files::remove_file(&ordinary), Some(6));
    assert!(!ordinary.exists());
    std::fs::remove_dir(&link).unwrap();
    std::fs::remove_dir(user).unwrap();
    std::fs::remove_dir_all(protected).unwrap();
}
#[test]
fn trusted_journal_round_trip_and_unsigned_tool_rejected() {
    std::env::set_var("BAO_TEST", "1");
    let private = win::operation_data_dir().unwrap();
    assert!(install_security::trusted(&private));
    let id = journal::add(
        "fixture",
        "demo",
        "programs",
        serde_json::json!({"action":"list"}),
    );
    assert!(journal::load().iter().any(|e| e.id == id && !e.undone));
    journal::undo(id).unwrap();
    assert!(journal::load().iter().any(|e| e.id == id && e.undone));
    let dir = private.join("sysinternals");
    std::fs::create_dir_all(&dir).unwrap();
    let tool = dir.join("whois64.exe");
    std::fs::write(&tool, b"unsigned fixture").unwrap();
    assert!(ps::run(
        "sysint",
        &serde_json::json!({"action":"verify","files":["whois64.exe"]})
    )
    .is_err());
    assert!(!tool.exists());
    std::fs::copy(win::system_tool("cmd.exe"), &tool).unwrap();
    assert_eq!(
        ps::run(
            "sysint",
            &serde_json::json!({"action":"verify","files":["whois64.exe"]})
        )
        .unwrap()["ok"],
        true
    );
    std::fs::remove_file(tool).unwrap();
}
#[test]
fn hkcu_uninstaller_runs_without_administrative_authority() {
    let id = unique();
    // dossier temporaire du compte lu par l'API (pas %TEMP%), sous un nom généré par le test
    let folder = win::user_temp().expect("LocalAppData\\Temp").join(&id);
    std::fs::create_dir(&folder).unwrap();
    let marker = folder.join("token.txt");
    let sub = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{id}");
    let key = format!(r"HKEY_CURRENT_USER\{sub}");
    let mut h = std::ptr::null_mut();
    assert_eq!(
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                win::w(&sub).as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_ALL_ACCESS,
                std::ptr::null(),
                &mut h,
                std::ptr::null_mut(),
            )
        },
        0
    );
    struct Key {
        h: HKEY,
        path: String,
    }
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                RegCloseKey(self.h);
                RegDeleteTreeW(HKEY_CURRENT_USER, win::w(&self.path).as_ptr());
            }
        }
    }
    let guard = Key { h, path: sub };
    let script=format!("$p=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent());[IO.File]::WriteAllText('{}',[string]$p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))",literal(&marker));
    let command = format!(
        "\"{}\" -NoProfile -NonInteractive -EncodedCommand {}",
        win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe").display(),
        encoded(&script)
    );
    for (name, value) in [
        ("DisplayName", "Security regression fixture".to_string()),
        ("UninstallString", command),
    ] {
        let value = win::w(&value);
        assert_eq!(
            unsafe {
                RegSetValueExW(
                    guard.h,
                    win::w(name).as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            },
            0
        );
    }
    let result = ps::run(
        "programs",
        &serde_json::json!({"action":"uninstall","key":key}),
    )
    .unwrap();
    assert_eq!(result["ok"], true);
    assert!(result.get("undo").is_none());
    for _ in 0..100 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "False");
    drop(guard);
    std::fs::remove_dir_all(folder).unwrap();
}

// ── mise à jour automatique : installateur dans le magasin protégé, signature, pas de TOCTOU ──
mod update_store_tests {
    use super::*;
    use crate::update_core::{ERR_SIG_BAD, ERR_SIG_MISSING};
    use crate::update_store::{open_verified_with, ERR_LENGTH, ERR_UNTRUSTED};
    use base64::Engine;

    fn enc(s: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(s)
    }
    fn signed(data: &[u8]) -> (String, Vec<u8>) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let sig = minisign::sign(Some(&kp.pk), &kp.sk, std::io::Cursor::new(data), Some("timestamp:1\tversion:2.5.0"), Some("t")).unwrap();
        (enc(&kp.pk.to_box().unwrap().to_string()), enc(&sig.into_string()).into_bytes())
    }
    fn protected_exe(data: &[u8]) -> (PathBuf, PathBuf) {
        let root = program_files().join(unique());
        install_security::prepare_private(&root).unwrap();
        let exe = root.join("BoiteAOutils-Setup.exe");
        std::fs::write(&exe, data).unwrap();
        if !install_security::trusted(&exe) {
            install_security::seal_file(&exe).unwrap();
        }
        (root, exe)
    }

    #[test]
    fn signed_file_in_protected_store_is_held_against_replacement() {
        let data = b"installateur de test".to_vec();
        let (pk, sig) = signed(&data);
        let (root, exe) = protected_exe(&data);
        let held = open_verified_with(&exe, &sig, data.len() as u64, &pk, "2.5.0").unwrap();
        // pendant la fenêtre vérification -> lancement, rien ne peut écrire, supprimer ni renommer
        assert!(std::fs::OpenOptions::new().write(true).open(&exe).is_err());
        assert!(std::fs::OpenOptions::new().append(true).open(&exe).is_err());
        assert!(std::fs::remove_file(&exe).is_err());
        assert!(std::fs::rename(&exe, root.join("autre.exe")).is_err());
        assert!(std::fs::write(&exe, b"remplace").is_err());
        drop(held);
        assert_eq!(std::fs::read(&exe).unwrap(), data);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_missing_or_mismatched_signature_refused() {
        let data = b"installateur de test".to_vec();
        let (pk, sig) = signed(&data);
        let (_, other_sig) = signed(&data);
        let (root, exe) = protected_exe(&data);
        let len = data.len() as u64;
        assert_eq!(open_verified_with(&exe, &other_sig, len, &pk, "2.5.0").unwrap_err(), crate::update_core::ERR_SIG_BAD);
        assert_eq!(open_verified_with(&exe, b"", len, &pk, "2.5.0").unwrap_err(), ERR_SIG_MISSING);
        assert!(open_verified_with(&exe, b"n'importe quoi", len, &pk, "2.5.0").is_err());
        assert_eq!(open_verified_with(&exe, &sig, len + 1, &pk, "2.5.0").unwrap_err(), ERR_LENGTH);
        assert_eq!(open_verified_with(&exe, &sig, 0, &pk, "2.5.0").unwrap_err(), ERR_LENGTH);
        // fichier modifié après la signature
        std::fs::write(&exe, b"installateur modifie").unwrap();
        assert_eq!(open_verified_with(&exe, &sig, 20, &pk, "2.5.0").unwrap_err(), ERR_SIG_BAD);
        // la clé publique du dépôt ne valide pas une signature de test
        assert!(crate::update_store::open_verified(&exe, &sig, len, "2.5.0").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unprotected_folder_and_junction_refused_even_with_valid_signature() {
        let data = b"installateur de test".to_vec();
        let (pk, sig) = signed(&data);
        // dossier modifiable par tout le monde (comme un dossier de l'utilisateur), sous la racine connue de Windows
        let user = program_files().join(unique());
        std::fs::create_dir(&user).unwrap();
        assert!(std::process::Command::new(win::system_tool("icacls.exe"))
            .arg(&user)
            .args(["/grant", "*S-1-1-0:(OI)(CI)M", "/Q"])
            .status()
            .unwrap()
            .success());
        let exe = user.join("BoiteAOutils-Setup.exe");
        std::fs::write(&exe, &data).unwrap();
        assert_eq!(open_verified_with(&exe, &sig, data.len() as u64, &pk, "2.5.0").unwrap_err(), ERR_UNTRUSTED);
        // jonction vers un dossier protégé : le chemin passe par un point d'analyse
        let (root, real) = protected_exe(&data);
        let link = user.join("jonction");
        let script = format!("$ErrorActionPreference='Stop';New-Item -ItemType Junction -Path '{}' -Target '{}'|Out-Null", literal(&link), literal(&root));
        let status = std::process::Command::new(win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded(&script)])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(real.exists());
        assert_eq!(open_verified_with(&link.join("BoiteAOutils-Setup.exe"), &sig, data.len() as u64, &pk, "2.5.0").unwrap_err(), ERR_UNTRUSTED);
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(user).unwrap();
    }
}
/// Sous l'UAC (jeton scindé), WebView2 relance son navigateur sans les droits
/// administrateur (intégrité moyenne, Administrateurs en refus seul). Le dossier
/// de données de l'interface doit donc être inscriptible par ce jeton filtré, et
/// le magasin privé, lui, doit rester fermé à ce même jeton.
#[test]
fn webview_data_folder_is_writable_by_the_deelevated_browser_only_outside_the_private_store() {
    std::env::set_var("BAO_TEST", "1");
    let private = win::operation_data_dir().unwrap();
    // cause du signalement « ne peut pas lire ni écrire dans son répertoire de données » :
    // l'ancien emplacement (magasin privé) est refusé au jeton du navigateur dé-élevé
    let old = private.join("WebView2-App").join("EBWebView");
    let refused = user_context::as_standard_user(|| std::fs::create_dir_all(&old)).unwrap();
    assert_eq!(refused.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    assert!(install_security::trusted(&private));

    // UAC (jeton scindé) : dossier local de l'utilisateur de l'Explorateur, hors du magasin privé,
    // créé sous un jeton sans droits ; une jonction à sa place est refusée
    // dossier local donné par le jeton de l'Explorateur (pas par une variable d'environnement)
    let shell = win::shell_token().expect("Explorateur de la session");
    let local = win::shell_local_appdata(shell.0).expect("LocalAppData de l'Explorateur");
    let name = format!("WebView2-{}", unique());
    let browser = win::WebViewBrowser::Deelevated(local.clone());
    let dir = win::webview_data_dir_for(&name, &browser).unwrap();
    assert!(!dir.starts_with(&private), "{}", dir.display());
    assert!(dir.starts_with(&local));
    win::prepare_user_dir(&dir, |op| user_context::as_standard_user(op)).unwrap();
    let probe = dir.join("EBWebView").join("Local State");
    user_context::as_standard_user(|| {
        std::fs::create_dir_all(probe.parent().unwrap())?;
        std::fs::write(&probe, b"{}")?;
        std::fs::read(&probe)
    })
    .unwrap()
    .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let target = local.join(format!("cible-{}", unique()));
    std::fs::create_dir(&target).unwrap();
    let ps = win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe");
    assert!(std::process::Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null", literal(&dir), literal(&target)))
        .status()
        .unwrap()
        .success());
    assert!(win::prepare_user_dir(&dir, |op| user_context::as_standard_user(op)).is_err());
    std::fs::remove_dir(&dir).unwrap();
    std::fs::remove_dir(&target).unwrap();

    // Explorateur élevé (serveur de CI : compte Administrateur intégré, sans jeton scindé) :
    // le navigateur garde les droits, le dossier reste dans le magasin privé
    assert_eq!(win::token_elevated(shell.0), Some(true));
    assert_eq!(Some(local.as_os_str()), std::env::var_os("LOCALAPPDATA").as_deref());
    assert!(matches!(win::webview_browser().unwrap(), win::WebViewBrowser::Elevated));
    assert_eq!(win::webview_data_dir_for(&name, &win::WebViewBrowser::Elevated).unwrap(), private.join(&name));
    // mode limité : dossier de données de l'utilisateur, comme avant
    assert_eq!(win::webview_data_dir_for(&name, &win::WebViewBrowser::Limited).unwrap(), win::data_dir().join(&name));
}

#[test]
fn elevated_children_never_inherit_the_user_environment() {
    // la CI tourne en administrateur : win::command vide l'environnement hérité
    assert!(win::is_elevated());
    std::env::set_var("BAO_POISON_ENV", r"C:\piege");
    let out = win::command(win::system_tool("cmd.exe"))
        .args(["/d", "/c", "set"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{}=", k.to_lowercase())).map(str::to_string))
    };
    assert!(!text.contains("bao_poison_env"), "{text}");
    let win_dir = win::windows_dir().to_string_lossy().to_lowercase();
    assert_eq!(get("SystemRoot").as_deref(), Some(win_dir.as_str()));
    assert_eq!(get("windir").as_deref(), Some(win_dir.as_str()));
    assert_eq!(get("ComSpec").as_deref(), Some(format!(r"{win_dir}\system32\cmd.exe").as_str()));
    // dossier temporaire dans le magasin privé (fermé aux comptes sans droits)
    let private = win::operation_data_dir().unwrap();
    let temp = PathBuf::from(get("TEMP").unwrap());
    assert_eq!(temp, PathBuf::from(private.join("Temp").to_string_lossy().to_lowercase()));
    assert!(install_security::trusted(&private.join("Temp")));
    assert_eq!(get("TMP"), get("TEMP"));
    for k in ["PATH", "PSModulePath", "LOCALAPPDATA", "USERPROFILE", "ProgramFiles", "ProgramData", "APPDATA"] {
        assert!(get(k).is_some_and(|v| !v.is_empty()), "{k} absent : {text}");
    }
    assert!(!get("PATH").unwrap().contains("users"), "PATH limité aux dossiers de Windows");
    // PowerShell fonctionne avec cet environnement (modules système chargés)
    let out = win::command(win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", "(Get-Item Env:SystemRoot).Value; (Get-CimInstance Win32_OperatingSystem).Caption; [Environment]::GetFolderPath('Windows')"])
        .output()
        .unwrap();
    let ps = String::from_utf8_lossy(&out.stdout).to_lowercase();
    assert!(out.status.success(), "{ps} {}", String::from_utf8_lossy(&out.stderr));
    assert!(ps.contains("windows") && ps.lines().filter(|l| l.trim() == win_dir).count() == 2, "{ps}");
    std::env::remove_var("BAO_POISON_ENV");
}

#[test]
fn user_children_get_the_user_environment_not_the_elevated_one() {
    // pire cas : l'application élevée a TEMP/TMP dans le magasin privé (relancée par win::command) ;
    // ses enfants sous jeton utilisateur doivent recevoir le TEMP de l'utilisateur et pouvoir y écrire
    assert!(win::is_elevated());
    let private = win::operation_data_dir().unwrap();
    let private_temp = private.join("Temp");
    std::fs::create_dir_all(&private_temp).unwrap();
    let saved: Vec<_> = ["TEMP", "TMP"].iter().map(|k| (*k, std::env::var_os(k))).collect();
    std::env::set_var("TEMP", &private_temp);
    std::env::set_var("TMP", &private_temp);

    let env = user_context::standard_user_environment();
    let user_temp = env
        .iter()
        .find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case("TEMP"))
        .map(|(_, v)| PathBuf::from(v))
        .expect("TEMP de l'utilisateur");
    assert!(!user_temp.starts_with(&private), "{}", user_temp.display());

    // script sous jeton utilisateur (ps::run des opérations utilisateur) : écrit dans $env:TEMP
    let ps = win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe");
    let name = format!("{}-output.txt", unique());
    let script = format!("$ErrorActionPreference='Stop'; Set-Content -LiteralPath (Join-Path $env:TEMP '{name}') ok; [Console]::Out.Write($env:TEMP)");
    let out = user_context::output(&ps, &["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded(&script)], &[], Duration::from_secs(120)).unwrap();
    let reported = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    assert!(!reported.starts_with(&private), "{} / {}", reported.display(), String::from_utf8_lossy(&out.stderr));
    assert!(reported.join(&name).exists(), "{} / {}", reported.display(), String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_file(reported.join(&name));

    // runas /trustlevel (agent --barre et autres lancements sans droits) : même environnement
    let name = format!("{}-runas.txt", unique());
    let script = format!("$ErrorActionPreference='Stop'; Set-Content -LiteralPath (Join-Path $env:TEMP '{name}') ok");
    win::open_as_user_args(&ps.to_string_lossy(), &format!("-NoProfile -NonInteractive -EncodedCommand {}", encoded(&script)));
    let expected = user_temp.join(&name);
    let start = std::time::Instant::now();
    while !expected.exists() && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(expected.exists(), "runas : {} absent (magasin privé : {})", expected.display(), private_temp.join(&name).exists());
    let _ = std::fs::remove_file(&expected);

    for (k, v) in saved {
        match v {
            Some(v) => std::env::set_var(k, v),
            None => std::env::remove_var(k),
        }
    }
}

#[test]
fn winget_from_windowsapps_is_accepted_when_elevated() {
    // winget.exe (WindowsApps) porte une ACE explicite S-1-19-512-4096 (niveau de confiance d'un
    // processus protégé) avec WDAC/WO : elle était prise pour un SID inconnu et winget refusé
    assert!(win::is_elevated());
    let exe = winget::exe().unwrap_or_else(|e| {
        // diagnostic : propriétaire et ACL de chaque niveau du chemin de winget.exe
        let found = ps::run("winget_path", &serde_json::json!({})).unwrap();
        let dir = PathBuf::from(found["paths"][0].as_str().unwrap_or_default());
        let mut report = String::new();
        for p in [dir.join("winget.exe"), dir.clone(), dir.parent().unwrap().to_path_buf(), dir.parent().unwrap().parent().unwrap().to_path_buf()] {
            let out = win::command(win::system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
                .args(["-NoProfile", "-Command", &format!("(Get-Acl -LiteralPath '{}').Owner; icacls '{}'", p.display(), p.display())])
                .output()
                .unwrap();
            report += &format!("\n--- {} trusted={}\n{}", p.display(), install_security::trusted(&p), String::from_utf8_lossy(&out.stdout));
        }
        panic!("winget refusé : {e}{report}")
    });
    let text = exe.to_string_lossy().to_lowercase();
    assert!(text.contains(r"\windowsapps\microsoft.desktopappinstaller_") && text.ends_with(r"\winget.exe"), "{text}");
    assert!(install_security::trusted(&exe));
    assert!(winget::available());
}
