// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Historique de l'espace disque : un relevé à chaque lancement, 90 jours conservés, stocké
//! localement (jamais envoyé). Logique pure, testée dans tests/ameliorations ; le fichier est
//! une simple aide à l'affichage : aucune action privilégiée n'en dépend.

use serde_json::{json, Value};

pub const DAYS: u64 = 90;
/// Deux relevés plus proches que cela n'en font qu'un (lancements répétés).
pub const MIN_GAP: u64 = 3600;
/// Garde-fou : jamais plus de relevés que cela dans le fichier.
pub const MAX_SAMPLES: usize = 2000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub name: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub time: u64,
    pub drives: Vec<Drive>,
}

/// Lit le fichier ; un fichier absent, vide ou abîmé donne un historique vide (jamais d'erreur).
pub fn parse(text: &str) -> Vec<Sample> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let mut out: Vec<Sample> = v["samples"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let time = s["t"].as_u64()?;
            let drives = s["d"]
                .as_array()?
                .iter()
                .filter_map(|d| {
                    let (total, free) = (d["t"].as_u64()?, d["f"].as_u64()?);
                    (total > 0 && free <= total).then(|| Drive { name: d["n"].as_str().unwrap_or("").to_string(), total, free })
                })
                .filter(|d| !d.name.is_empty())
                .collect();
            Some(Sample { time, drives })
        })
        .collect();
    out.sort_by_key(|s| s.time);
    out
}

pub fn serialize(samples: &[Sample]) -> String {
    json!({ "version": 1, "samples": samples.iter().map(|s| json!({ "t": s.time, "d": s.drives.iter().map(|d| json!({ "n": d.name, "t": d.total, "f": d.free })).collect::<Vec<_>>() })).collect::<Vec<_>>() }).to_string()
}

/// Ajoute le relevé du moment : anciens relevés (> 90 jours) et relevés futurs (horloge changée)
/// retirés, relevé trop proche du précédent remplacé, aucun relevé si aucun disque lisible.
pub fn record(mut history: Vec<Sample>, now: u64, drives: Vec<Drive>) -> Vec<Sample> {
    history.retain(|s| s.time <= now && now - s.time <= DAYS * 86400);
    let drives: Vec<Drive> = drives.into_iter().filter(|d| d.total > 0 && d.free <= d.total).collect();
    if drives.is_empty() {
        return history;
    }
    if history.last().is_some_and(|l| now - l.time < MIN_GAP) {
        history.pop();
    }
    history.push(Sample { time: now, drives });
    let excess = history.len().saturating_sub(MAX_SAMPLES);
    history.drain(..excess);
    history
}

/// Espace utilisé (octets) d'un disque au fil du temps ; les relevés où il manque sont ignorés
/// (disque ajouté ou retiré depuis).
pub fn series(history: &[Sample], drive: &str) -> Vec<(u64, u64, u64)> {
    history
        .iter()
        .filter_map(|s| s.drives.iter().find(|d| d.name.eq_ignore_ascii_case(drive)).map(|d| (s.time, d.total - d.free, d.total)))
        .collect()
}

/// Jours avant saturation si la tendance (régression linéaire) se poursuit. `None` sans tendance
/// à la hausse fiable : moins de 3 relevés, moins de 2 jours d'écart, usage stable ou en baisse.
pub fn days_to_full(points: &[(u64, u64, u64)]) -> Option<u64> {
    if points.len() < 3 {
        return None;
    }
    let (first, last) = (points.first()?, points.last()?);
    if last.0 - first.0 < 2 * 86400 {
        return None;
    }
    let n = points.len() as f64;
    let t0 = first.0 as f64;
    let xs: Vec<f64> = points.iter().map(|p| (p.0 as f64 - t0) / 86400.0).collect();
    let ys: Vec<f64> = points.iter().map(|p| p.1 as f64).collect();
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let var: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    if var == 0.0 {
        return None;
    }
    let slope = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / var; // octets par jour
    if slope <= 0.0 {
        return None;
    }
    let free = last.2.saturating_sub(last.1) as f64;
    let days = free / slope;
    (days.is_finite() && days < 36500.0).then_some(days.ceil() as u64)
}

#[cfg(windows)]
fn file() -> std::path::PathBuf {
    crate::win::data_dir().join("espace-disque.json")
}

#[cfg(windows)]
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Relevé du lancement (fil d'arrière-plan) : écriture atomique, erreurs ignorées.
#[cfg(windows)]
pub fn record_now() {
    let history = parse(&std::fs::read_to_string(file()).unwrap_or_default());
    let drives = crate::win::drives().into_iter().map(|(n, total, free)| Drive { name: n.trim_end_matches('\\').to_string(), total, free }).collect();
    let history = record(history, now(), drives);
    let tmp = file().with_extension("tmp");
    if std::fs::write(&tmp, serialize(&history)).is_ok() {
        let _ = std::fs::rename(&tmp, file());
    }
}

/// Pour l'interface : relevés par disque ([temps, utilisé, total]) et jours avant saturation.
#[cfg(windows)]
pub fn report() -> Value {
    let history = parse(&std::fs::read_to_string(file()).unwrap_or_default());
    let mut names: Vec<String> = history.iter().flat_map(|s| s.drives.iter().map(|d| d.name.to_uppercase())).collect();
    names.sort();
    names.dedup();
    let drives: Vec<Value> = names
        .iter()
        .map(|n| {
            let pts = series(&history, n);
            json!({ "drive": n, "points": pts.iter().map(|p| json!([p.0, p.1, p.2])).collect::<Vec<_>>(), "daysToFull": days_to_full(&pts) })
        })
        .collect();
    json!({ "drives": drives })
}
