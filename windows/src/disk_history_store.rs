// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Fichier de l'historique d'espace disque (%LOCALAPPDATA%\BoiteAOutils\espace-disque.json) :
//! lecture, relevé du lancement, rapport pour l'interface. La logique pure est dans disk_history.rs.

use crate::disk_history::*;
use serde_json::{json, Value};

/// En mode administrateur : magasin privé protégé (ProgramData, DACL), jamais %LOCALAPPDATA% que
/// l'utilisateur peut modifier ou rediriger. L'ancien fichier de %LOCALAPPDATA% n'est ni lu ni suivi.
fn file() -> Option<std::path::PathBuf> {
    crate::win::operation_data_dir()
        .ok()
        .map(|d| d.join("espace-disque.json"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Relevé du lancement (fil d'arrière-plan) : écriture atomique, erreurs ignorées.
pub fn record_now() {
    let Some(file) = file() else { return };
    let history = parse(&std::fs::read_to_string(&file).unwrap_or_default());
    let drives = crate::win::drives()
        .into_iter()
        .map(|(n, total, free)| Drive {
            name: n.trim_end_matches('\\').to_string(),
            total,
            free,
        })
        .collect();
    let history = record(history, now(), drives);
    let tmp = file.with_extension("tmp");
    if std::fs::write(&tmp, serialize(&history)).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}

/// Pour l'interface : relevés par disque ([temps, utilisé, total]) et jours avant saturation.
pub fn report() -> Value {
    let history = file()
        .map(|f| parse(&std::fs::read_to_string(f).unwrap_or_default()))
        .unwrap_or_default();
    let mut names: Vec<String> = history
        .iter()
        .flat_map(|s| s.drives.iter().map(|d| d.name.to_uppercase()))
        .collect();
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
