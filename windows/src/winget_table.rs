// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Lecture de la sortie de winget (tableaux) et contrôle de version. Logique pure, testée
//! dans tests/ameliorations.

use serde_json::{json, Value};

/// winget 1.4 ou plus : options `--disable-interactivity` et `--nowarn` utilisées partout.
pub fn version_ok(text: &str) -> bool {
    let t = text.trim().trim_start_matches(['v', 'V']);
    let mut it = t.split('.').map(|p| p.trim().parse::<u32>());
    match (it.next(), it.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= (1, 4),
        _ => false,
    }
}

/// Tableau de `winget list` : colonnes repérées par la position des titres.
pub fn parse_table(text: &str) -> Vec<Value> {
    let lines: Vec<&str> = text.split(['\n', '\r']).collect();
    let Some(sep) = lines
        .iter()
        .position(|l| l.len() > 20 && l.trim().chars().all(|c| c == '-'))
    else {
        return vec![];
    };
    let head: Vec<char> = lines[..sep]
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(&"")
        .chars()
        .collect();
    let mut cols = Vec::new();
    for i in 0..head.len() {
        if head[i] != ' '
            && (i == 0 || (head[i - 1] == ' ' && (i < 2 || head[i - 2] == ' ' || cols.is_empty())))
        {
            cols.push(i);
        }
    }
    // Nom, ID, Version, [Disponible], [Source]
    if cols.len() < 3 {
        return vec![];
    }
    let mut out = Vec::new();
    for l in &lines[sep + 1..] {
        let ch: Vec<char> = l.chars().collect();
        if ch.len() <= cols[1] {
            continue;
        }
        let cell = |i: usize| -> String {
            let (a, b) = (cols[i], cols.get(i + 1).copied().unwrap_or(ch.len()));
            ch[a.min(ch.len())..b.min(ch.len())]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let name = cell(0);
        let id = cell(1);
        if name.is_empty()
            || id.contains(' ') && !id.starts_with("ARP\\") && !id.starts_with("MSIX\\")
        {
            continue;
        }
        let (avail, source) = match cols.len() {
            5 => (cell(3), cell(4)),
            4 => (String::new(), cell(3)),
            _ => (String::new(), String::new()),
        };
        out.push(json!({ "name": name, "id": id, "version": cell(2), "available": avail, "source": source }));
    }
    out
}

