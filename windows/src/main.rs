#![windows_subsystem = "windows"]
// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Boîte à outils : démarrage, services, processus, nettoyage, fichiers lourds
//! et fantômes, optimisations et outils de réparation de Windows.
//!
//! Une vue WebView2 affiche l'interface (fichiers intégrés à l'exécutable,
//! servis à http://bao.localhost/). Le code natif analyse les fichiers et les
//! caches ; les réglages de Windows passent par des scripts PowerShell intégrés.
//! Chaque modification est inscrite dans l'historique avec de quoi l'annuler.

mod backup;
mod backup_paths;
mod clean;
mod confirm;
mod confirm_text;
mod guard;
mod host;
mod reg_table;
mod sysint_table;
mod disk_history;
mod disk_history_store;
mod display;
mod usb;
mod winget;
mod winget_table;
mod hwinfo;
mod pawnio;
mod sensors;
mod stress;
mod benchmark_file;
mod taskbar;
mod files;
mod search;
mod speedtest;
mod disktree;
mod install;
mod install_security;
mod planner;
mod update;
mod update_core;
mod update_store;
mod user_context;
mod journal;
mod langue;
mod setup;
mod shell;
mod live;
mod procs;
mod runtime;
mod ps;
mod sysint;
mod win;

use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::WindowBuilder;
use wry::{MemoryUsageLevel, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

const APP_URL: &str = "http://bao.localhost/";

enum UserEvent {
    Ipc(String),
    ToUi(Value),
    Quit,
}

static PROXY: OnceLock<Mutex<EventLoopProxy<UserEvent>>> = OnceLock::new();
/// Démarrage mesuré : début de main(), puis durée jusqu'à la fenêtre prête (affichée dans Application).
static START: OnceLock<std::time::Instant> = OnceLock::new();
static READY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static CANCEL: OnceLock<Mutex<HashMap<u64, Arc<AtomicBool>>>> = OnceLock::new();

fn post(e: UserEvent) {
    if let Some(p) = PROXY.get() {
        let _ = p.lock().unwrap().send_event(e);
    }
}

fn to_ui(v: Value) {
    post(UserEvent::ToUi(v));
}

fn testing() -> bool {
    cfg!(feature = "test-hooks") && std::env::var_os("BAO_TEST").is_some()
}

/// Journal de test réservé au dossier de données privé, sans chemin temporaire partagé.
#[cfg(feature = "test-hooks")]
fn test_log(msg: &str) {
    use std::io::Write;
    let Ok(dir) = win::operation_data_dir() else {
        return;
    };
    let safe_msg: String = msg.chars().flat_map(char::escape_default).collect();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("bao_test.log"))
    {
        let _ = writeln!(f, "{safe_msg}");
    }
}

#[cfg(not(feature = "test-hooks"))]
fn test_log(_: &str) {}

/// Fichiers de l'interface, intégrés à l'exécutable.
fn asset(path: &str) -> Option<(&'static [u8], &'static str)> {
    Some(match path.trim_start_matches('/') {
        "" | "index.html" => (include_bytes!("../ui/index.html"), "text/html; charset=utf-8"),
        "style.css" => (include_bytes!("../ui/style.css"), "text/css; charset=utf-8"),
        "app.js" => (include_bytes!("../ui/app.js"), "text/javascript; charset=utf-8"),
        "kb.js" => (include_bytes!("../ui/kb.js"), "text/javascript; charset=utf-8"),
        "hw.js" => (include_bytes!("../ui/hw.js"), "text/javascript; charset=utf-8"),
        "pro.js" => (include_bytes!("../ui/pro.js"), "text/javascript; charset=utf-8"),
        "disk.js" => (include_bytes!("../ui/disk.js"), "text/javascript; charset=utf-8"),
        "appli.js" => (include_bytes!("../ui/appli.js"), "text/javascript; charset=utf-8"),
        "pure.js" => (include_bytes!("../ui/pure.js"), "text/javascript; charset=utf-8"),
        "virt.js" => (include_bytes!("../ui/virt.js"), "text/javascript; charset=utf-8"),
        "histo.js" => (include_bytes!("../ui/histo.js"), "text/javascript; charset=utf-8"),
        "net.js" => (include_bytes!("../ui/net.js"), "text/javascript; charset=utf-8"),
        "bat.js" => (include_bytes!("../ui/bat.js"), "text/javascript; charset=utf-8"),
        "logiciels.js" => (include_bytes!("../ui/logiciels.js"), "text/javascript; charset=utf-8"),
        "theme.js" => (include_bytes!("../ui/theme.js"), "text/javascript; charset=utf-8"),
        "maj.js" => (include_bytes!("../ui/maj.js"), "text/javascript; charset=utf-8"),
        "langue.js" => (include_bytes!("../ui/langue.js"), "text/javascript; charset=utf-8"),
        "rapport.js" => (include_bytes!("../ui/rapport.js"), "text/javascript; charset=utf-8"),
        "textes-chargeur.js" => (include_bytes!("../ui/textes-chargeur.js"), "text/javascript; charset=utf-8"),
        // traductions : seule celle de la langue choisie est chargée
        "textes/en.js" => (include_bytes!("../ui/textes/en.js"), "text/javascript; charset=utf-8"),
        "textes/es.js" => (include_bytes!("../ui/textes/es.js"), "text/javascript; charset=utf-8"),
        "textes/de.js" => (include_bytes!("../ui/textes/de.js"), "text/javascript; charset=utf-8"),
        "textes/it.js" => (include_bytes!("../ui/textes/it.js"), "text/javascript; charset=utf-8"),
        "textes/pt.js" => (include_bytes!("../ui/textes/pt.js"), "text/javascript; charset=utf-8"),
        "textes/zh.js" => (include_bytes!("../ui/textes/zh.js"), "text/javascript; charset=utf-8"),
        "textes/ja.js" => (include_bytes!("../ui/textes/ja.js"), "text/javascript; charset=utf-8"),
        "icon.png" => return None,
        _ => return None,
    })
}

fn icon_png() -> Vec<u8> {
    // PNG non compressé (zlib « stored ») de l'icône 64 px
    let size = 64u32;
    let rgba = icon::render_icon(size);
    let mut raw = Vec::new();
    for y in 0..size as usize {
        raw.push(0u8);
        raw.extend_from_slice(&rgba[y * size as usize * 4..(y + 1) * size as usize * 4]);
    }
    let mut z = vec![0x78, 0x01];
    for (i, c) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &x in data {
            c ^= x as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |kind: &[u8], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        png.extend_from_slice(&c);
        png.extend_from_slice(&crc(&c).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    png
}

mod icon {
    include!("icon.rs");
}

fn window_icon() -> Option<tao::window::Icon> {
    tao::window::Icon::from_rgba(icon::render_icon(32), 32, 32).ok()
}

fn dark_title_bar(hwnd: isize) {
    set_title_bar(hwnd, true);
}

/// Barre de titre sombre ou claire, assortie au thème de l'interface.
fn set_title_bar(hwnd: isize, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let on: i32 = dark as i32;
    unsafe {
        // DWMWA_USE_IMMERSIVE_DARK_MODE
        DwmSetWindowAttribute(hwnd as _, 20, &on as *const i32 as _, 4);
    }
}

/// Journal du nettoyage automatique. Écriture : dossier de données de l'opération (magasin privé
/// protégé si le processus est élevé, jamais %LOCALAPPDATA% dans ce cas).
fn auto_log_path() -> Result<PathBuf, String> {
    win::operation_data_dir().map(|d| d.join("nettoyage-auto.log"))
}

/// Lecture d'affichage seul (texte plafonné, échappé par l'interface). En mode élevé, le journal écrit
/// par la tâche planifiée (processus non élevé) est lu sous jeton utilisateur, jamais avec les droits admin.
fn auto_log_read() -> String {
    const MAX: usize = 256 * 1024;
    let read = |p: PathBuf| std::fs::read(p).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(MAX)..]).into_owned()).unwrap_or_default();
    if win::is_elevated() {
        let user_log = win::data_dir().join("nettoyage-auto.log");
        user_context::as_standard_user(|| read(user_log)).unwrap_or_default()
    } else {
        auto_log_path().map(read).unwrap_or_default()
    }
}

/// Nettoyage sans interface : uniquement les catégories autorisées (planner::SAFE_CATS).
fn auto_clean() -> i32 {
    use std::io::Write;
    let ids = clean::auto_ids();
    let r = clean::clean(&ids, |_| {});
    let date = win::local_stamp();
    let lines: Vec<String> = r["results"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| planner::log_line(&date, x["id"].as_str().unwrap_or(""), x["freed"].as_u64().unwrap_or(0), x["removed"].as_u64().unwrap_or(0), x["skipped"].as_u64().unwrap_or(0)))
                .collect()
        })
        .unwrap_or_default();
    let ok = std::fs::OpenOptions::new().create(true).append(true).open(auto_log_path().unwrap_or_default()).and_then(|mut f| {
        for l in &lines {
            writeln!(f, "{l}")?;
        }
        Ok(())
    });
    if ok.is_ok() { 0 } else { 1 }
}

/// Exécute schtasks.exe (système, jamais via le PATH) sans fenêtre.
fn schtasks(args: &[String]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = crate::win::command(win::system_tool("schtasks.exe"))
        .args(args)
        .creation_flags(win::NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Réglage de la tâche : jamais dans %LOCALAPPDATA% en mode élevé (magasin privé protégé) ; l'ancien
/// fichier d'une version précédente n'est pas repris.
fn plan_config_path() -> Result<PathBuf, String> {
    win::operation_data_dir().map(|d| d.join("planificateur.json"))
}

/// Réglage enregistré : fréquence et exécutable ciblé par la tâche (le chemin est celui du moment de l'activation).
fn plan_saved() -> (Option<planner::Freq>, Option<String>) {
    let v = plan_config_path().ok().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let freq = v.as_ref().and_then(|v| v["freq"].as_str().and_then(planner::Freq::parse));
    let exe = v.as_ref().and_then(|v| v["exe"].as_str().map(str::to_string));
    if freq.is_some() && exe.is_some() {
        return (freq, exe);
    }
    // tâche héritée sans fichier de réglage : fréquence et exécutable relus dans le XML de la tâche
    let mut args = planner::query_args();
    args.push("/XML".into());
    match schtasks(&args) {
        Ok(xml) => (freq.or_else(|| planner::freq_from_xml(&xml)), exe.or_else(|| planner::exe_from_xml(&xml))),
        Err(_) => (freq, exe),
    }
}

/// État du nettoyage automatique : la tâche planifiée fait foi, la fréquence vient du fichier de réglage.
/// `targetMissing` : l'exécutable visé par la tâche n'existe plus (application déplacée ou supprimée).
fn plan_get() -> Value {
    let enabled = schtasks(&planner::query_args()).is_ok();
    let (freq, exe) = plan_saved();
    let freq = freq.filter(|_| enabled);
    let target_missing = enabled && exe.as_deref().is_some_and(|e| !std::path::Path::new(e).exists());
    let log = auto_log_read();
    let cats: Vec<Value> = clean::CATS.iter().filter(|c| clean::auto_ids().iter().any(|i| i == c.id)).map(|c| json!({ "id": c.id, "label": c.label })).collect();
    json!({ "enabled": enabled, "freq": freq.map(|f| f.id()), "targetMissing": target_missing, "cats": cats, "log": planner::tail(&log, 30) })
}

/// freq = "off" : retire la tâche ; sinon la crée (ou la remplace) au niveau utilisateur.
/// Les erreurs sont des codes (planner::ERR_*) traduits par l'interface.
fn plan_set(freq: &str) -> Result<Value, String> {
    if freq == "off" {
        if schtasks(&planner::query_args()).is_ok() {
            schtasks(&planner::delete_args())?;
        }
        if let Ok(p) = plan_config_path() {
            let _ = std::fs::remove_file(p);
        }
        return Ok(plan_get());
    }
    let f = planner::Freq::parse(freq).ok_or(planner::ERR_FREQ)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy().to_string();
    planner::validate_exe(&exe)?;
    schtasks(&planner::create_args(f, &exe))?;
    std::fs::write(plan_config_path()?, json!({ "freq": f.id(), "exe": exe }).to_string()).map_err(|e| e.to_string())?;
    Ok(plan_get())
}

/// Au lancement : si la tâche pointe ailleurs que vers l'exécutable courant, elle est réécrite vers lui.
fn plan_repair() {
    let (Some(freq), saved) = plan_saved() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().to_string();
    if planner::needs_rewrite(saved.as_deref(), &exe) && schtasks(&planner::query_args()).is_ok() {
        let _ = plan_set(freq.id());
    }
}

/// Enregistre le rapport dans Documents (nom fixé ici, jamais fourni par l'interface).
fn report_save(html: &str) -> Result<Value, String> {
    if html.len() > 4 << 20 {
        return Err(planner::ERR_REPORT_SIZE.into());
    }
    let dir = shell::known_folder(&windows::Win32::UI::Shell::FOLDERID_Documents).ok_or(planner::ERR_DOCS)?;
    let stamp: String = win::local_stamp().chars().map(|c| if c.is_ascii_digit() { c } else { '-' }).collect();
    let path = dir.join(format!("Rapport-sante-{stamp}.html"));
    std::fs::write(&path, html).map_err(|e| e.to_string())?;
    win::open_as_user(&path.to_string_lossy());
    Ok(json!({ "path": path.to_string_lossy() }))
}

fn main() {
    let _ = START.set(std::time::Instant::now());
    langue::depuis_windows();
    runtime::install_panic_message();
    let args: Vec<String> = std::env::args().collect();
    // barre des tâches transparente : petit processus sans fenêtre ni droits administrateur
    if args.iter().any(|a| a == "--barre") {
        taskbar::agent();
        return;
    }
    // installateur (BoiteAOutils-Setup.exe) et maintenance (uninstall.exe) : même exécutable
    let has = |f: &str| args.iter().any(|a| a == f);
    let stem = std::env::current_exe().ok().and_then(|e| e.file_stem().map(|s| s.to_string_lossy().to_lowercase())).unwrap_or_default();
    // nettoyage automatique lancé par la tâche planifiée : sans fenêtre, sans élévation
    if has(planner::FLAG) {
        std::process::exit(auto_clean());
    }
    if has("--uninstall") {
        if setup::ensure_admin(&args) {
            std::process::exit(install::quiet_uninstall(has("--all")));
        }
        return;
    }
    if has("--maintenance") || stem == "uninstall" {
        return setup::run(setup::Mode::Maintenance, &args);
    }
    if has("--setup") || stem.contains("setup") || stem.contains("install") {
        return setup::run(setup::Mode::Setup, &args);
    }
    // administrateur nécessaire pour les services, tâches et dossiers système :
    // relance avec l'invite UAC ; refus → mode limité (lecture et nettoyage personnel)
    if !win::is_elevated() && !testing() && !args.iter().any(|a| a == "--eleve" || a == "--limite") && win::relaunch_elevated() {
        return;
    }

    // tâches de fond : ni la tâche planifiée ni l'historique ne retardent l'ouverture de la fenêtre
    std::thread::spawn(plan_repair);
    std::thread::spawn(disk_history_store::record_now);

    if !runtime::ensure_webview2() {
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let _ = PROXY.set(Mutex::new(proxy.clone()));
    let _ = CANCEL.set(Mutex::new(HashMap::new()));

    let window = WindowBuilder::new()
        .with_title("Boîte à outils")
        .with_inner_size(tao::dpi::LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(380.0, 420.0))
        .with_window_icon(window_icon())
        .with_visible(false)
        .build(&event_loop)
        .expect("fenêtre");
    dark_title_bar(window.hwnd() as isize);
    confirm::set_window(window.hwnd() as isize);

    let webview_dir = match win::webview_data_dir("WebView2-App") {
        Ok(dir) => dir,
        Err(e) => {
            runtime::webview_failed(&e, None);
            return;
        }
    };
    let mut ctx = wry::WebContext::new(Some(webview_dir.clone()));
    let ipc_proxy = proxy.clone();
    let png = icon_png();
    let webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_background_color((14, 16, 24, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,msEdgeTranslate,AutofillServerCommunication,OptimizationHints,msEdgeShoppingAssistant")
        .with_custom_protocol("bao".into(), move |_id, req| {
            let path = req.uri().path().to_string();
            let resp = wry::http::Response::builder().header("Cache-Control", "no-store");
            if path == "/icon.png" {
                return resp.header("Content-Type", "image/png").body(Cow::Owned(png.clone())).unwrap();
            }
            match asset(&path) {
                Some((body, mime)) => resp.header("Content-Type", mime).body(Cow::Borrowed(body)).unwrap(),
                None => resp.status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
            }
        })
        // l'interface ne quitte jamais ses propres pages
        .with_navigation_handler(|url| url.starts_with(APP_URL))
        .with_new_window_req_handler(|uri, _| {
            if uri.starts_with("https://") {
                win::open_url(&uri);
            }
            wry::NewWindowResponse::Deny
        })
        .with_ipc_handler(move |m| {
            if m.uri().to_string().starts_with(APP_URL) {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(m.body().clone()));
            }
        })
        .with_url(format!("{APP_URL}index.html"))
        .build(&window);
    let webview = match webview {
        Ok(w) => w,
        Err(e) => return runtime::webview_failed(&e, Some(&webview_dir)),
    };

    let mut shown = false;
    let mut minimized = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                let Ok(v) = serde_json::from_str::<Value>(&msg) else { return };
                if v["cmd"] == "ready" && !shown {
                    shown = true;
                    READY_MS.store(START.get().map_or(0, |t| t.elapsed().as_millis() as u64), Ordering::Relaxed);
                    #[cfg(feature = "test-hooks")]
                    if let Some(geo) = std::env::var("BAO_SHOW_AT").ok().filter(|_| testing()) {
                        let n: Vec<f64> = geo.split(',').filter_map(|x| x.parse().ok()).collect();
                        if n.len() == 4 {
                            window.set_outer_position(tao::dpi::PhysicalPosition::new(n[0], n[1]));
                            window.set_inner_size(tao::dpi::PhysicalSize::new(n[2], n[3]));
                        }
                    }
                    window.set_visible(true);
                }
                if v["cmd"] == "ready" {
                    // langue choisie dans l'interface, pour les messages de Windows
                    langue::definir(v["lang"].as_str().unwrap_or(""));
                    return;
                }
                if v["cmd"] == "theme" {
                    set_title_bar(window.hwnd() as isize, v["dark"].as_bool().unwrap_or(true));
                    return;
                }
                if v["cmd"] == "log" {
                    if testing() {
                        test_log(v["msg"].as_str().unwrap_or(""));
                    }
                    return;
                }
                if v["cmd"] == "elevate" {
                    if !win::is_elevated() && win::relaunch_elevated() {
                        *flow = ControlFlow::Exit;
                    }
                    return;
                }
                dispatch(v);
            }
            Event::UserEvent(UserEvent::ToUi(v)) => {
                let _ = webview.evaluate_script(&format!("window.bao&&bao.recv({v})"));
            }
            // fenêtre réduite : plus aucun rendu ni minuterie, mémoire rendue au système
            Event::WindowEvent { event: WindowEvent::Resized(size), .. } => {
                let hidden = size.width == 0 || size.height == 0;
                if hidden != minimized {
                    minimized = hidden;
                    let _ = webview.set_visible(!hidden);
                    let _ = webview.set_memory_usage_level(if hidden { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
                }
            }
            Event::UserEvent(UserEvent::Quit) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                for c in CANCEL.get().unwrap().lock().unwrap().values() {
                    c.store(true, Ordering::Relaxed);
                }
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

/// Une demande de l'interface : exécutée sur son propre fil, réponse
/// { type: 'reply', id, ok, data | error } et progression { type: 'progress', id, data }.
fn dispatch(v: Value) {
    let id = v["id"].as_u64().unwrap_or(0);
    let cmd = v["cmd"].as_str().unwrap_or("").to_string();
    let args = v["args"].clone();
    if cmd == "cancel" {
        if let Some(c) = CANCEL.get().unwrap().lock().unwrap().get(&args["job"].as_u64().unwrap_or(0)) {
            c.store(true, Ordering::Relaxed);
        }
        return;
    }
    let cancel = Arc::new(AtomicBool::new(false));
    CANCEL.get().unwrap().lock().unwrap().insert(id, cancel.clone());
    std::thread::spawn(move || {
        let progress = move |d: Value| to_ui(json!({ "type": "progress", "id": id, "data": d }));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&cmd, &args, &cancel, &progress)))
            .unwrap_or_else(|_| Err("erreur interne".into()));
        CANCEL.get().unwrap().lock().unwrap().remove(&id);
        if testing() {
            test_log(&format!("cmd {cmd} → {}", if r.is_ok() { "ok" } else { "erreur" }));
        }
        match r {
            Ok(data) => to_ui(json!({ "type": "reply", "id": id, "ok": true, "data": data })),
            Err(e) => to_ui(json!({ "type": "reply", "id": id, "ok": false, "error": e })),
        }
    });
}

fn paths(v: &Value) -> Vec<PathBuf> {
    v.as_array().map(|a| a.iter().filter_map(|p| p.as_str()).map(PathBuf::from).collect()).unwrap_or_default()
}

/// Dossiers personnels analysés pour les doublons et les dossiers vides.
fn user_folders() -> Vec<PathBuf> {
    use windows::Win32::UI::Shell::*;
    // emplacements réels : ces dossiers peuvent être déplacés (OneDrive, autre lecteur)
    [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(shell::known_folder).filter(|p| p.exists()).collect()
}

/// Outils de réparation autorisés (aucune commande arbitraire depuis l'interface).
fn tool_line(name: &str, drive: &str) -> Option<(&'static str, Vec<String>)> {
    let d = drive.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| format!("{}:", c.to_ascii_uppercase())).unwrap_or_else(win::system_drive);
    Some(match name {
        "sfc" => ("sfc.exe", vec!["/scannow".into()]),
        "dism_check" => ("dism.exe", vec!["/Online".into(), "/Cleanup-Image".into(), "/ScanHealth".into()]),
        "dism_restore" => ("dism.exe", vec!["/Online".into(), "/Cleanup-Image".into(), "/RestoreHealth".into()]),
        "dism_analyze" => ("dism.exe", vec!["/Online".into(), "/Cleanup-Image".into(), "/AnalyzeComponentStore".into()]),
        "dism_cleanup" => ("dism.exe", vec!["/Online".into(), "/Cleanup-Image".into(), "/StartComponentCleanup".into()]),
        "chkdsk" => ("chkdsk.exe", vec![d, "/scan".into()]),
        "optimize" => ("defrag.exe", vec![d, "/O".into(), "/U".into(), "/V".into()]),
        "analyze_disk" => ("defrag.exe", vec![d, "/A".into(), "/V".into()]),
        "flushdns" => ("ipconfig.exe", vec!["/flushdns".into()]),
        "winsock" => ("netsh.exe", vec!["winsock".into(), "reset".into()]),
        "ipreset" => ("netsh.exe", vec!["int".into(), "ip".into(), "reset".into()]),
        "iprenew" => ("ipconfig.exe", vec!["/renew".into()]),
        _ => return None,
    })
}

/// Point d'entrée de toutes les commandes de l'interface : classement, validation des arguments et, en
/// mode administrateur, confirmation native des commandes sensibles (guard.rs, confirm.rs).
fn run(cmd: &str, a: &Value, cancel: &AtomicBool, progress: &(dyn Fn(Value) + Sync)) -> Result<Value, String> {
    let prepared;
    let a = if cmd == "tree.recycle" {
        // les éléments de l'analyse sont résolus avant la confirmation : ce qui est montré est ce qui est supprimé
        let ids: Vec<u32> = a["ids"].as_array().map(|x| x.iter().filter_map(|i| i.as_u64()).filter_map(|i| u32::try_from(i).ok()).collect()).unwrap_or_default();
        let items = disktree::paths(&ids)?;
        prepared = json!({ "ids": items.iter().map(|(i, _)| *i).collect::<Vec<_>>(), "paths": items.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>() });
        &prepared
    } else {
        a
    };
    confirm::guarded(cmd, a, |a| run_checked(cmd, a, cancel, progress))
}

fn run_checked(cmd: &str, a: &Value, cancel: &AtomicBool, progress: &(dyn Fn(Value) + Sync)) -> Result<Value, String> {
    match cmd {
        "search.start" => {
            let root = a["root"].as_str().unwrap_or("");
            let hidden = a["hidden"].as_bool().unwrap_or(false);
            if root == "*" { search::start_all(win::drives().into_iter().map(|(drive, _, _)| drive).collect(), hidden) }
            else { search::start(root, hidden) }
        },
        "search.status" => Ok(search::status()),
        "search.query" => Ok(search::query(a)),
        "search.stop" => Ok(search::stop()),
        "info" => {
            let (total, avail) = win::memory();
            Ok(json!({
                "elevated": win::is_elevated(),
                "startMs": READY_MS.load(Ordering::Relaxed),
                "version": env!("CARGO_PKG_VERSION"),
                "memory": { "total": total, "available": avail },
                "drives": win::drives().into_iter().map(|(d, t, f)| json!({ "drive": d, "total": t, "free": f })).collect::<Vec<_>>(),
                "uptime": win::uptime_secs(),
                "computer": std::env::var("COMPUTERNAME").unwrap_or_default(),
                "user": std::env::var("USERNAME").unwrap_or_default(),
                "home": win::known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Profile).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                "userFolders": user_folders().iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>(),
                "dataDir": win::data_dir().to_string_lossy(),
            }))
        }
        // script intégré ; une modification revient avec { undo } et entre dans l'historique
        "ps" => {
            let name = a["script"].as_str().unwrap_or("");
            let r = ps::run(name, &a["args"])?;
            if let Some(u) = r.get("undo").filter(|u| u.is_object()) {
                let title = a["title"].as_str().unwrap_or(name);
                let detail = r["detail"].as_str().unwrap_or("");
                journal::add(title, detail, u["script"].as_str().unwrap_or(""), u["args"].clone());
            }
            Ok(r)
        }
        // mise à jour signée : la vérification ne touche pas au disque ; l'installation n'utilise que la version trouvée
        "net.speedtest" => speedtest::run(cancel, progress),
        "disk.history" => Ok(disk_history_store::report()),
        "update.check" => update::check(),
        "update.outcome" => Ok(update::outcome()),
        "update.install" => {
            let r = update::install(cancel, progress)?;
            post(UserEvent::Quit);
            Ok(r)
        }
        "procs.list" => Ok(procs::list()),
        "plan.get" => Ok(plan_get()),
        "plan.set" => plan_set(a["freq"].as_str().unwrap_or("")),
        "report.save" => report_save(a["html"].as_str().unwrap_or("")),
        "clean.analyze" => Ok(clean::analyze(win::is_elevated())),
        "clean.run" => {
            let ids: Vec<String> = a["ids"].as_array().map(|x| x.iter().filter_map(|i| i.as_str().map(String::from)).collect()).unwrap_or_default();
            let r = clean::clean(&ids, |label| progress(json!({ "label": label })));
            let freed = r["freed"].as_u64().unwrap_or(0);
            journal::add("Nettoyage", &format!("{} libérés ({} catégories)", human(freed), ids.len()), "", Value::Null);
            Ok(r)
        }
        "scan.large" => {
            let root = a["root"].as_str().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}\\", win::system_drive())));
            if !root.is_dir() {
                return Err("dossier introuvable".into());
            }
            let min = a["min"].as_u64().unwrap_or(100 << 20);
            let top = a["top"].as_u64().unwrap_or(300) as usize;
            Ok(files::scan_large(&root, min, top, cancel, progress))
        }
        // analyse façon WizTree : arbre complet en mémoire, puis requêtes instantanées
        "tree.scan" => {
            let root = PathBuf::from(a["root"].as_str().unwrap_or(""));
            if !root.is_dir() {
                return Err("dossier introuvable".into());
            }
            disktree::scan(&root, cancel, progress)
        }
        "tree.children" => disktree::children(a),
        "tree.map" => disktree::treemap(a),
        "tree.types" => disktree::types(a),
        "tree.top" => disktree::top(a),
        "tree.info" => disktree::info(a),
        "tree.recycle" => {
            let ids: Vec<u32> = a["ids"].as_array().map(|x| x.iter().filter_map(|i| i.as_u64()).map(|i| i as u32).collect()).unwrap_or_default();
            let list = paths(&a["paths"]);
            if list.is_empty() {
                return Err("rien à supprimer".into());
            }
            if list.iter().any(|p| is_protected_path(p)) {
                return Err("un des éléments est un dossier système protégé".into());
            }
            // après la confirmation : chemins revalidés, parents verrouillés jusqu'à la fin
            let _pins = host::verify_and_pin(&list, false)?;
            let failed = win::recycle(&list);
            let ok = list.len() - failed;
            disktree::forget(&ids);
            if ok > 0 {
                journal::add(&format!("Mis à la Corbeille : {ok} élément(s) (analyse de disque)"), "Récupérables depuis la Corbeille tant qu'elle n'est pas vidée", "", Value::Null);
            }
            Ok(json!({ "recycled": ok, "failed": failed }))
        }
        "tree.export" => {
            use windows::Win32::UI::Shell::FOLDERID_Downloads;
            let dir = shell::known_folder(&FOLDERID_Downloads).ok_or("dossier Téléchargements introuvable")?;
            let name: String = a["name"].as_str().unwrap_or("Analyse disque").chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(80).collect();
            let dest = dir.join(format!("{}.csv", if name.trim().is_empty() { "Analyse disque" } else { name.trim() }));
            let r = disktree::export(a, &dest)?;
            win::reveal(&dest);
            Ok(r)
        }
        "scan.dupes" => {
            let mut roots = paths(&a["roots"]);
            if roots.is_empty() {
                roots = user_folders();
            }
            Ok(files::duplicates(&roots, a["min"].as_u64().unwrap_or(1 << 20), cancel, progress))
        }
        "scan.empty" => {
            let mut roots = paths(&a["roots"]);
            if roots.is_empty() {
                roots = user_folders();
            }
            Ok(json!({ "dirs": files::empty_dirs(&roots, cancel) }))
        }
        "files.sizes" => {
            let list = paths(&a["paths"]);
            let sizes: Vec<u64> = std::thread::scope(|s| {
                let hs: Vec<_> = list.iter().map(|p| s.spawn(move || files::dir_size(p, 0).0)).collect();
                hs.into_iter().map(|h| h.join().unwrap_or(0)).collect()
            });
            Ok(json!(sizes))
        }
        "ghosts.versions" => Ok(json!({ "items": clean::old_versions() })),
        "ghosts.downloads" => Ok(json!({ "items": clean::old_downloads() })),
        "files.recycle" => {
            let list = paths(&a["paths"]);
            if list.iter().any(|p| is_protected_path(p)) {
                return Err("un des éléments est un dossier système protégé".into());
            }
            let _pins = host::verify_and_pin(&list, false)?;
            let failed = win::recycle(&list);
            let ok = list.len() - failed;
            if ok > 0 {
                let what = a["what"].as_str().unwrap_or("éléments");
                journal::add(&format!("Mis à la Corbeille : {ok} {what}"), "Récupérables depuis la Corbeille tant qu'elle n'est pas vidée", "", Value::Null);
            }
            Ok(json!({ "recycled": ok, "failed": failed }))
        }
        "files.delete_dirs" => {
            // dossiers vides uniquement : remove_dir échoue sur un dossier non vide
            let list = paths(&a["paths"]);
            // un dossier contenu dans un autre de la liste disparaît avec lui : seuls les plus hauts sont verrouillés
            let top: Vec<PathBuf> = list.iter().filter(|p| !list.iter().any(|q| q != *p && p.starts_with(q))).cloned().collect();
            let _pins = host::verify_and_pin(&top, false)?;
            let mut ok = 0;
            for p in &list {
                if !is_protected_path(p) && remove_empty_tree(p) {
                    ok += 1;
                }
            }
            if ok > 0 {
                journal::add(&format!("Dossiers vides supprimés : {ok}"), "", "", Value::Null);
            }
            Ok(json!({ "removed": ok, "failed": list.len() - ok }))
        }
        "files.reveal" => {
            win::reveal(&PathBuf::from(a["path"].as_str().unwrap_or("")));
            Ok(Value::Null)
        }
        "open" => {
            // pages des Paramètres et consoles de Windows uniquement
            let t = a["target"].as_str().unwrap_or("");
            let allowed = guard::OPEN_TOOLS;
            if t.starts_with("ms-settings:") && !t.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"') {
                // protocole résolu par l'Explorateur de l'utilisateur, jamais par un ShellExecute élevé
                // (HKCU\Software\Classes\ms-settings est modifiable par l'utilisateur)
                if win::is_elevated() { win::open_as_user(t) } else { win::shell_open(t) }
                Ok(Value::Null)
            } else if t != "reliability" && allowed.contains(&t) {
                // chemin complet dans System32 : ni App Paths ni PATH (modifiables par l'utilisateur)
                let r = if t.ends_with(".msc") {
                    crate::win::command(win::system_tool("mmc.exe")).arg(win::system_tool(t)).spawn()
                } else if t.ends_with(".cpl") {
                    crate::win::command(win::system_tool("control.exe")).arg(t).spawn()
                } else {
                    crate::win::command(win::system_tool(t)).spawn()
                };
                r.map(|_| Value::Null).map_err(|e| e.to_string())
            } else if t == "reliability" {
                let _ = crate::win::command(win::system_tool("perfmon.exe")).arg("/rel").spawn();
                Ok(Value::Null)
            } else if t.starts_with("https://") && win::open_url(t) {
                Ok(Value::Null)
            } else {
                Err("cible non autorisée".into())
            }
        }
        "tool" => {
            let name = a["name"].as_str().unwrap_or("");
            let (exe, targs) = tool_line(name, a["drive"].as_str().unwrap_or("")).ok_or("outil inconnu")?;
            let refs: Vec<&str> = targs.iter().map(String::as_str).collect();
            let (code, text) = ps::tool(exe, &refs, |line| progress(json!({ "line": line })))?;
            Ok(json!({ "code": code, "output": text }))
        }
        "live" => Ok(live::sample()),
        "sensors" => Ok(sensors::sample()),
        // PawnIO : installé par winget (paquet officiel namazso.PawnIO), dans une fenêtre visible
        "pawnio.install" => {
            if !winget::available() {
                return Err("winget est absent de ce PC : installez PawnIO depuis pawnio.eu, puis relancez la Boîte à outils".into());
            }
            use std::os::windows::process::CommandExt;
            let line = format!("\"\"{}\" install --id namazso.PawnIO -e --accept-package-agreements --accept-source-agreements & echo. & echo Relancez la Boite a outils une fois l'installation terminee. & pause\"", winget::exe()?.display());
            crate::win::command(win::system_tool("cmd.exe")).raw_arg(format!("/C {line}")).spawn().map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "sensors.reset" => {
            sensors::reset();
            Ok(Value::Null)
        }
        "hw.cpu" => Ok(hwinfo::cpu()),
        "stress.start" => stress::start(
            a["kind"].as_str().unwrap_or(""),
            a["threads"].as_u64().unwrap_or(0) as usize,
            a["minutes"].as_u64().unwrap_or(0),
            a["memPct"].as_u64().unwrap_or(70),
        ),
        "stress.stop" => {
            stress::stop();
            Ok(stress::status())
        }
        "stress.status" => Ok(stress::status()),
        "bench.disk" => user_context::as_standard_user(|| {
            stress::disk_bench(
                a["drive"].as_str().unwrap_or(&win::system_drive()),
                a["sizeMb"].as_u64().unwrap_or(1024),
                cancel,
                &|l| progress(json!({ "line": l })),
            )
        })
        .map_err(|e| e.to_string())?,
        "taskbar.get" => Ok(json!({ "config": taskbar::load(), "running": taskbar::running() })),
        "taskbar.set" => {
            let c: taskbar::Config = serde_json::from_value(a["config"].clone()).map_err(|e| e.to_string())?;
            taskbar::set(&c)?;
            Ok(Value::Null)
        }
        // Mode Dieu : élément du panneau de configuration, ouvert par l'Explorateur de l'utilisateur
        "godmode.open" => {
            let p = a["path"].as_str().unwrap_or("");
            if !p.starts_with("::{") || p.contains('"') {
                return Err("élément inconnu".into());
            }
            win::open_as_user(&format!("shell:{p}"));
            Ok(Value::Null)
        }
        // page de téléchargement d'un logiciel de l'auteur : l'interface donne un identifiant,
        // l'adresse vient de la table MES_LOGICIELS (jamais d'adresse fournie par la page)
        "apps.open" => {
            let id = a["id"].as_str().unwrap_or("");
            let url = MES_LOGICIELS.iter().find(|x| x.0 == id).map(|x| x.1).ok_or("logiciel inconnu")?;
            win::open_as_user(url); // navigateur ouvert avec les droits de l'utilisateur, pas en administrateur
            Ok(Value::Null)
        }
        // opération sans retour arrière possible, notée dans l'historique
        "journal.add" => {
            journal::add(a["title"].as_str().unwrap_or(""), a["detail"].as_str().unwrap_or(""), "", Value::Null);
            Ok(Value::Null)
        }
        "gpu.restart" => {
            win::restart_gpu_driver();
            Ok(Value::Null)
        }
        // rapport généré par la Boîte à outils (rapport de batterie)
        "open.report" => {
            let p = win::data_dir().join("rapport-batterie.html");
            if !p.is_file() {
                return Err("rapport introuvable".into());
            }
            win::open_as_user(&p.to_string_lossy());
            Ok(Value::Null)
        }
        "sysint.state" => Ok(sysint::state()),
        "sysint.get" => {
            let files: Vec<&str> = a["files"].as_array().map(|x| x.iter().filter_map(|f| f.as_str()).collect()).unwrap_or_default();
            if files.is_empty() || !files.iter().all(|f| sysint::allowed(f)) {
                return Err("outil inconnu".into());
            }
            ps::run("sysint", &json!({ "action": "get", "files": files }))?;
            Ok(sysint::state())
        }
        "sysint.run" => {
            let file = a["file"].as_str().unwrap_or("");
            if !sysint::allowed(file) {
                return Err("outil inconnu".into());
            }
            // signature Microsoft vérifiée à chaque lancement (le dossier est modifiable par l'utilisateur)
            ps::run("sysint", &json!({ "action": "verify", "files": [file] }))?;
            sysint::run(file, a["preset"].as_str(), a["gui"].as_bool().unwrap_or(false), a["eula"].as_bool().unwrap_or(true), cancel, &|l| progress(json!({ "line": l })))
        }
        "display.list" => Ok(display::list()),
        "display.test" => display::set_mode(a["device"].as_str().unwrap_or(""), a["width"].as_u64().unwrap_or(0) as u32, a["height"].as_u64().unwrap_or(0) as u32, a["hz"].as_u64().unwrap_or(0) as u32, true),
        "display.set" => display::set_mode(a["device"].as_str().unwrap_or(""), a["width"].as_u64().unwrap_or(0) as u32, a["height"].as_u64().unwrap_or(0) as u32, a["hz"].as_u64().unwrap_or(0) as u32, false),
        "display.confirm" => {
            display::confirm(a["id"].as_u64().unwrap_or(0))?;
            journal::add(a["title"].as_str().unwrap_or("Mode d'écran changé"), "", "", Value::Null);
            Ok(Value::Null)
        }
        "display.revert" => {
            display::revert(a["id"].as_u64().unwrap_or(0))?;
            Ok(Value::Null)
        }
        "display.hdr" => {
            display::set_hdr(a["device"].as_str().unwrap_or(""), a["on"].as_bool().unwrap_or(false))?;
            Ok(Value::Null)
        }
        "usb.tree" => Ok(usb::tree()),
        "usb.label" => {
            usb::set_label(a["id"].as_str().unwrap_or(""), a["label"].as_str().unwrap_or(""))?;
            Ok(Value::Null)
        }
        "winget.list" => {
            if !winget::available() {
                return Err("winget absent : installez « Programme d'installation d'application » depuis le Microsoft Store".into());
            }
            winget::list()
        }
        "winget.install" => {
            let id = a["id"].as_str().unwrap_or("");
            let r = winget::install(id, cancel, &|l| progress(json!({ "line": l })))?;
            if r["ok"] == true {
                journal::add(&format!("Installé : {}", a["name"].as_str().unwrap_or(id)), "", "", Value::Null);
            }
            Ok(r)
        }
        // mises à jour disponibles (lecture), puis une par une avec inscription dans l'Historique
        "winget.upgrades" => winget::upgrades(),
        "winget.upgrade" => {
            let id = a["id"].as_str().unwrap_or("");
            let r = winget::upgrade(id, cancel, &|l| progress(json!({ "line": l })))?;
            let name = a["name"].as_str().unwrap_or(id);
            let title = if r["ok"].as_bool() == Some(true) { format!("Logiciel mis à jour : {name}") } else { format!("Échec de la mise à jour : {name}") };
            journal::add(&title, r["message"].as_str().unwrap_or(""), "", Value::Null);
            Ok(r)
        }
        // exactement les identifiants montrés dans la confirmation, un par un
        "winget.upgradeAll" => {
            let ids: Vec<String> = a["ids"].as_array().map(|x| x.iter().filter_map(|i| i.as_str().map(String::from)).collect()).unwrap_or_default();
            let (mut ok, mut failed) = (0, Vec::new());
            for id in &ids {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let r = winget::upgrade(id, cancel, &|l| progress(json!({ "line": l })))?;
                if r["ok"].as_bool() == Some(true) { ok += 1 } else { failed.push(format!("{id} : {}", r["message"].as_str().unwrap_or(""))) }
            }
            let message = if failed.is_empty() { format!("{ok} logiciel(s) mis à jour") } else { failed.join(" ; ") };
            journal::add("Mise à jour de tous les logiciels", &message, "", Value::Null);
            Ok(json!({ "ok": failed.is_empty(), "message": message }))
        }
        "backup.pick" => Ok(json!({ "path": backup::pick_folder(), })),
        "backup.free" => Ok(json!({ "free": backup::free_space(a["path"].as_str().unwrap_or("")) })),
        "backup.run" => {
            // destination revalidée et verrouillée (elle et ses parents) pendant la sauvegarde
            let _pins = host::verify_and_pin(&[PathBuf::from(a["dest"].as_str().unwrap_or(""))], true)?;
            let r = backup::run(a, cancel, progress)?;
            journal::add("Sauvegarde propre", r["report"][0].as_str().unwrap_or(""), "", Value::Null);
            Ok(r)
        }
        "journal.list" => Ok(serde_json::to_value(journal::load()).unwrap_or(Value::Null)),
        "journal.undo" => journal::undo(a["id"].as_u64().unwrap_or(0)),
        "quit" => {
            post(UserEvent::Quit);
            Ok(Value::Null)
        }
        _ => Err(format!("commande inconnue : {cmd}")),
    }
}

use host::is_protected_path;

/// Supprime un dossier qui ne contient que des dossiers vides.
fn remove_empty_tree(p: &std::path::Path) -> bool {
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { return false };
            if !ft.is_dir() || ft.is_symlink() || !remove_empty_tree(&e.path()) {
                return false;
            }
        }
    }
    std::fs::remove_dir(p).is_ok()
}

fn human(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} Go", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} Mo", b / 1e6)
    } else {
        format!("{:.0} Ko", b / 1e3)
    }
}

/// Logiciels de l'auteur (jeremdevgit) : identifiant utilisé par l'interface → page de téléchargement.
const MES_LOGICIELS: &[(&str, &str)] = &[
    ("profil", "https://github.com/jeremdevgit"),
    ("boite-a-outils", "https://github.com/jeremdevgit/boite-a-outils/releases/latest"),
    ("pomme", "https://github.com/jeremdevgit/pomme/releases/latest"),
    ("rjb", "https://github.com/jeremdevgit/rjb/releases/latest"),
    ("ludotheque", "https://github.com/jeremdevgit/ludotheque/releases/latest"),
    ("suite-libre", "https://jeremdevgit.github.io/suite-libre/"),
    ("batailles-de-france", "https://github.com/jeremdevgit/batailles-de-france/releases/latest"),
];
