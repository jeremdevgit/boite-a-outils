// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Nettoyage automatique : logique pure (fréquences, catégories autorisées,
//! arguments de schtasks.exe, journal). Aucun appel système ici : le module
//! est testé tel quel par tests/planner.

/// Tâche planifiée de l'utilisateur (aucune élévation : niveau LIMITED, session ouverte).
pub const TASK_NAME: &str = "BoiteAOutils\\NettoyageAuto";
/// Argument de ligne de commande qui lance le nettoyage sans interface.
pub const FLAG: &str = "--auto-clean";
/// Heure locale d'exécution.
pub const START_TIME: &str = "12:30";

/// Seules catégories que le nettoyage automatique peut toucher : caches que les
/// applications recréent seules, sans droits administrateur. Jamais la Corbeille,
/// les miniatures, les caches de jeux (shaders) ni la musique de Spotify.
pub const SAFE_CATS: &[&str] = &["temp_user", "chromium", "firefox", "electron", "steamweb"];

pub fn is_safe(id: &str) -> bool {
    SAFE_CATS.contains(&id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
}

impl Freq {
    pub fn parse(s: &str) -> Option<Freq> {
        match s {
            "daily" => Some(Freq::Daily),
            "weekly" => Some(Freq::Weekly),
            "monthly" => Some(Freq::Monthly),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Freq::Daily => "daily",
            Freq::Weekly => "weekly",
            Freq::Monthly => "monthly",
        }
    }
}

/// Arguments de `schtasks /Create` : tâche de l'utilisateur courant, droits limités.
pub fn create_args(freq: Freq, exe: &str) -> Vec<String> {
    let mut a: Vec<String> = ["/Create", "/TN", TASK_NAME, "/TR"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    a.push(format!("\"{exe}\" {FLAG}"));
    let (sc, day) = match freq {
        Freq::Daily => ("DAILY", None),
        Freq::Weekly => ("WEEKLY", Some("SUN")),
        Freq::Monthly => ("MONTHLY", Some("1")),
    };
    a.extend(["/SC", sc].iter().map(|s| s.to_string()));
    if let Some(d) = day {
        a.extend(["/D", d].iter().map(|s| s.to_string()));
    }
    a.extend(
        ["/ST", START_TIME, "/RL", "LIMITED", "/F"]
            .iter()
            .map(|s| s.to_string()),
    );
    a
}

pub fn delete_args() -> Vec<String> {
    ["/Delete", "/TN", TASK_NAME, "/F"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

pub fn query_args() -> Vec<String> {
    ["/Query", "/TN", TASK_NAME]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Une ligne de journal : « date \t catégorie \t libéré \t supprimés \t ignorés ».
pub fn log_line(date: &str, id: &str, freed: u64, removed: u64, skipped: u64) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!(
        "{}\t{}\t{freed}\t{removed}\t{skipped}",
        clean(date),
        clean(id)
    )
}

/// Dernières lignes du journal (les plus récentes en dernier), bornées.
pub fn tail(log: &str, max: usize) -> Vec<String> {
    let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(max)..]
        .iter()
        .map(|s| s.to_string())
        .collect()
}
