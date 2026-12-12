// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Historique de l'espace disque : un relevé à chaque lancement, 90 jours conservés, stocké
//! localement (jamais envoyé). Logique pure, testée dans tests/ameliorations ; le fichier est
//! une simple aide à l'affichage : aucune action privilégiée n'en dépend.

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
/// Nom de disque accepté : une lettre et deux-points (« C: »). Le fichier d'historique est modifiable
/// par l'utilisateur : tout autre nom est écarté à la lecture comme à l'écriture.
pub fn valid_drive_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Format texte, une ligne par relevé : `temps;C:,total,libre;D:,total,libre` (nombres décimaux).
/// Lecture par découpage simple : aucune désérialisation d'un fichier modifiable par l'utilisateur.
pub fn parse(text: &str) -> Vec<Sample> {
    let mut out: Vec<Sample> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(';');
            let time = parts.next()?.trim().parse::<u64>().ok()?;
            let drives: Vec<Drive> = parts
                .filter_map(|p| {
                    let mut f = p.split(',');
                    let name = f.next()?.trim();
                    let total = f.next()?.trim().parse::<u64>().ok()?;
                    let free = f.next()?.trim().parse::<u64>().ok()?;
                    (f.next().is_none() && valid_drive_name(name) && total > 0 && free <= total)
                        .then(|| Drive {
                            name: name.to_string(),
                            total,
                            free,
                        })
                })
                .collect();
            Some(Sample { time, drives })
        })
        .collect();
    out.sort_by_key(|s| s.time);
    out
}

pub fn serialize(samples: &[Sample]) -> String {
    let mut out = String::new();
    for s in samples {
        out.push_str(&s.time.to_string());
        for d in &s.drives {
            out.push_str(&format!(";{},{},{}", d.name, d.total, d.free));
        }
        out.push('\n');
    }
    out
}

/// Ajoute le relevé du moment : anciens relevés (> 90 jours) et relevés futurs (horloge changée)
/// retirés, relevé trop proche du précédent remplacé, aucun relevé si aucun disque lisible.
pub fn record(mut history: Vec<Sample>, now: u64, drives: Vec<Drive>) -> Vec<Sample> {
    history.retain(|s| s.time <= now && now - s.time <= DAYS * 86400);
    let drives: Vec<Drive> = drives
        .into_iter()
        .filter(|d| d.total > 0 && d.free <= d.total && valid_drive_name(&d.name))
        .collect();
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
        .filter_map(|s| {
            s.drives
                .iter()
                .find(|d| d.name.eq_ignore_ascii_case(drive))
                .map(|d| (s.time, d.total - d.free, d.total))
        })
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
    let slope = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (x - mx) * (y - my))
        .sum::<f64>()
        / var; // octets par jour
    if slope <= 0.0 {
        return None;
    }
    let free = last.2.saturating_sub(last.1) as f64;
    let days = free / slope;
    (days.is_finite() && days < 36500.0).then_some(days.ceil() as u64)
}
