// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Mise à jour automatique signée. Les règles (versions, signature, adresses) sont dans
//! update_core.rs ; ici : réseau (GitHub uniquement), téléchargement dans le magasin privé
//! protégé, vérification, lancement.
//!
//! L'installateur s'installe dans un dossier protégé : il est téléchargé dans le magasin privé
//! (réservé à SYSTEM et aux administrateurs, rejet des jonctions), puis la signature est vérifiée
//! sur les octets lus depuis ce fichier-là, ouvert en interdisant toute écriture ou suppression
//! par un autre processus. Ce même descripteur reste ouvert jusqu'au lancement : aucun
//! intervalle entre la vérification et l'exécution où le fichier pourrait être remplacé.

use crate::update_core::*;
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const MAX_REDIRECTS: usize = 5;

const MARKER: &str = "mise-a-jour-lancee.json";

/// Une seule opération à la fois (vérification ou installation) : un appel concurrent reçoit un état clair.
static BUSY: AtomicBool = AtomicBool::new(false);
struct Busy;
impl Busy {
    fn take() -> Result<Busy, String> {
        BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Busy)
            .map_err(|_| ERR_BUSY.to_string())
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

static FOUND: Mutex<Option<Release>> = Mutex::new(None);

fn agent(body_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .user_agent(format!("BoiteAOutils/{}", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(body_secs)))
        .build()
        .into()
}

/// GET en suivant les redirections à la main : chaque adresse doit rester chez GitHub.
fn get(
    url: &str,
    accept: &str,
    body_secs: u64,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent = agent(body_secs);
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !url_allowed(&url) {
            return Err(ERR_HOST.into());
        }
        let resp = agent
            .get(&url)
            .header("Accept", accept)
            .call()
            .map_err(|_| "Connexion à GitHub impossible.".to_string())?;
        let status = resp.status().as_u16();
        if (301..=308).contains(&status) && status != 304 {
            let next = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or(ERR_HOST)?;
            url = next.to_string();
            continue;
        }
        if status != 200 {
            return Err("GitHub a répondu une erreur.".into());
        }
        return Ok(resp);
    }
    Err(ERR_HOST.into())
}

/// Cherche une version plus récente. `Ok(None)` : à jour. Rien n'est écrit sur le disque.
pub fn check() -> Result<Value, String> {
    let _busy = Busy::take()?;
    check_locked()
}

fn check_locked() -> Result<Value, String> {
    cleanup();
    let mut resp = get(&latest_api_url(), "application/vnd.github+json", 30)?;
    let text = resp
        .body_mut()
        .with_config()
        .limit(2 << 20)
        .read_to_string()
        .map_err(|_| "Connexion à GitHub impossible.".to_string())?;
    let json: Value = serde_json::from_str(&text).map_err(|_| ERR_TAG.to_string())?;
    let found = parse_release(&json, env!("CARGO_PKG_VERSION"))?;
    let out = match &found {
        Some(r) => {
            json!({ "available": true, "version": r.version, "notes": r.notes, "size": r.size })
        }
        None => json!({ "available": false }),
    };
    *FOUND.lock().unwrap() = found;
    Ok(out)
}

/// Dossier des mises à jour dans le magasin privé protégé (jamais dans un dossier de l'utilisateur).
fn store() -> Result<PathBuf, String> {
    if !crate::win::is_elevated() {
        return Err(
            "Relancez la Boîte à outils en administrateur pour installer la mise à jour.".into(),
        );
    }
    let dir = crate::win::operation_data_dir()?.join("mise-a-jour");
    crate::install_security::prepare_private(&dir)?;
    if !crate::install_security::trusted(&dir) {
        return Err(crate::install_security::UNSAFE_DIRECTORY.into());
    }
    Ok(dir)
}

/// Supprime les restes d'une mise à jour précédente (fichiers du magasin seulement).
fn cleanup() {
    if !crate::win::is_elevated() {
        return;
    }
    let Ok(dir) = store() else { return };
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Télécharge `url` dans `dest` (écrit en entier, jamais exécuté avant vérification).
fn download(
    url: &str,
    dest: &std::path::Path,
    limit: u64,
    exact: Option<u64>,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    use std::io::Write;
    let mut resp = get(url, "application/octet-stream", 1800)?;
    let mut reader = resp.body_mut().with_config().limit(limit).reader();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Mise à jour annulée.".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|_| "Téléchargement interrompu.".to_string())?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > limit {
            return Err(ERR_SIZE.into());
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress(done);
    }
    file.sync_all().map_err(|e| e.to_string())?;
    if done == 0 || exact.is_some_and(|s| s != done) {
        return Err(ERR_SIZE.into());
    }
    Ok(())
}

/// Télécharge, vérifie la signature, puis lance l'installateur (silencieux, avec relance).
pub fn install(cancel: &AtomicBool, progress: &dyn Fn(Value)) -> Result<Value, String> {
    let _busy = Busy::take()?;
    let release = match FOUND.lock().unwrap().clone() {
        Some(r) => r,
        None => {
            check_locked()?;
            FOUND.lock().unwrap().clone().ok_or(ERR_DOWNGRADE)?
        }
    };
    // jamais de retour arrière, même si la liste en mémoire était obsolète
    if !is_newer(env!("CARGO_PKG_VERSION"), &release.version) {
        return Err(ERR_DOWNGRADE.into());
    }
    let dir = store()?;
    cleanup();
    let part = dir.join("installateur.part");
    let sig_path = dir.join(SIG_NAME);
    let exe = dir.join(EXE_NAME);

    download(&release.sig_url, &sig_path, MAX_SIG, None, cancel, &|_| {}).map_err(|e| {
        if e == ERR_SIZE {
            ERR_SIG_MISSING.to_string()
        } else {
            e
        }
    })?;
    let total = release.size;
    download(
        &release.exe_url,
        &part,
        MAX_SIZE,
        Some(total),
        cancel,
        &|done| progress(json!({ "phase": "download", "done": done, "total": total })),
    )?;
    std::fs::rename(&part, &exe).map_err(|e| e.to_string())?;
    if !crate::install_security::trusted(&exe) {
        crate::install_security::seal_file(&exe)?;
    }
    if !crate::install_security::trusted(&exe) {
        return Err(crate::install_security::UNSAFE_DIRECTORY.into());
    }

    progress(json!({ "phase": "verify" }));
    let sig = std::fs::read(&sig_path).map_err(|_| ERR_SIG_MISSING.to_string())?;
    // descripteur gardé jusqu'au lancement : écriture et suppression refusées aux autres processus
    let held = crate::update_store::open_verified(&exe, &sig, total, &release.version)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("Mise à jour annulée.".into());
    }
    // trace de la tentative (magasin privé) : au lancement suivant, la version dit si elle a abouti
    if let Ok(root) = crate::win::operation_data_dir() {
        let _ = std::fs::write(
            root.join(MARKER),
            attempt_trace(env!("CARGO_PKG_VERSION"), &release.version),
        );
    }
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new(&exe)
            .args(["/S", "--relance"])
            .creation_flags(crate::win::NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    drop(held);
    Ok(json!({ "launched": true, "version": release.version }))
}

/// Résultat d'une mise à jour lancée au démarrage précédent : { failed, version } si la version
/// n'a pas changé (installateur échoué ou refusé), sinon { failed: false }. La trace est supprimée.
pub fn outcome() -> Value {
    let none = json!({ "failed": false });
    if !crate::win::is_elevated() {
        return none;
    }
    let Ok(root) = crate::win::operation_data_dir() else {
        return none;
    };
    let path = root.join(MARKER);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return none;
    };
    let _ = std::fs::remove_file(&path);
    match failed_attempt(&text, env!("CARGO_PKG_VERSION")) {
        Some(to) => json!({ "failed": true, "version": to }),
        None => none,
    }
}
