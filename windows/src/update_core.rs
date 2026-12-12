// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Mise à jour automatique : règles pures (versions, choix des fichiers, signature).
//! Aucune entrée-sortie ici : ce module est testé tel quel (tests/update-security).
//! Principe : rien n'est lancé sans une signature minisign valide, produite par la
//! clé privée du dépôt, sur le fichier exact qui sera exécuté.

use base64::Engine;
use semver::Version;
use serde_json::Value;

pub const REPO: &str = "jeremdevgit/boite-a-outils";
pub const EXE_NAME: &str = "BoiteAOutils-Setup.exe";
pub const SIG_NAME: &str = "BoiteAOutils-Setup.exe.sig";
/// Taille maximale acceptée pour l'installateur (200 Mo).
pub const MAX_SIZE: u64 = 200 * 1024 * 1024;
/// Taille maximale d'un fichier de signature.
pub const MAX_SIG: u64 = 4096;
/// Nombre de caractères conservés des nouveautés de la version.
pub const NOTES_MAX: usize = 1200;
/// Clé publique minisign (base64 du fichier .pub, tel que généré par `tauri signer generate`).
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDJDN0RDM0IyMTAyMEEzRjAKUldUd295QVFzc045TERCbU1uSGN3d2s1K3ZqVDJSSmlWR3NSTms4OTlKeGFmSUtnWlA5MDRTTjkK";
/// Seuls serveurs contactés (https uniquement), y compris après redirection.
pub const HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

// Messages (le français sert de clé de traduction dans l'interface).
pub const ERR_TAG: &str = "Version annoncée illisible.";
pub const ERR_SIZE: &str = "Taille de l'installateur invalide.";
pub const ERR_SIG_FORMAT: &str = "Signature de la mise à jour illisible.";
pub const ERR_SIG_BAD: &str = "Signature de la mise à jour invalide : installation refusée.";
pub const ERR_SIG_MISSING: &str = "Signature de la mise à jour absente : installation refusée.";
pub const ERR_HOST: &str = "Adresse de téléchargement refusée.";
pub const ERR_VERSION: &str =
    "La signature ne correspond pas à la version annoncée : installation refusée.";
pub const ERR_BUSY: &str =
    "Une opération de mise à jour est déjà en cours : réessayez dans un instant.";
pub const ERR_DOWNGRADE: &str = "Cette version n'est pas plus récente que celle installée.";

/// Version d'un tag (« v2.5.0 » ou « 2.5.0 »). Les préversions et métadonnées sont refusées.
pub fn parse_tag(tag: &str) -> Option<Version> {
    let t = tag.strip_prefix('v').unwrap_or(tag);
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let v = Version::parse(t).ok()?;
    (v.pre.is_empty() && v.build.is_empty()).then_some(v)
}

/// Vrai seulement si `candidate` est strictement supérieure à `current` (jamais de retour arrière).
pub fn is_newer(current: &str, candidate: &str) -> bool {
    match (parse_tag(current), parse_tag(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => false,
    }
}

/// https vers l'un des serveurs autorisés, sans identifiants ni port particulier.
pub fn url_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..host_end];
    !host.contains(['@', ':', '\\']) && HOSTS.iter().any(|h| h.eq_ignore_ascii_case(host))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub exe_url: String,
    pub sig_url: String,
    pub size: u64,
}

/// Adresse d'un fichier de la version : construite ici à partir d'un tag validé,
/// jamais copiée depuis la réponse du serveur.
pub fn asset_url(version: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{name}")
}

pub fn latest_api_url() -> String {
    format!("https://api.github.com/repos/{REPO}/releases/latest")
}

/// Nouvelle version à proposer d'après la réponse de `releases/latest`.
/// `Ok(None)` : rien de plus récent, ou publication sans installateur Windows signé
/// (une version macOS seule, par exemple).
pub fn parse_release(json: &Value, current: &str) -> Result<Option<Release>, String> {
    if json["draft"].as_bool().unwrap_or(false) || json["prerelease"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    let tag = json["tag_name"].as_str().unwrap_or("");
    let version = parse_tag(tag).ok_or(ERR_TAG)?;
    if !is_newer(current, &version.to_string()) {
        return Ok(None);
    }
    let assets = json["assets"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let find = |name: &str| assets.iter().find(|a| a["name"].as_str() == Some(name));
    let (Some(exe), Some(_sig)) = (find(EXE_NAME), find(SIG_NAME)) else {
        return Ok(None);
    };
    let size = exe["size"].as_u64().unwrap_or(0);
    if size == 0 || size > MAX_SIZE {
        return Err(ERR_SIZE.into());
    }
    let v = version.to_string();
    let r = Release {
        notes: clean_notes(json["body"].as_str().unwrap_or("")),
        exe_url: asset_url(&v, EXE_NAME),
        sig_url: asset_url(&v, SIG_NAME),
        version: v,
        size,
    };
    if !url_allowed(&r.exe_url) || !url_allowed(&r.sig_url) {
        return Err(ERR_HOST.into());
    }
    Ok(Some(r))
}

/// Nouveautés en texte brut : sans caractères de contrôle, tronquées.
pub fn clean_notes(body: &str) -> String {
    let text: String = body
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let text = text.trim();
    if text.chars().count() <= NOTES_MAX {
        return text.to_string();
    }
    let cut: String = text.chars().take(NOTES_MAX).collect();
    format!("{}…", cut.trim_end())
}

fn b64(s: &str) -> Result<Vec<u8>, String> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| ERR_SIG_FORMAT.to_string())
}

/// Vérifie `data` avec le contenu du fichier `.sig` (base64 d'une signature minisign) et la
/// clé publique `public_key_b64`. Toute anomalie refuse : signature vide, mal formée,
/// d'une autre clé ou ne correspondant pas aux octets.
pub fn verify_signature(
    data: &[u8],
    sig_file: &[u8],
    public_key_b64: &str,
    version: &str,
) -> Result<(), String> {
    if sig_file.iter().all(u8::is_ascii_whitespace) {
        return Err(ERR_SIG_MISSING.into());
    }
    if sig_file.len() as u64 > MAX_SIG {
        return Err(ERR_SIG_FORMAT.into());
    }
    let sig_text = String::from_utf8(b64(
        std::str::from_utf8(sig_file).map_err(|_| ERR_SIG_FORMAT)?
    )?)
    .map_err(|_| ERR_SIG_FORMAT.to_string())?;
    let key_text =
        String::from_utf8(b64(public_key_b64)?).map_err(|_| ERR_SIG_FORMAT.to_string())?;
    let key =
        minisign_verify::PublicKey::decode(&key_text).map_err(|_| ERR_SIG_FORMAT.to_string())?;
    let sig =
        minisign_verify::Signature::decode(&sig_text).map_err(|_| ERR_SIG_FORMAT.to_string())?;
    key.verify(data, &sig, true)
        .map_err(|_| ERR_SIG_BAD.to_string())?;
    // le commentaire de confiance est signé : il lie le fichier à la version annoncée, donc un
    // ancien installateur signé ne peut pas être republié sous un nouveau tag
    let wanted = format!("version:{version}");
    if version.is_empty()
        || !sig
            .trusted_comment()
            .split(char::is_whitespace)
            .any(|f| f == wanted)
    {
        return Err(ERR_VERSION.into());
    }
    Ok(())
}

/// Vérification avec la clé publique embarquée.
#[allow(dead_code)]
pub fn verify_embedded(data: &[u8], sig_file: &[u8], version: &str) -> Result<(), String> {
    verify_signature(data, sig_file, PUBLIC_KEY, version)
}

/// Trace d'une mise à jour lancée : « version avant » puis « version visée », une par ligne (texte
/// simple, pas de désérialisation). `Some(version visée)` si la version courante est restée celle
/// d'avant au lancement suivant (l'installateur a échoué ou a été refusé).
pub fn attempt_trace(from: &str, to: &str) -> String {
    format!("{from}\n{to}\n")
}

pub fn failed_attempt(trace: &str, current: &str) -> Option<String> {
    let mut lines = trace.lines();
    let (from, to) = (lines.next()?.trim(), lines.next()?.trim());
    (parse_tag(to).is_some() && from == current && is_newer(current, to)).then(|| to.to_string())
}
