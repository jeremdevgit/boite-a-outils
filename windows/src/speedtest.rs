// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Test de débit descendant, à la demande uniquement (bouton + confirmation annonçant le service) :
//! une seule adresse fixe, jamais fournie par l'interface, rien n'est conservé ni envoyé.

use serde_json::{json, Value};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Service annoncé à l'utilisateur avant le test (Cloudflare, 25 Mo).
pub const URL: &str = "https://speed.cloudflare.com/__down?bytes=25000000";
pub const BYTES: u64 = 25_000_000;
const MAX_TIME: Duration = Duration::from_secs(30);

pub fn run(cancel: &AtomicBool, progress: &dyn Fn(Value)) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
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
        .timeout_recv_response(Some(Duration::from_secs(15)))
        .timeout_recv_body(Some(MAX_TIME))
        .build()
        .into();
    let started = Instant::now();
    let mut resp = agent
        .get(URL)
        .call()
        .map_err(|_| "Connexion impossible : vérifiez que le PC est en ligne.".to_string())?;
    if resp.status().as_u16() != 200 {
        return Err("Le service de test a répondu une erreur.".into());
    }
    let latency = started.elapsed().as_millis() as u64;
    let mut reader = resp.body_mut().with_config().limit(BYTES + 1024).reader();
    let mut buf = vec![0u8; 64 * 1024];
    let (mut total, t0) = (0u64, Instant::now());
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Test annulé.".into());
        }
        if t0.elapsed() > MAX_TIME {
            break; // connexion très lente : mesure sur ce qui a été reçu
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                total += n as u64;
                progress(json!({ "done": total, "total": BYTES }));
            }
            Err(_) if total > 0 => break,
            Err(_) => return Err("Test interrompu.".into()),
        }
    }
    let ms = t0.elapsed().as_millis().max(1) as u64;
    Ok(json!({ "bytes": total, "ms": ms, "latency": latency }))
}
