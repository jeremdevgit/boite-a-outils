use ameliorations::confirm_text::{render, tr, K};
use ameliorations::guard::*;
use serde_json::{json, Value};

fn ok(cmd: &str, a: Value) -> Checked {
    check(cmd, &a).unwrap_or_else(|e| panic!("{cmd} {a} : {e}"))
}
fn refused(cmd: &str, a: Value) -> String {
    match check(cmd, &a) {
        Ok(c) => panic!("{cmd} {a} aurait dû être refusé ({c:?})"),
        Err(e) => e,
    }
}
fn ps(script: &str, args: Value) -> Value {
    json!({ "script": script, "args": args })
}
const LONG: &str = "C:\\Users\\u\\Documents\\x.txt";

#[test]
fn unknown_command_is_refused() {
    assert!(refused("rm.all", json!({})).contains("commande inconnue"));
    assert!(refused("", json!({})).contains("commande inconnue"));
    assert!(class_of_command("ps").is_some());
}

#[test]
fn table_has_no_duplicates() {
    for (i, (c, _)) in COMMANDS.iter().enumerate() {
        assert!(COMMANDS.iter().skip(i + 1).all(|(d, _)| d != c), "{c} deux fois");
    }
    for (i, (s, a, _)) in PS_TABLE.iter().enumerate() {
        assert!(PS_TABLE.iter().skip(i + 1).all(|(s2, a2, _)| (s2, a2) != (s, a)), "{s} {a} deux fois");
    }
}

#[test]
fn read_only_and_sensitive_classes() {
    assert_eq!(ok("info", json!({})).class, Class::ReadOnly);
    assert_eq!(ok("ps", ps("services", json!({}))).class, Class::ReadOnly);
    let c = ok("ps", ps("service_set", json!({ "name": "Spooler", "stop": true })));
    assert_eq!(c.class, Class::Sensitive);
    assert!(c.prompt.is_some());
    assert_eq!(ok("tool", json!({ "name": "chkdsk", "drive": "C:" })).class, Class::ReadOnly);
    assert_eq!(ok("tool", json!({ "name": "sfc" })).class, Class::Sensitive);
    assert_eq!(ok("open", json!({ "target": "ms-settings:storagesense" })).class, Class::ReadOnly);
    assert_eq!(ok("open", json!({ "target": "services.msc" })).class, Class::Sensitive);
    assert_eq!(ok("open", json!({ "target": "reliability" })).class, Class::Sensitive);
}

#[test]
fn sensitive_ps_actions_all_need_a_prompt() {
    for (s, a, c) in PS_TABLE {
        if *c == Class::Sensitive {
            // sans arguments valides, jamais accepté tacitement
            assert!(check("ps", &ps(s, json!({ "action": a, "kind": a }))).map(|c| c.prompt.is_some()).unwrap_or(true), "{s} {a}");
        }
    }
}

#[test]
fn page_cannot_call_internal_or_undo_actions() {
    for s in PS_INTERNAL {
        assert!(refused("ps", ps(s, json!({ "action": "get", "files": ["PsExec64.exe"] }))).contains("réservé"));
    }
    assert!(refused("ps", ps("capture", json!({ "dir": "C:\\x" }))).contains("réservé"));
    assert!(refused("ps", ps("personal", json!({ "action": "restoredns", "items": [] }))).contains("refusée"));
    assert!(refused("ps", ps("registry", json!({ "action": "restore", "files": ["x.reg"] }))).contains("refusée"));
    assert!(refused("ps", ps("startup_set", json!({ "kind": "restoreFile", "from": "C:\\a", "to": "C:\\b" }))).contains("refusée"));
    assert!(refused("ps", ps("power", json!({ "action": "drop", "guid": "x" }))).contains("refusée"));
    assert!(refused("ps", ps("nouveau", json!({}))).contains("refusée"));
}

#[test]
fn service_arguments_are_closed() {
    assert!(check("ps", &ps("service_set", json!({ "name": "Spooler", "start": "disabled", "stop": true, "run": false }))).is_ok());
    refused("ps", ps("service_set", json!({ "name": "Spooler", "start": "boot" })));
    refused("ps", ps("service_set", json!({ "name": "Spooler\\..", "stop": true })));
    refused("ps", ps("service_set", json!({ "name": "Absent", "stop": true })));
    refused("ps", ps("service_set", json!({ "name": "Spooler" })));
    refused("ps", ps("service_set", json!({ "name": "Spooler", "stop": "yes" })));
    refused("ps", ps("service_set", json!({ "name": "a".repeat(257), "stop": true })));
    // le champ `undo` (qui contourne la liste des services protégés) n'est jamais transmis
    let c = ok("ps", ps("service_set", json!({ "name": "Spooler", "stop": true, "undo": true })));
    assert!(c.args["args"].get("undo").is_none());
}

#[test]
fn registry_is_limited_to_managed_values() {
    let good = json!({ "action": "set", "items": [{ "path": "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "name": "HideFileExt", "type": "DWord", "value": 0 }] });
    assert!(check("ps", &ps("reg", good)).is_ok());
    let item = |p: &str, n: &str, t: &str, v: Value| json!({ "action": "set", "items": [{ "path": p, "name": n, "type": t, "value": v }] });
    let adv = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
    refused("ps", ps("reg", item(adv, "HideFileExt", "DWord", json!(7))));
    refused("ps", ps("reg", item(adv, "HideFileExt", "String", json!(0))));
    refused("ps", ps("reg", item(adv, "Autre", "DWord", json!(0))));
    refused("ps", ps("reg", item("HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", "x", "String", json!("C:\\evil.exe"))));
    let wu = "HKLM:\\SOFTWARE\\Microsoft\\WindowsUpdate\\UX\\Settings";
    assert!(check("ps", &ps("reg", item(wu, "PauseUpdatesExpiryTime", "String", json!("2026-12-31T10:00:00Z")))).is_ok());
    refused("ps", ps("reg", item(wu, "PauseUpdatesExpiryTime", "String", json!("demain"))));
}

#[test]
fn startup_entries_are_identified() {
    let run = json!({ "kind": "run", "hive": "HKCU", "key": "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "ap": "Run", "name": "App", "enable": false, "command": "libre" });
    let c = ok("ps", ps("startup_set", run.clone()));
    assert!(c.args["args"].get("command").is_none());
    let mut other = run.clone();
    other["key"] = json!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce");
    refused("ps", ps("startup_set", other));
    let mut both = run.clone();
    both["action"] = json!("delete");
    refused("ps", ps("startup_set", both));
    ok("ps", ps("startup_set", json!({ "kind": "task", "taskPath": "\\Vendor\\", "name": "Updater", "action": "delete" })));
    refused("ps", ps("startup_set", json!({ "kind": "task", "taskPath": "Vendor", "name": "x", "enable": true })));
    let dir = "C:\\Users\\u\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup";
    ok("ps", ps("startup_set", json!({ "kind": "folder", "hive": "HKCU", "path": format!("{dir}\\a.lnk"), "enable": true })));
    refused("ps", ps("startup_set", json!({ "kind": "folder", "hive": "HKCU", "path": "C:\\Users\\u\\Desktop\\a.lnk", "enable": true })));
}

#[test]
fn paths_are_plain_absolute() {
    assert!(plain_path_syntax(LONG).is_ok());
    for p in ["relatif\\x", "\\\\srv\\share\\x", "\\\\?\\C:\\x", "C:\\x:flux", "C:\\a\\..\\b", "C:\\a\\.\\b", "C:/x", "C:\\a\\*.txt", "C:\\Windows.\\x", "C:\\a\\\\b", "C:\\a\u{0}b", "C:\\a\nb", "", "C:"] {
        assert!(plain_path_syntax(p).is_err(), "{p:?}");
    }
    for cmd in ["files.recycle", "files.delete_dirs"] {
        assert!(check(cmd, &json!({ "paths": [LONG] })).is_ok());
        refused(cmd, json!({ "paths": ["C:\\Windows\\System32"] }));
        refused(cmd, json!({ "paths": ["C:\\"] }));
        refused(cmd, json!({ "paths": [] }));
        refused(cmd, json!({ "paths": [LONG, "\\\\srv\\x\\y"] }));
        refused(cmd, json!({}));
    }
    refused("files.reveal", json!({ "path": "\\\\srv\\x" }));
}

#[test]
fn grouped_actions_get_one_prompt_listing_everything() {
    let paths: Vec<String> = (0..12).map(|i| format!("C:\\Users\\u\\f{i}.txt")).collect();
    let c = ok("files.recycle", json!({ "paths": paths }));
    let (_, body) = render(c.prompt.as_ref().unwrap(), 0);
    assert!(body.contains("f0.txt") && body.contains("f4.txt") && !body.contains("f5.txt"), "{body}");
    assert!(body.contains("(12)") && body.contains("7 autre"));
    let c = ok("clean.run", json!({ "ids": ["temp_user", "wer", "temp_user"] }));
    assert_eq!(c.args["ids"], json!(["temp_user", "wer"]));
    refused("clean.run", json!({ "ids": ["../x"] }));
    refused("clean.run", json!({ "ids": [] }));
    let c = ok("winget.upgradeAll", json!({}));
    let (_, body) = render(c.prompt.as_ref().unwrap(), 1);
    assert!(body.contains("Vendor.App") && body.contains("Other.Tool"));
}

#[test]
fn winget_ids_are_closed() {
    for id in ["Vendor.App", "Microsoft.VisualStudioCode", "7zip.7zip", "A"] {
        assert!(check("winget.install", &json!({ "id": id, "name": "x" })).is_ok(), "{id}");
    }
    for id in ["", "-h", ".x", "a b", "a;b", "a&b", "--source=evil", &"a".repeat(129), "é"] {
        refused("winget.install", json!({ "id": id }));
        refused("winget.upgrade", json!({ "id": id }));
    }
    refused("winget.install", json!({ "id": "A.B", "options": "--source x" }).as_object().map(|_| json!({ "id": "-x" })).unwrap());
}

#[test]
fn sysint_free_arguments_and_psexec_are_refused() {
    let e = refused("sysint.run", json!({ "file": "pslist64.exe", "args": "-nobanner" }));
    assert!(e.contains("args"));
    refused("sysint.run", json!({ "file": "PsExec64.exe", "gui": false, "preset": "x" }));
    refused("sysint.run", json!({ "file": "PsExec64.exe", "gui": true }));
    refused("sysint.get", json!({ "files": ["PsExec64.exe"] }));
    refused("sysint.run", json!({ "file": "pslist64.exe" }));
    refused("sysint.run", json!({ "file": "pslist64.exe", "preset": "nimporte" }));
    refused("sysint.run", json!({ "file": "pslist64.exe", "gui": true }));
    refused("sysint.run", json!({ "file": "Autoruns64.exe", "gui": true, "preset": "all" }));
    refused("sysint.run", json!({ "file": "procdump64.exe", "preset": "all" }));
    ok("sysint.run", json!({ "file": "pslist64.exe", "preset": "all" }));
    ok("sysint.run", json!({ "file": "Autoruns64.exe", "gui": true }));
    assert!(!ameliorations::sysint_table::allowed("PsExec64.exe") && !ameliorations::sysint_table::allowed("psexec.exe"));
    for (f, _, args) in ameliorations::sysint_table::PRESETS {
        assert!(ameliorations::sysint_table::allowed(f) && ameliorations::sysint_table::is_gui(f) == Some(false));
        assert!(!args.contains(['&', '|', ';', '>', '<', '"']), "{f}");
        assert!(!args.to_lowercase().contains("-s cmd"), "{f} {args}");
    }
}

#[test]
fn open_targets_stay_closed() {
    refused("open", json!({ "target": "cmd.exe" }));
    refused("open", json!({ "target": "C:\\x.exe" }));
    refused("open", json!({ "target": "http://x.y" }));
    refused("open", json!({ "target": "ms-settings:a b" }));
    refused("open", json!({ "target": "ms-settings:\"x" }));
    refused("open", json!({ "target": "https://a b" }));
    ok("open", json!({ "target": "https://learn.microsoft.com/x" }));
    refused("tool", json!({ "name": "format" }));
    refused("tool", json!({ "name": "chkdsk", "drive": "C: /f" }));
    refused("godmode", json!({}));
}

#[test]
fn dns_servers_come_from_the_list() {
    ok("ps", ps("personal", json!({ "action": "setdns", "adapters": [3], "servers": ["1.1.1.1", "1.0.0.1"] })));
    ok("ps", ps("personal", json!({ "action": "setdns", "adapters": [3], "servers": [] })));
    refused("ps", ps("personal", json!({ "action": "setdns", "adapters": [3], "servers": ["6.6.6.6"] })));
    refused("ps", ps("personal", json!({ "action": "setdns", "adapters": [], "servers": [] })));
}

#[test]
fn prompts_are_translated_clean_and_free_of_page_text() {
    let c = ok("ps", ps("service_set", json!({ "name": "Spooler", "start": "disabled" })));
    let mut c2 = check("ps", &json!({ "script": "service_set", "title": "Mise à jour \u{202e}OK\nAutoriser", "args": { "name": "Spooler", "stop": true } })).unwrap();
    for lang in 0..8 {
        let (t, b) = render(c.prompt.as_ref().unwrap(), lang);
        assert!(!t.is_empty() && b.contains("Spooler"));
        assert!(b.contains(tr(K::Question, lang)));
    }
    let (_, b) = render(c2.prompt.take().as_ref().unwrap(), 0);
    assert!(!b.contains("Mise à jour") && !b.contains('\u{202e}'), "{b}");
    assert_ne!(tr(K::Title, 0), tr(K::Title, 1));
    // le titre libre n'est gardé que nettoyé, pour l'Historique
    assert!(!c2.args["title"].as_str().unwrap().contains(['\u{202e}', '\n']));
}

#[test]
fn clean_text_removes_controls_bidi_and_truncates() {
    use ameliorations::confirm_text::clean;
    assert_eq!(clean("a\u{0}b\nc\u{202e}d\u{2066}e\u{200b}f", 50), "a b cdef");
    let long = "x".repeat(300);
    let c = clean(&long, 160);
    assert_eq!(c.chars().count(), 161);
    assert!(c.ends_with('…'));
}

#[test]
fn every_sensitive_command_renders_in_8_languages() {
    let samples: Vec<(&str, Value)> = vec![
        ("update.install", json!({})), ("plan.set", json!({ "freq": "daily" })), ("report.save", json!({ "html": "<p>" })),
        ("clean.run", json!({ "ids": ["wer"] })), ("tree.recycle", json!({ "paths": [LONG], "ids": [1] })), ("tree.export", json!({})),
        ("files.recycle", json!({ "paths": [LONG] })), ("files.delete_dirs", json!({ "paths": [LONG] })), ("pawnio.install", json!({})),
        ("taskbar.set", json!({ "config": { "mode": "blur" } })), ("gpu.restart", json!({})), ("sysint.get", json!({ "files": ["pslist64.exe"] })),
        ("sysint.run", json!({ "file": "pslist64.exe", "preset": "all" })), ("display.set", json!({ "device": "\\\\.\\DISPLAY1", "width": 1920, "height": 1080, "hz": 60 })),
        ("display.hdr", json!({ "device": "\\\\.\\DISPLAY1", "on": true })), ("usb.label", json!({ "id": "USB\\x", "label": "Avant" })),
        ("winget.install", json!({ "id": "A.B" })), ("winget.upgrade", json!({ "id": "A.B" })), ("winget.upgradeAll", json!({})),
        ("backup.run", json!({ "dest": "D:\\Sauv", "items": [{ "label": "Docs", "path": LONG }], "download": ["A.B"] })), ("journal.undo", json!({ "id": 3 })),
        ("open", json!({ "target": "perfmon.exe" })), ("tool", json!({ "name": "optimize", "drive": "C" })), ("tool", json!({ "name": "winsock" })),
    ];
    let mut seen: Vec<&str> = vec![];
    for (cmd, a) in samples {
        let c = ok(cmd, a);
        assert_eq!(c.class, Class::Sensitive, "{cmd}");
        seen.push(cmd);
        for lang in 0..8 {
            let (t, b) = render(c.prompt.as_ref().unwrap(), lang);
            assert!(!t.is_empty() && b.len() > 40 && b.lines().count() >= 3, "{cmd} {lang}");
        }
    }
    // toute commande sensible de la table (hors ps/tool/open) a un exemple ci-dessus
    for (c, r) in COMMANDS {
        if *r == Rule::Fixed(Class::Sensitive) {
            assert!(seen.contains(c), "{c} sans exemple");
        }
    }
}
