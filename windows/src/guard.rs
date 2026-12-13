// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Garde des commandes de l'interface. Quand l'application tourne en administrateur, le navigateur
//! WebView2 tourne, lui, sous le jeton filtré de l'utilisateur : un programme du même compte peut lui
//! faire envoyer des messages. Ce module (logique pure, testée dans tests/ameliorations) :
//!  1. classe chaque commande dans une table unique (`COMMANDS`) : lecture seule ou sensible ;
//!     une commande absente de la table est refusée ;
//!  2. valide les arguments (listes fermées, formats) et reconstruit des arguments propres ;
//!  3. prépare le texte de la confirmation native, construit uniquement à partir de ces arguments validés.
//! La boîte de dialogue elle-même est dans confirm.rs (processus hôte, jamais la page).

use crate::confirm_text::{Item, Prompt, K};
use crate::host;
use serde_json::{json, Map, Value};
use std::path::Path;

pub const CANCELLED: &str = "annulé par l'utilisateur";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    ReadOnly,
    Sensitive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Fixed(Class),
    /// classée selon les arguments : `ps` (script et action), `tool` (outil), `open` (cible)
    ByArgs,
}
use Class::{ReadOnly as R, Sensitive as S};

const fn f(c: Class) -> Rule {
    Rule::Fixed(c)
}

/// TABLE UNIQUE : chaque bras de `run_checked` (main.rs) y figure ; une commande absente est refusée.
pub const COMMANDS: &[(&str, Rule)] = &[
    ("search.start", f(R)), ("search.status", f(R)), ("search.query", f(R)), ("search.stop", f(R)),
    ("info", f(R)),
    ("ps", Rule::ByArgs),
    ("net.speedtest", f(R)), ("disk.history", f(R)),
    ("update.check", f(R)), ("update.outcome", f(R)), ("update.install", f(S)),
    ("procs.list", f(R)),
    ("plan.get", f(R)), ("plan.set", f(S)),
    ("report.save", f(S)),
    ("clean.analyze", f(R)), ("clean.run", f(S)),
    ("scan.large", f(R)),
    ("tree.scan", f(R)), ("tree.children", f(R)), ("tree.map", f(R)), ("tree.types", f(R)), ("tree.top", f(R)), ("tree.info", f(R)),
    ("tree.recycle", f(S)), ("tree.export", f(S)),
    ("scan.dupes", f(R)), ("scan.empty", f(R)),
    ("files.sizes", f(R)), ("ghosts.versions", f(R)), ("ghosts.downloads", f(R)),
    ("files.recycle", f(S)), ("files.delete_dirs", f(S)), ("files.reveal", f(R)),
    ("open", Rule::ByArgs), ("tool", Rule::ByArgs),
    ("live", f(R)), ("sensors", f(R)),
    ("pawnio.install", f(S)),
    ("sensors.reset", f(R)), ("hw.cpu", f(R)),
    ("stress.start", f(R)), ("stress.stop", f(R)), ("stress.status", f(R)),
    ("bench.disk", f(R)),
    ("taskbar.get", f(R)), ("taskbar.set", f(S)),
    ("godmode.open", f(R)), ("apps.open", f(R)),
    // note de l'historique de l'application : aucun effet sur le système
    ("journal.add", f(R)),
    ("gpu.restart", f(S)),
    ("open.report", f(R)),
    ("sysint.state", f(R)), ("sysint.get", f(S)), ("sysint.run", f(S)),
    ("display.list", f(R)),
    // CDS_TEST : demande au pilote s'il accepte le mode, sans rien changer
    ("display.test", f(R)), ("display.set", f(S)),
    // ne font que valider ou annuler un essai en attente créé par display.set
    ("display.confirm", f(R)), ("display.revert", f(R)),
    ("display.hdr", f(S)),
    ("usb.tree", f(R)), ("usb.label", f(S)),
    ("winget.list", f(R)), ("winget.install", f(S)), ("winget.upgrades", f(R)), ("winget.upgrade", f(S)), ("winget.upgradeAll", f(S)),
    ("backup.pick", f(R)), ("backup.free", f(R)), ("backup.run", f(S)),
    ("journal.list", f(R)), ("journal.undo", f(S)),
    ("quit", f(R)),
];

/// Scripts `ps` (script, action, classe). Action vide : sans action. Le type de `startup_set` joue le rôle
/// d'action. Absent de la table = refusé : les actions d'annulation (restoredns, restore*, drop…) ne
/// sont jamais appelables par la page, elles ne passent que par le Journal.
pub const PS_TABLE: &[(&str, &str, Class)] = &[
    ("startup", "", R), ("startup_set", "run", S), ("startup_set", "folder", S), ("startup_set", "task", S),
    ("services", "", R), ("service_set", "", S),
    ("processes", "", R), ("processes", "kill", S),
    ("reg", "get", R), ("reg", "set", S),
    ("programs", "", R), ("programs", "stop", S), ("programs", "uninstall", S),
    ("registry", "scan", R), ("registry", "fix", S),
    ("shortcuts", "", R), ("disks", "", R),
    ("restore", "", R), ("restore", "create", S),
    ("system", "", R), ("system", "leftovers", R), ("system", "clearDelivery", S), ("system", "hibernate", S),
    ("apps", "", R), ("apps", "launch", R), ("apps", "stop", S), ("apps", "reset", S), ("apps", "remove", S),
    ("features", "", R), ("features", "set", S),
    ("power", "", R), ("power", "set", S), ("power", "ultimate", S),
    ("repair", "status", R), ("repair", "svc", R),
    // rapport écrit dans le dossier de données de l'application, rien d'autre
    ("repair", "battery", R),
    ("repair", "explorer", S), ("repair", "iconcache", S), ("repair", "wureset", S), ("repair", "storecache", S),
    ("repair", "history", S), ("repair", "godmode", S), ("repair", "spotlight", S),
    ("hwinfo", "", R), ("godmode", "", R),
    ("personal", "broadcast", R), ("personal", "dns", R), ("personal", "setdns", S),
    ("drivers", "", R), ("drivers", "search", R), ("drivers", "install", S),
    ("drvcat", "search", R), ("drvcat", "install", S),
    ("hwplus", "", R), ("games", "", R), ("backup_scan", "", R), ("network", "", R), ("battery", "", R),
];

/// Scripts réservés à l'hôte (sauvegarde, démarrage, winget, commandes dédiées) : jamais appelables par la page.
pub const PS_INTERNAL: &[&str] = &["capture", "webview2", "winget_path", "sysint"];

/// Outils de réparation (`tool`).
pub const TOOLS: &[(&str, Class, K)] = &[
    ("sfc", S, K::ActToolSfc), ("dism_check", R, K::ActToolSfc), ("dism_restore", S, K::ActToolDismRestore),
    ("dism_analyze", R, K::ActToolSfc), ("dism_cleanup", S, K::ActToolDismCleanup),
    ("chkdsk", R, K::ActToolSfc), ("optimize", S, K::ActToolOptimize), ("analyze_disk", R, K::ActToolSfc),
    ("flushdns", S, K::ActToolFlushDns), ("winsock", S, K::ActToolWinsock), ("ipreset", S, K::ActToolIpReset), ("iprenew", S, K::ActToolIpRenew),
];

/// Consoles et outils de Windows que `open` peut lancer (lancement sensible : programme élevé).
pub const OPEN_TOOLS: &[&str] = &["mdsched.exe", "perfmon.exe", "taskschd.msc", "services.msc", "devmgmt.msc", "diskmgmt.msc", "cleanmgr.exe", "msconfig.exe", "rstrui.exe", "SystemPropertiesProtection.exe", "appwiz.cpl", "reliability"];

/// Serveurs DNS proposés par l'interface (liste fermée).
pub const DNS_SERVERS: &[&str] = &["1.1.1.1", "1.0.0.1", "8.8.8.8", "8.8.4.4", "9.9.9.9", "149.112.112.112", "94.140.14.14", "94.140.15.15", "1.1.1.3", "1.0.0.3"];

/// Clés Run gérées : (ruche, sous-clé, nom de la clé StartupApproved).
pub const RUN_KEYS: &[(&str, &str, &str)] = &[
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Run"),
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", "Run"),
    ("HKLM", "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", "Run32"),
];

/// Parents des entrées orphelines supprimables (clés entières) et valeurs orphelines (Run, SharedDLLs, StartupApproved).
const ORPHAN_KEY_PARENTS: &[&str] = &[
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
    "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\App Paths",
];
const ORPHAN_VALUE_KEYS: &[&str] = &[
    "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs",
    "HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\SharedDLLs",
    "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
    "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32",
];
const UNINSTALL_ROOTS: &[&str] = &[
    "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\",
    "HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\",
    "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\",
];

/// Résultat de la garde.
#[derive(Debug)]
pub struct Checked {
    pub class: Class,
    /// arguments reconstruits à partir des seuls champs validés
    pub args: Value,
    /// texte de la confirmation (commandes sensibles)
    pub prompt: Option<Prompt>,
}

pub fn class_of_command(cmd: &str) -> Option<Rule> {
    COMMANDS.iter().find(|(c, _)| *c == cmd).map(|(_, r)| *r)
}

type Res<T> = Result<T, String>;
fn bad<T>(what: &str) -> Res<T> {
    Err(format!("argument refusé : {what}"))
}

// ── lecteurs d'arguments ────────────────────────────────────────────────
fn s_req<'a>(a: &'a Value, k: &str) -> Res<&'a str> {
    match a.get(k) {
        Some(Value::String(s)) => Ok(s),
        _ => bad(k),
    }
}
fn s_opt<'a>(a: &'a Value, k: &str) -> Res<Option<&'a str>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        _ => bad(k),
    }
}
fn b_opt(a: &Value, k: &str) -> Res<Option<bool>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => bad(k),
    }
}
fn arr<'a>(a: &'a Value, k: &str, max: usize) -> Res<&'a Vec<Value>> {
    match a.get(k) {
        Some(Value::Array(v)) if v.len() <= max => Ok(v),
        _ => bad(k),
    }
}
fn strings(a: &Value, k: &str, max: usize) -> Res<Vec<String>> {
    arr(a, k, max)?.iter().map(|x| x.as_str().map(String::from).ok_or_else(|| format!("argument refusé : {k}"))).collect()
}
fn no_ctrl(s: &str) -> bool {
    !s.chars().any(|c| c.is_control())
}
/// Texte libre qui ne sert qu'à l'Historique : nettoyé et borné, jamais montré dans la confirmation.
pub fn note_text(s: &str, max: usize) -> String {
    crate::confirm_text::clean(s, max)
}

pub fn valid_service_name(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 256 && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.- ".contains(c))
}
pub fn valid_package_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 128 && b[0].is_ascii_alphanumeric() && b.iter().all(|c| c.is_ascii_alphanumeric() || b".+_-".contains(c))
}
fn valid_guid(s: &str) -> bool {
    s.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}
fn valid_ident(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}
/// Nom de sous-clé du registre : pas de `\\`, pas de caractère de contrôle.
fn valid_keyname(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 255 && no_ctrl(s) && !s.contains('\\')
}
fn valid_component(s: &str, max: usize) -> bool {
    !s.is_empty() && s.chars().count() <= max && no_ctrl(s) && !s.chars().any(|c| "\\/:*?\"<>|".contains(c))
}

/// Syntaxe d'un chemin absolu ordinaire : lettre de lecteur, pas de UNC, de `\\?\`, de flux ADS (`:`),
/// de `/`, de `.` ou `..`, de joker, de composant se terminant par un point ou une espace.
pub fn plain_path_syntax(p: &str) -> Res<()> {
    let b = p.as_bytes();
    if p.len() > 4096 || b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return bad("chemin absolu avec lettre de lecteur requis");
    }
    if p.chars().any(|c| c.is_control() || "/*?<>|\"".contains(c)) || p[2..].contains(':') {
        return bad("caractère interdit dans le chemin");
    }
    let rest = p[3..].trim_end_matches('\\');
    if rest.is_empty() {
        return Ok(());
    }
    for comp in rest.split('\\') {
        if comp.is_empty() || comp == "." || comp == ".." || comp.ends_with('.') || comp.ends_with(' ') {
            return bad("composant de chemin interdit");
        }
    }
    Ok(())
}

/// Chemin utilisable par une action de fichiers : syntaxe, réel (ni jonction, ni lien, ni nom court),
/// et hors des dossiers protégés.
pub fn safe_target(p: &str) -> Res<()> {
    plain_path_syntax(p)?;
    let path = Path::new(p);
    if host::is_protected_path(path) {
        return Err("un des éléments est un dossier système protégé".into());
    }
    if !host::path_is_direct(path) {
        return bad("chemin introuvable, jonction ou lien refusé");
    }
    Ok(())
}

fn path_items(v: &[String]) -> Vec<Item> {
    v.iter().map(|p| Item::Plain(p.clone())).collect()
}

fn word_start(v: &str) -> Res<K> {
    Ok(match v {
        "auto" => K::WAuto,
        "delayed-auto" => K::WDelayed,
        "demand" => K::WManual,
        "disabled" => K::WOff,
        _ => return bad("start"),
    })
}

// ── point d'entrée ──────────────────────────────────────────────────────
pub fn check(cmd: &str, a: &Value) -> Res<Checked> {
    let Some(rule) = class_of_command(cmd) else {
        return Err(format!("commande inconnue : {cmd}"));
    };
    match rule {
        Rule::Fixed(c) => fixed(cmd, c, a),
        Rule::ByArgs => match cmd {
            "ps" => check_ps(a),
            "tool" => check_tool(a),
            "open" => check_open(a),
            _ => Err(format!("commande inconnue : {cmd}")),
        },
    }
}

fn ro(a: &Value) -> Res<Checked> {
    Ok(Checked { class: R, args: a.clone(), prompt: None })
}
fn sens(args: Value, prompt: Prompt) -> Res<Checked> {
    Ok(Checked { class: S, args, prompt: Some(prompt) })
}

fn fixed(cmd: &str, c: Class, a: &Value) -> Res<Checked> {
    if c == R {
        if cmd == "files.reveal" {
            let p = s_req(a, "path")?;
            plain_path_syntax(p)?;
        }
        return ro(a);
    }
    match cmd {
        "update.install" => sens(json!({}), Prompt::new(K::ActUpdateInstall)),
        "plan.set" => {
            let f = s_req(a, "freq")?;
            if !["off", "daily", "weekly", "monthly"].contains(&f) {
                return bad("freq");
            }
            sens(json!({ "freq": f }), Prompt::new(K::ActPlanSet).text(K::LMode, f))
        }
        "report.save" => {
            let h = s_req(a, "html")?;
            if h.len() > 4 << 20 {
                return bad("html");
            }
            sens(json!({ "html": h }), Prompt::new(K::ActReportSave))
        }
        "clean.run" => {
            let ids = strings(a, "ids", 64)?;
            let known = host::clean_cats();
            let mut seen: Vec<String> = Vec::new();
            let mut items = Vec::new();
            for i in ids {
                let Some((_, label)) = known.iter().find(|(id, _)| *id == i) else { return bad("catégorie de nettoyage inconnue") };
                if !seen.contains(&i) {
                    items.push(Item::Plain(label.to_string()));
                    seen.push(i);
                }
            }
            if seen.is_empty() {
                return bad("ids");
            }
            sens(json!({ "ids": seen }), Prompt::new(K::ActCleanRun).list(K::LCategories, items))
        }
        "tree.recycle" | "files.recycle" | "files.delete_dirs" => {
            let paths = strings(a, "paths", 20000)?;
            if paths.is_empty() {
                return Err("rien à supprimer".into());
            }
            for p in &paths {
                safe_target(p)?;
            }
            let (act, note) = match cmd {
                "files.delete_dirs" => (K::ActDeleteDirs, None),
                _ => (K::ActRecycle, Some(K::WNoteDeleteRecycle)),
            };
            let mut pr = Prompt::new(act).list(K::LItems, path_items(&paths));
            if paths.len() > crate::confirm_text::LIST_SHOWN {
                pr = pr.note(K::WNoteNotListed);
            }
            if let Some(n) = note {
                pr = pr.note(n);
            }
            let mut out = json!({ "paths": paths });
            if cmd == "files.recycle" {
                out["what"] = json!(note_text(s_opt(a, "what")?.unwrap_or("éléments"), 60));
            }
            if cmd == "tree.recycle" {
                out["ids"] = a.get("ids").cloned().unwrap_or(json!([]));
            }
            sens(out, pr)
        }
        "tree.export" => {
            let name = s_opt(a, "name")?.unwrap_or("Analyse disque");
            let mut out = a.clone();
            out["name"] = json!(note_text(name, 80));
            sens(out, Prompt::new(K::ActTreeExport))
        }
        "pawnio.install" => sens(json!({}), Prompt::new(K::ActPawnIo).text(K::LPackage, "namazso.PawnIO")),
        "gpu.restart" => sens(json!({}), Prompt::new(K::ActGpuRestart)),
        "taskbar.set" => {
            let c = a.get("config").ok_or("argument refusé : config")?;
            let modes = ["normal", "clear", "blur", "acrylic", "color"];
            let mode = s_opt(c, "mode")?.unwrap_or("normal");
            let color = s_opt(c, "color")?.unwrap_or("#00000040");
            let max = s_opt(c, "maximized")?.unwrap_or("");
            let hex = |s: &str| s.starts_with('#') && [7, 9].contains(&s.len()) && s[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !modes.contains(&mode) || !hex(color) || !(max.is_empty() || modes.contains(&max)) {
                return bad("config");
            }
            sens(json!({ "config": { "mode": mode, "color": color, "maximized": max } }), Prompt::new(K::ActTaskbar).text(K::LMode, mode))
        }
        "sysint.get" => {
            let files = strings(a, "files", 100)?;
            if files.is_empty() || !files.iter().all(|f| crate::sysint_table::allowed(f)) {
                return Err("outil inconnu".into());
            }
            let items = files.iter().map(|f| Item::Plain(f.clone())).collect();
            sens(json!({ "files": files }), Prompt::new(K::ActSysintGet).list(K::LTool, items))
        }
        "sysint.run" => {
            let o = a.as_object().ok_or("argument refusé : objet attendu")?;
            for k in o.keys() {
                if !["file", "gui", "eula", "preset"].contains(&k.as_str()) {
                    return Err(format!("argument refusé : {k} (les arguments libres sont supprimés ; utilisez un préréglage)"));
                }
            }
            let file = s_req(a, "file")?;
            let Some(is_gui) = crate::sysint_table::is_gui(file) else { return Err("outil inconnu".into()) };
            let gui = b_opt(a, "gui")?.unwrap_or(false);
            let eula = b_opt(a, "eula")?.unwrap_or(true);
            let preset = s_opt(a, "preset")?;
            if gui != is_gui {
                return bad("gui");
            }
            let mut pr = Prompt::new(K::ActSysintRun).text(K::LTool, file);
            if gui {
                if preset.is_some() {
                    return bad("preset");
                }
            } else {
                let id = preset.ok_or("argument refusé : préréglage requis")?;
                let args = crate::sysint_table::preset(file, id).ok_or("argument refusé : préréglage inconnu")?;
                pr = pr.text(K::LPreset, format!("{id} ({args})"));
            }
            sens(json!({ "file": file, "gui": gui, "eula": eula, "preset": preset }), pr)
        }
        "display.set" | "display.hdr" => {
            let dev = s_req(a, "device")?;
            let ok = dev.strip_prefix("\\\\.\\DISPLAY").is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit()));
            if !ok {
                return bad("device");
            }
            if cmd == "display.hdr" {
                let on = b_opt(a, "on")?.unwrap_or(false);
                return sens(json!({ "device": dev, "on": on }), Prompt::new(K::ActHdr).text(K::LDisplay, dev).word(K::LHdr, if on { K::WOn } else { K::WOff }));
            }
            let n = |k: &str, max: u64| a.get(k).and_then(|v| v.as_u64()).filter(|v| (1..=max).contains(v)).ok_or(format!("argument refusé : {k}"));
            let (w, h, hz) = (n("width", 20000)?, n("height", 20000)?, n("hz", 2000)?);
            sens(json!({ "device": dev, "width": w, "height": h, "hz": hz }), Prompt::new(K::ActDisplaySet).text(K::LDisplay, dev).text(K::LResolution, format!("{w} × {h} · {hz} Hz")))
        }
        "usb.label" => {
            let id = s_req(a, "id")?;
            let label = s_req(a, "label")?;
            if id.is_empty() || id.len() > 300 || !no_ctrl(id) || label.chars().count() > 64 || !no_ctrl(label) {
                return bad("label");
            }
            sens(json!({ "id": id, "label": label }), Prompt::new(K::ActUsbLabel).text(K::LName, id).text(K::LLabel, label))
        }
        "winget.install" | "winget.upgrade" => {
            let id = s_req(a, "id")?;
            if !valid_package_id(id) {
                return Err("identifiant de paquet invalide".into());
            }
            let name = note_text(s_opt(a, "name")?.unwrap_or(id), 100);
            let act = if cmd == "winget.install" { K::ActWingetInstall } else { K::ActWingetUpgrade };
            sens(json!({ "id": id, "name": name }), Prompt::new(act).text(K::LPackage, id))
        }
        "winget.upgradeAll" => {
            let pending = host::winget_pending().map_err(|e| format!("liste des mises à jour indisponible : {e}"))?;
            if pending.iter().any(|i| !valid_package_id(i)) {
                return bad("liste winget");
            }
            if pending.is_empty() {
                return Err("aucune mise à jour disponible".into());
            }
            let items = pending.iter().map(|i| Item::Plain(i.clone())).collect();
            sens(json!({ "ids": pending }), Prompt::new(K::ActWingetUpgradeAll).list(K::LPackage, items))
        }
        "backup.run" => check_backup(a),
        "journal.undo" => {
            let id = a.get("id").and_then(|v| v.as_u64()).ok_or("argument refusé : id")?;
            let mut pr = Prompt::new(K::ActUndo).text(K::LId, id.to_string());
            if let Some((script, desc)) = host::journal_entry(id) {
                pr = pr.text(K::LScript, script);
                if let Some(d) = desc {
                    pr = pr.text(K::LDescription, d);
                }
            }
            sens(json!({ "id": id }), pr)
        }
        _ => Err(format!("commande inconnue : {cmd}")),
    }
}

fn check_backup(a: &Value) -> Res<Checked> {
    let dest = s_req(a, "dest")?;
    plain_path_syntax(dest)?;
    let items = arr(a, "items", 500)?;
    let mut clean_items = Vec::new();
    let mut shown = Vec::new();
    for it in items {
        let p = it.get("path").and_then(|v| v.as_str()).ok_or("argument refusé : items")?;
        plain_path_syntax(p)?;
        let label = note_text(it.get("label").and_then(|v| v.as_str()).unwrap_or("Dossier"), 80);
        clean_items.push(json!({ "label": label, "path": p }));
        shown.push(p.to_string());
    }
    let download = strings(a, "download", 100)?;
    if download.iter().any(|d| !valid_package_id(d)) {
        return Err("identifiant de paquet invalide".into());
    }
    let list = |k: &str| -> Res<Value> {
        match a.get(k) {
            None | Some(Value::Null) => Ok(json!([])),
            Some(v @ Value::Array(x)) if x.len() <= 5000 => Ok(v.clone()),
            _ => bad(k),
        }
    };
    let flag = |k: &str, d: bool| b_opt(a, k).map(|v| v.unwrap_or(d));
    let args = json!({
        "dest": dest, "stamp": note_text(s_opt(a, "stamp")?.unwrap_or("sauvegarde"), 40), "items": clean_items, "download": download,
        "captures": flag("captures", false)?, "minimize": flag("minimize", true)?, "skipCaches": flag("skipCaches", true)?,
        "drivers": flag("drivers", false)?, "wifi": flag("wifi", false)?, "programs": list("programs")?, "games": list("games")?,
    });
    let mut pr = Prompt::new(K::ActBackup).text(K::LDestination, dest).list(K::LItems, path_items(&shown));
    if !download.is_empty() {
        pr = pr.list(K::LPackage, download.iter().map(|d| Item::Plain(d.clone())).collect());
    }
    sens(args, pr)
}

// ── tool ─────────────────────────────────────────────────────────────────
fn check_tool(a: &Value) -> Res<Checked> {
    let name = s_req(a, "name")?;
    let Some((_, class, act)) = TOOLS.iter().find(|(n, _, _)| *n == name) else { return Err("outil inconnu".into()) };
    let drive = s_opt(a, "drive")?.unwrap_or("");
    let ok = drive.is_empty() || (drive.len() <= 3 && drive.as_bytes()[0].is_ascii_alphabetic() && ["", ":", ":\\"].contains(&&drive[1..]));
    if !ok {
        return bad("drive");
    }
    let args = json!({ "name": name, "drive": drive });
    if *class == R {
        return Ok(Checked { class: R, args, prompt: None });
    }
    let mut pr = Prompt::new(*act);
    if matches!(name, "optimize") {
        let d = drive.chars().next().map(|c| format!("{}:", c.to_ascii_uppercase())).unwrap_or_else(|| host::system_drive());
        pr = pr.text(K::LDisk, d);
    }
    sens(args, pr)
}

// ── open ─────────────────────────────────────────────────────────────────
fn check_open(a: &Value) -> Res<Checked> {
    let t = s_req(a, "target")?;
    let args = json!({ "target": t });
    if let Some(rest) = t.strip_prefix("ms-settings:") {
        if rest.len() <= 200 && rest.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:?=&%".contains(c)) {
            return Ok(Checked { class: R, args, prompt: None });
        }
    } else if let Some(rest) = t.strip_prefix("https://") {
        if t.len() <= 2000 && !rest.is_empty() && !t.chars().any(|c| c.is_control() || c.is_whitespace() || c == '"') {
            return Ok(Checked { class: R, args, prompt: None });
        }
    } else if OPEN_TOOLS.contains(&t) {
        return sens(args, Prompt::new(K::ActOpenConsole).text(K::LTool, t));
    }
    Err("cible non autorisée".into())
}

// ── ps ───────────────────────────────────────────────────────────────────
fn check_ps(a: &Value) -> Res<Checked> {
    let script = s_req(a, "script")?;
    let args = a.get("args").cloned().unwrap_or(json!({}));
    let args = if args.is_null() { json!({}) } else { args };
    if !args.is_object() {
        return bad("args");
    }
    if PS_INTERNAL.contains(&script) {
        return Err(format!("script réservé à l'application : {script}"));
    }
    let action = if script == "startup_set" { s_opt(&args, "kind")?.unwrap_or("") } else { s_opt(&args, "action")?.unwrap_or("") };
    // `restart`, `start`… sont des champs, pas des actions ; seule la table décide
    let Some((_, _, class)) = PS_TABLE.iter().find(|(s, ac, _)| *s == script && *ac == action) else {
        return Err(format!("action refusée : {script} {action}").trim_end().to_string());
    };
    let (clean, prompt) = ps_args(script, action, &args)?;
    let title = note_text(s_opt(a, "title")?.unwrap_or(script), 200);
    let out = json!({ "script": script, "args": clean, "title": title });
    match class {
        R => Ok(Checked { class: R, args: out, prompt: None }),
        S => Ok(Checked { class: S, args: out, prompt: Some(prompt.ok_or("argument refusé : confirmation impossible")?) }),
    }
}

fn ps_args(script: &str, action: &str, a: &Value) -> Res<(Value, Option<Prompt>)> {
    let with = |v: Value, p: Prompt| Ok((v, Some(p)));
    match (script, action) {
        ("startup", _) => Ok((json!({ "windows": b_opt(a, "windows")?.unwrap_or(false) }), None)),
        ("services" | "shortcuts" | "disks" | "hwinfo" | "godmode" | "hwplus" | "games" | "backup_scan" | "network" | "drivers", "") => Ok((json!({}), None)),
        ("drivers", "search") | ("system", "" | "leftovers") | ("restore", "") | ("power", "") | ("features", "") | ("personal", "broadcast" | "dns") => Ok((json!({ "action": action }), None)),
        ("processes", "") | ("programs", "") | ("registry", "scan") | ("repair", "status" | "battery") => {
            let mut o = json!({ "action": action });
            if script == "repair" && action == "battery" {
                o["admin"] = json!(false);
            }
            Ok((o, None))
        }
        ("battery", _) => Ok((json!({ "admin": b_opt(a, "admin")?.unwrap_or(false) }), None)),
        ("apps", "") => Ok((json!({ "elevated": b_opt(a, "elevated")?.unwrap_or(false) }), None)),
        ("apps", "launch") => {
            let (full, app) = (s_req(a, "full")?, s_req(a, "app")?);
            if !valid_ident(full, 300) || !valid_ident(app, 64) {
                return bad("application");
            }
            Ok((json!({ "action": "launch", "full": full, "app": app }), None))
        }
        ("repair", "svc") => {
            let names = strings(a, "names", 100)?;
            if !names.iter().all(|n| valid_service_name(n)) {
                return bad("names");
            }
            Ok((json!({ "action": "svc", "names": names }), None))
        }
        ("reg", "get") => {
            let items = arr(a, "items", 300)?;
            let mut out = Vec::new();
            for i in items {
                let (p, n) = (s_req(i, "path")?, s_req(i, "name")?);
                if crate::reg_table::find(p, n).is_none() {
                    return bad("valeur du registre hors de la liste gérée");
                }
                out.push(json!({ "path": p, "name": n }));
            }
            Ok((json!({ "action": "get", "items": out }), None))
        }
        ("reg", "set") => {
            let items = arr(a, "items", 64)?;
            if items.is_empty() {
                return bad("items");
            }
            let (mut out, mut shown) = (Vec::new(), Vec::new());
            for i in items {
                let (p, n, ty) = (s_req(i, "path")?, s_req(i, "name")?, s_req(i, "type")?);
                let Some(e) = crate::reg_table::find(p, n) else { return bad("valeur du registre hors de la liste gérée") };
                let v = i.get("value").cloned().unwrap_or(Value::Null);
                let drop = s_opt(i, "dropKey")?.unwrap_or("");
                if ty != e.2 || !crate::reg_table::value_allowed(e, &v) || (!drop.is_empty() && drop != e.4) {
                    return bad("valeur ou type hors de la liste gérée");
                }
                let label = format!("{p}\\{n}");
                shown.push(if v.is_null() { Item::Remove(label) } else { Item::Assign(label, v.to_string()) });
                out.push(json!({ "path": p, "name": n, "type": ty, "value": v, "dropKey": if drop.is_empty() { Value::Null } else { json!(drop) } }));
            }
            with(json!({ "action": "set", "items": out }), Prompt::new(K::ActRegistrySet).list(K::LKeys, shown).note(K::WNoteUndo))
        }
        ("service_set", _) => {
            let name = s_req(a, "name")?;
            if !valid_service_name(name) {
                return bad("name");
            }
            if !host::service_exists(name) {
                return Err(format!("Service introuvable : {name}"));
            }
            let restart = b_opt(a, "restart")?.unwrap_or(false);
            let (stop, run) = (b_opt(a, "stop")?.unwrap_or(false), b_opt(a, "run")?.unwrap_or(false));
            let start = s_opt(a, "start")?;
            if !restart && !stop && !run && start.is_none() {
                return bad("aucune opération");
            }
            let mut pr = Prompt::new(K::ActService).text(K::LService, name);
            let mut o = Map::new();
            o.insert("name".into(), json!(name));
            if let Some(s) = start {
                pr = pr.word(K::LStartup, word_start(s)?);
                o.insert("start".into(), json!(s));
            }
            if restart {
                pr = pr.word(K::LOperation, K::WRestart);
                o.insert("restart".into(), json!(true));
            }
            if stop {
                pr = pr.word(K::LOperation, K::WStop);
                o.insert("stop".into(), json!(true));
            }
            if run {
                pr = pr.word(K::LOperation, K::WStart);
                o.insert("run".into(), json!(true));
            }
            with(Value::Object(o), pr)
        }
        ("startup_set", kind) => startup_set(kind, a),
        ("processes", "kill") => {
            let n = s_req(a, "name")?;
            if !valid_component(n, 128) {
                return bad("name");
            }
            with(json!({ "action": "kill", "name": n }), Prompt::new(K::ActProcessKill).text(K::LName, n))
        }
        ("programs", act @ ("stop" | "uninstall")) => {
            let key = s_req(a, "key")?;
            let rest = UNINSTALL_ROOTS.iter().find_map(|r| key.strip_prefix(r));
            let ok = rest.is_some_and(valid_keyname);
            if !ok {
                return bad("key");
            }
            let mut pr = Prompt::new(if act == "stop" { K::ActProgramStop } else { K::ActProgramUninstall });
            if let Some(n) = host::uninstall_name(key) {
                pr = pr.text(K::LName, n);
            }
            pr = pr.text(K::LKeys, key);
            with(json!({ "action": act, "key": key }), pr)
        }
        ("registry", "fix") => {
            let items = arr(a, "items", 500)?;
            if items.is_empty() {
                return bad("items");
            }
            let (mut out, mut shown) = (Vec::new(), Vec::new());
            for i in items {
                let key = s_req(i, "key")?;
                if !no_ctrl(key) || key.len() > 600 {
                    return bad("key");
                }
                match s_opt(i, "value")? {
                    Some(v) if !v.is_empty() => {
                        if !ORPHAN_VALUE_KEYS.contains(&key) || v.len() > 32767 || !no_ctrl(v) {
                            return bad("valeur orpheline hors liste");
                        }
                        out.push(json!({ "key": key, "value": v }));
                        shown.push(Item::Remove(format!("{key}\\{v}")));
                    }
                    _ => {
                        let child = ORPHAN_KEY_PARENTS.iter().find_map(|p| key.strip_prefix(&format!("{p}\\")));
                        if !child.is_some_and(valid_keyname) {
                            return bad("clé orpheline hors liste");
                        }
                        out.push(json!({ "key": key }));
                        shown.push(Item::Remove(key.to_string()));
                    }
                }
            }
            with(json!({ "action": "fix", "items": out }), Prompt::new(K::ActRegistryClean).list(K::LKeys, shown).note(K::WNoteUndo))
        }
        ("restore", "create") => {
            let d = note_text(s_opt(a, "description")?.unwrap_or("Boîte à outils"), 100);
            let enable = b_opt(a, "enable")?.unwrap_or(false);
            let mut pr = Prompt::new(K::ActRestorePoint);
            if enable {
                pr = pr.note(K::WNoteProtection);
            }
            with(json!({ "action": "create", "description": d, "enable": enable }), pr)
        }
        ("system", "clearDelivery") => with(json!({ "action": "clearDelivery" }), Prompt::new(K::ActClearDelivery)),
        ("system", "hibernate") => {
            let on = b_opt(a, "on")?.unwrap_or(false);
            with(json!({ "action": "hibernate", "on": on }), Prompt::new(K::ActHibernate).word(K::LMode, if on { K::WOn } else { K::WOff }))
        }
        ("apps", act @ ("stop" | "reset")) => {
            let full = s_req(a, "full")?;
            if !valid_ident(full, 300) {
                return bad("full");
            }
            let title = note_text(s_opt(a, "title")?.unwrap_or(""), 100);
            let pr = Prompt::new(if act == "stop" { K::ActAppStop } else { K::ActAppReset }).text(K::LPackage, full);
            with(json!({ "action": act, "full": full, "title": title }), pr)
        }
        ("apps", "remove") => {
            let items = strings(a, "items", 200)?;
            if items.is_empty() || !items.iter().all(|i| valid_ident(i, 300)) {
                return bad("items");
            }
            with(json!({ "action": "remove", "items": items }), Prompt::new(K::ActAppRemove).list(K::LPackage, path_items(&items)))
        }
        ("features", "set") => {
            let n = s_req(a, "name")?;
            if !valid_ident(n, 128) {
                return bad("name");
            }
            let on = b_opt(a, "on")?.unwrap_or(false);
            with(json!({ "action": "set", "name": n, "on": on }), Prompt::new(K::ActFeature).text(K::LFeature, n).word(K::LMode, if on { K::WOn } else { K::WOff }))
        }
        ("power", "set") => {
            let g = s_req(a, "guid")?;
            if !valid_guid(g) {
                return bad("guid");
            }
            with(json!({ "action": "set", "guid": g }), Prompt::new(K::ActPower).text(K::LPlan, g))
        }
        ("power", "ultimate") => with(json!({ "action": "ultimate" }), Prompt::new(K::ActPowerUltimate)),
        ("repair", act) => {
            let k = match act {
                "explorer" => K::ActExplorer,
                "iconcache" => K::ActIconCache,
                "wureset" => K::ActWuReset,
                "storecache" => K::ActStoreCache,
                "history" => K::ActHistory,
                "godmode" => K::ActGodMode,
                _ => K::ActSpotlight,
            };
            let mut o = json!({ "action": act });
            if act == "godmode" && b_opt(a, "remove")?.unwrap_or(false) {
                o["remove"] = json!(true);
            }
            with(o, Prompt::new(k))
        }
        ("personal", "setdns") => {
            let ad = arr(a, "adapters", 16)?;
            let adapters: Vec<u64> = ad.iter().map(|v| v.as_u64().filter(|n| *n < 100_000).ok_or("argument refusé : adapters".to_string())).collect::<Res<_>>()?;
            if adapters.is_empty() {
                return bad("adapters");
            }
            let servers = strings(a, "servers", 4)?;
            if !servers.iter().all(|s| DNS_SERVERS.contains(&s.as_str())) {
                return bad("serveur DNS hors de la liste proposée");
            }
            let mut pr = Prompt::new(K::ActDns).text(K::LAdapters, adapters.iter().map(u64::to_string).collect::<Vec<_>>().join(", "));
            pr = if servers.is_empty() { pr.word(K::LDns, K::WAutomatic) } else { pr.text(K::LDns, servers.join(", ")) };
            with(json!({ "action": "setdns", "adapters": adapters, "servers": servers }), pr)
        }
        ("drivers", "install") => {
            let ids = strings(a, "ids", 50)?;
            if ids.is_empty() || !ids.iter().all(|i| valid_guid(i)) {
                return bad("ids");
            }
            with(json!({ "action": "install", "ids": ids }), Prompt::new(K::ActDriversUpdate).list(K::LId, path_items(&ids)))
        }
        ("drvcat", "search") => {
            let ids = strings(a, "hwids", 20)?;
            let ok = |s: &String| !s.is_empty() && s.len() <= 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || "\\&._-{}".contains(c));
            if !ids.iter().all(ok) {
                return bad("hwids");
            }
            Ok((json!({ "action": "search", "hwids": ids }), None))
        }
        ("drvcat", "install") => {
            let id = s_req(a, "id")?;
            if !valid_guid(id) {
                return bad("id");
            }
            with(json!({ "action": "install", "id": id }), Prompt::new(K::ActDriverCatalog).text(K::LId, id))
        }
        _ => bad("script"),
    }
}

fn valid_task_path(p: &str) -> bool {
    p.starts_with('\\') && p.ends_with('\\') && p.len() <= 400 && no_ctrl(p) && p.split('\\').filter(|c| !c.is_empty()).all(|c| valid_component(c, 255) && c != "." && c != "..")
}

fn startup_set(kind: &str, a: &Value) -> Res<(Value, Option<Prompt>)> {
    let delete = match (s_opt(a, "action")?, b_opt(a, "enable")?) {
        (Some("delete"), None) => true,
        (None, Some(_)) => false,
        _ => return bad("enable ou action=delete"),
    };
    let enable = b_opt(a, "enable")?.unwrap_or(false);
    let op = if delete { K::WDelete } else if enable { K::WEnable } else { K::WDisable };
    let hive = if kind == "task" { "" } else { s_req(a, "hive")? };
    let mut o = Map::new();
    o.insert("kind".into(), json!(kind));
    if delete {
        o.insert("action".into(), json!("delete"));
    } else {
        o.insert("enable".into(), json!(enable));
    }
    let mut pr = Prompt::new(K::ActStartup);
    match kind {
        "run" => {
            let (key, ap, name) = (s_req(a, "key")?, s_req(a, "ap")?, s_req(a, "name")?);
            if !RUN_KEYS.iter().any(|(h, k, p)| *h == hive && *k == key && *p == ap) || name.is_empty() || name.len() > 260 || !no_ctrl(name) {
                return bad("entrée de démarrage");
            }
            for (k, v) in [("hive", hive), ("key", key), ("ap", ap), ("name", name)] {
                o.insert(k.into(), json!(v));
            }
            pr = pr.word(K::LKind, K::WRun).text(K::LName, name).text(K::LLocation, format!("{hive}\\{key}"));
        }
        "folder" => {
            let path = s_req(a, "path")?;
            plain_path_syntax(path)?;
            let p = Path::new(path);
            let parent = path.rsplit_once('\\').map(|(d, _)| d.trim_end_matches('\\').to_lowercase()).unwrap_or_default();
            if !["HKCU", "HKLM"].contains(&hive) || !host::startup_dirs().iter().any(|d| d.trim_end_matches('\\').to_lowercase() == parent) || !host::path_is_direct(p) {
                return bad("fichier hors des dossiers Démarrage");
            }
            o.insert("hive".into(), json!(hive));
            o.insert("path".into(), json!(path));
            pr = pr.word(K::LKind, K::WFolder).text(K::LLocation, path);
        }
        _ => {
            let (tp, name) = (s_req(a, "taskPath")?, s_req(a, "name")?);
            if !valid_task_path(tp) || !valid_component(name, 255) {
                return bad("tâche planifiée");
            }
            o.insert("taskPath".into(), json!(tp));
            o.insert("name".into(), json!(name));
            pr = pr.word(K::LKind, K::WTask).text(K::LName, name).text(K::LLocation, tp);
        }
    }
    pr = pr.word(K::LOperation, op);
    Ok((Value::Object(o), Some(pr)))
}
