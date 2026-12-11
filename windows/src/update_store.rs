// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Ouverture vérifiée de l'installateur téléchargé : le fichier doit être dans un dossier
//! protégé (install_security::trusted : propriétaire et droits réservés à SYSTEM et aux
//! administrateurs, aucune jonction), sa signature est vérifiée sur les octets lus depuis
//! le descripteur renvoyé, et ce descripteur interdit toute écriture, suppression ou
//! renommage par un autre processus tant qu'il est ouvert. L'appelant lance le fichier
//! avant de le fermer : il n'y a pas d'intervalle entre vérification et exécution.

use crate::update_core::{verify_signature, MAX_SIZE};
use std::fs::File;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const FILE_SHARE_READ: u32 = 1;
pub const ERR_UNTRUSTED: &str = "Le fichier de mise à jour n'est pas dans un dossier protégé.";
pub const ERR_LENGTH: &str = "Taille de l'installateur invalide.";

pub fn open_verified_with(
    exe: &Path,
    sig_file: &[u8],
    expected_len: u64,
    public_key_b64: &str,
    version: &str,
) -> Result<File, String> {
    let parent = exe.parent().ok_or(ERR_UNTRUSTED)?;
    if !crate::install_security::trusted(parent) {
        return Err(ERR_UNTRUSTED.into());
    }
    // lecture seule partagée en lecture : ni écriture ni suppression ailleurs pendant la vérification et le lancement
    let mut held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(exe)
        .map_err(|e| e.to_string())?;
    // le fichier ouvert doit être le fichier protégé : contrôle fait après l'ouverture, pas avant
    if !crate::install_security::trusted(exe) {
        return Err(ERR_UNTRUSTED.into());
    }
    let mut bytes = Vec::new();
    held.by_ref()
        .take(MAX_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != expected_len || expected_len == 0 || expected_len > MAX_SIZE {
        return Err(ERR_LENGTH.into());
    }
    verify_signature(&bytes, sig_file, public_key_b64, version)?;
    Ok(held)
}

/// Avec la clé publique embarquée.
pub fn open_verified(
    exe: &Path,
    sig_file: &[u8],
    expected_len: u64,
    version: &str,
) -> Result<File, String> {
    open_verified_with(
        exe,
        sig_file,
        expected_len,
        crate::update_core::PUBLIC_KEY,
        version,
    )
}
