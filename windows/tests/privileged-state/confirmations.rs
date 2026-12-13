//! Confirmations natives en mode administrateur : réponse automatique « Non » puis « Oui » par le hook de test
//! (fonctionnalité `test-hooks`, jamais dans une version distribuée). Le processus de la CI est élevé.
use super::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn sc(args: &[&str]) -> String {
    let o = win::command(win::system_tool("sc.exe")).args(args).output().unwrap();
    String::from_utf8_lossy(&o.stdout).to_string()
}
fn answer(a: Option<bool>) {
    confirm::hook::answer(a);
    confirm::hook::take();
}
fn plain_temp(tag: &str) -> PathBuf {
    let base = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let base = PathBuf::from(base.to_string_lossy().trim_start_matches(r"\\?\"));
    let dir = base.join(format!("bao-confirm-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn run<T>(cmd: &str, a: &Value, exec: impl FnOnce(&Value) -> Result<T, String>) -> Result<T, String> {
    confirm::guarded_with(true, cmd, a, exec)
}

#[test]
fn process_is_elevated_in_ci() {
    assert!(win::is_elevated(), "ces tests supposent un processus élevé");
}

#[test]
fn service_change_needs_yes() {
    let name = format!("BaoConfirm{}", std::process::id());
    let bin = format!("binPath= {}", win::system_tool("cmd.exe").display());
    sc(&["create", &name, &bin, "start=", "demand"]);
    let a = json!({ "script": "service_set", "args": { "name": name, "start": "disabled" }, "title": "t" });
    // « Non » : refusé et rien n'est modifié
    answer(Some(false));
    let mut called = false;
    let r = run("ps", &a, |c| {
        called = true;
        ps::run("service_set", &c["args"])
    });
    assert_eq!(r.unwrap_err(), guard::CANCELLED);
    assert!(!called);
    assert!(sc(&["qc", &name]).contains("DEMAND_START"));
    let seen = confirm::hook::take();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].contains(&name) && !seen[0].contains("\"t\""), "{}", seen[0]);
    // « Oui » : exécuté
    answer(Some(true));
    let r = run("ps", &a, |c| ps::run("service_set", &c["args"]));
    assert!(r.is_ok(), "{r:?}");
    assert!(sc(&["qc", &name]).contains("DISABLED"));
    assert_eq!(confirm::hook::take().len(), 1);
    // paramètre invalide : refusé AVANT toute confirmation
    let bad = json!({ "script": "service_set", "args": { "name": name, "start": "boot" } });
    assert!(run("ps", &bad, |_| Ok(())).is_err());
    assert!(confirm::hook::take().is_empty());
    sc(&["delete", &name]);
    answer(None);
}

#[test]
fn file_deletion_needs_yes_and_closed_paths() {
    let dir = plain_temp("del");
    let victim = dir.join("vide");
    std::fs::create_dir_all(&victim).unwrap();
    let a = json!({ "paths": [victim.to_string_lossy()] });
    answer(Some(false));
    let r = run("files.delete_dirs", &a, |c| std::fs::remove_dir(c["paths"][0].as_str().unwrap()).map_err(|e| e.to_string()));
    assert_eq!(r.unwrap_err(), guard::CANCELLED);
    assert!(victim.exists());
    answer(Some(true));
    run("files.delete_dirs", &a, |c| std::fs::remove_dir(c["paths"][0].as_str().unwrap()).map_err(|e| e.to_string())).unwrap();
    assert!(!victim.exists());
    // jamais confirmés : chemins relatifs, UNC, ADS, protégés, jonctions
    answer(Some(true));
    let win = win::windows_dir().to_string_lossy().to_string();
    let link = dir.join("jonction");
    let real = dir.join("cible");
    std::fs::create_dir_all(&real).unwrap();
    win::command(win::system_tool("cmd.exe")).args(["/c", "mklink", "/J", &link.to_string_lossy(), &real.to_string_lossy()]).output().unwrap();
    for p in ["rel\\x".to_string(), "\\\\srv\\share\\x".into(), format!("{}:flux", victim.display()), win.clone(), format!("{win}\\System32"), "C:\\".into(), link.to_string_lossy().to_string(), format!("{}\\..\\x", dir.display())] {
        assert!(run("files.recycle", &json!({ "paths": [p] }), |_| Ok(())).is_err(), "{p}");
    }
    assert!(confirm::hook::take().is_empty());
    answer(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sysint_free_args_psexec_and_unknown_commands_are_refused() {
    answer(Some(true));
    let r = run("sysint.run", &json!({ "file": "pslist64.exe", "args": "-nobanner" }), |_| Ok(()));
    assert!(r.unwrap_err().contains("args"));
    assert!(run("sysint.run", &json!({ "file": "PsExec64.exe", "gui": true }), |_| Ok(())).is_err());
    assert!(run("sysint.get", &json!({ "files": ["PsExec64.exe"] }), |_| Ok(())).is_err());
    let e = run("format.disque", &json!({}), |_| Ok(())).unwrap_err();
    assert!(e.contains("commande inconnue"));
    assert!(confirm::hook::take().is_empty());
    answer(None);
}

#[test]
fn read_only_commands_and_non_elevated_need_no_confirmation() {
    answer(Some(false));
    assert!(run("info", &json!({}), |_| Ok(())).is_ok());
    assert!(run("ps", &json!({ "script": "services" }), |_| Ok(())).is_ok());
    // sans élévation : aucun gain de droits, aucune confirmation
    let r = confirm::guarded_with(false, "files.delete_dirs", &json!({ "paths": [] }), |_| Ok(()));
    assert!(r.is_err()); // arguments invalides, mais jamais une demande de confirmation
    assert!(confirm::hook::take().is_empty());
    answer(None);
}

#[test]
fn every_sensitive_command_is_denied_on_no() {
    answer(Some(false));
    let samples = [
        ("update.install", json!({})), ("plan.set", json!({ "freq": "off" })), ("clean.run", json!({ "ids": ["temp_user"] })),
        ("pawnio.install", json!({})), ("gpu.restart", json!({})), ("sysint.get", json!({ "files": ["pslist64.exe"] })),
        ("sysint.run", json!({ "file": "pslist64.exe", "preset": "all" })), ("winget.install", json!({ "id": "A.B" })),
        ("winget.upgrade", json!({ "id": "A.B" })), ("open", json!({ "target": "services.msc" })), ("tool", json!({ "name": "sfc" })),
        ("taskbar.set", json!({ "config": { "mode": "normal" } })), ("report.save", json!({ "html": "x" })),
        ("journal.undo", json!({ "id": 1 })), ("usb.label", json!({ "id": "x", "label": "y" })),
        ("ps", json!({ "script": "repair", "args": { "action": "history" } })),
        ("ps", json!({ "script": "system", "args": { "action": "hibernate", "on": true } })),
    ];
    for (cmd, a) in samples {
        let mut ran = false;
        let r = run(cmd, &a, |_| { ran = true; Ok(()) });
        assert_eq!(r.unwrap_err(), guard::CANCELLED, "{cmd}");
        assert!(!ran, "{cmd}");
    }
    answer(None);
}

#[test]
fn junction_swapped_after_validation_is_refused() {
    let dir = plain_temp("toctou");
    let sub = dir.join("sub");
    let other = dir.join("autre");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("f.txt"), b"x").unwrap();
    std::fs::write(sub.join("f.txt"), b"x").unwrap();
    let target = sub.join("f.txt");
    let a = json!({ "paths": [target.to_string_lossy()] });
    answer(Some(true));
    // validation et confirmation passent ; pendant la « boîte ouverte » le dossier devient une jonction
    let r = run("files.recycle", &a, |c| {
        std::fs::remove_dir_all(&sub).unwrap();
        win::command(win::system_tool("cmd.exe")).args(["/c", "mklink", "/J", &sub.to_string_lossy(), &other.to_string_lossy()]).output().unwrap();
        let list: Vec<PathBuf> = c["paths"].as_array().unwrap().iter().map(|p| PathBuf::from(p.as_str().unwrap())).collect();
        host::verify_and_pin(&list, false).map(|_| ())
    });
    assert!(r.is_err(), "{r:?}");
    assert!(other.join("f.txt").exists(), "la cible de la jonction doit rester intacte");
    // parents verrouillés : un dossier tenu ne peut plus être renommé pendant l'opération
    let real = dir.join("reel");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("g.txt"), b"x").unwrap();
    let pins = host::verify_and_pin(&[real.join("g.txt")], false).unwrap();
    assert!(std::fs::rename(&real, dir.join("renomme")).is_err());
    drop(pins);
    assert!(std::fs::rename(&real, dir.join("renomme")).is_ok());
    answer(None);
    let _ = std::fs::remove_dir(&sub);
    let _ = std::fs::remove_dir_all(&dir);
}
