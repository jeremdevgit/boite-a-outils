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

/// Longueur maximale de l'option /TR de schtasks.
pub const MAX_TR: usize = 261;
/// Codes d'erreur : l'interface les traduit (aucun texte français côté Rust).
pub const ERR_FREQ: &str = "E_FREQ";
pub const ERR_PATH: &str = "E_PATH";
pub const ERR_TOO_LONG: &str = "E_TOO_LONG";
pub const ERR_REPORT_SIZE: &str = "E_REPORT_SIZE";
pub const ERR_DOCS: &str = "E_DOCS";

/// Commande exécutée par la tâche : l'application entre guillemets, puis le drapeau.
pub fn command(exe: &str) -> String {
    format!("\"{exe}\" {FLAG}")
}

/// Vérifie que le chemin de l'application tient dans une commande /TR valable.
pub fn validate_exe(exe: &str) -> Result<(), &'static str> {
    if exe.is_empty() || exe.contains('"') {
        return Err(ERR_PATH);
    }
    if command(exe).chars().count() > MAX_TR {
        return Err(ERR_TOO_LONG);
    }
    Ok(())
}

/// Vrai si la tâche enregistrée ne pointe pas vers l'exécutable courant (chemin périmé ou inconnu).
pub fn needs_rewrite(saved: Option<&str>, current: &str) -> bool {
    match saved {
        Some(s) if !s.is_empty() => s.to_lowercase() != current.to_lowercase(),
        _ => true,
    }
}

/// Arguments de `schtasks /Create` : tâche de l'utilisateur courant, droits limités.
pub fn create_args(freq: Freq, exe: &str) -> Vec<String> {
    let mut a: Vec<String> = ["/Create", "/TN", TASK_NAME, "/TR"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    a.push(command(exe));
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

/// Fréquence relue dans le XML de la tâche (`schtasks /Query /XML`, indépendant de la langue de Windows) :
/// une seule des trois planifications doit être présente, sinon `None`. Sert aux tâches créées par une
/// version qui n'a pas laissé de fichier de réglage.
pub fn freq_from_xml(xml: &str) -> Option<Freq> {
    let xml: String = xml.chars().filter(|c| *c != '\0').collect();
    let found: Vec<Freq> = [
        ("<ScheduleByDay", Freq::Daily),
        ("<ScheduleByWeek", Freq::Weekly),
        ("<ScheduleByMonth", Freq::Monthly),
    ]
    .iter()
    .filter(|(tag, _)| {
        xml.match_indices(tag)
            .any(|(i, _)| matches!(xml[i + tag.len()..].chars().next(), Some('>' | '/' | ' ')))
    })
    .map(|(_, f)| *f)
    .collect();
    (found.len() == 1).then(|| found[0])
}

/// Exécutable visé par la tâche, relu dans le XML (`<Command>`), seulement s'il est utilisable.
pub fn exe_from_xml(xml: &str) -> Option<String> {
    let xml: String = xml.chars().filter(|c| *c != '\0').collect();
    let start = xml.find("<Command>")? + "<Command>".len();
    let end = start + xml[start..].find("</Command>")?;
    let raw = xml[start..end]
        .trim()
        .trim_matches('"')
        .replace("&amp;", "&")
        .replace("&apos;", "'");
    (raw.len() < 520 && !raw.contains(['<', '>', '"', '\n']) && validate_exe(&raw).is_ok())
        .then_some(raw)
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
