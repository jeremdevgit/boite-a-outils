// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Outils Sysinternals que l'interface peut télécharger et lancer, et leurs préréglages. Logique pure,
//! testée dans tests/ameliorations. Aucun argument ne vient de la page : un outil en ligne de commande
//! ne se lance qu'avec l'un de ses préréglages (lecture seule), un outil graphique sans argument.
//! PsExec est volontairement absent : il exécute n'importe quelle commande, jusqu'au compte SYSTÈME.
//! Fichier synchronisé avec SYSINT (ui/kb.js) : tests/ameliorations.cjs compare les deux.

/// (fichier de live.sysinternals.com, outil à fenêtre)
pub const FILES: &[(&str, bool)] = &[
    ("procexp64.exe", true),
    ("Procmon64.exe", true),
    ("RAMMap64.exe", true),
    ("vmmap64.exe", true),
    ("procdump64.exe", false),
    ("Listdlls64.exe", false),
    ("handle64.exe", false),
    ("pslist64.exe", false),
    ("pskill64.exe", false),
    ("pssuspend64.exe", false),
    ("Testlimit64.exe", false),
    ("CPUSTRES64.EXE", true),
    ("Autoruns64.exe", true),
    ("autorunsc64.exe", false),
    ("PsService64.exe", false),
    ("PsInfo64.exe", false),
    ("Coreinfo64.exe", false),
    ("Clockres64.exe", false),
    ("LoadOrd64.exe", true),
    ("LoadOrdC64.exe", false),
    ("psloglist64.exe", false),
    ("Sysmon64.exe", false),
    ("Bginfo64.exe", true),
    ("Desktops64.exe", true),
    ("ZoomIt64.exe", true),
    ("ctrl2cap.exe", false),
    ("Autologon64.exe", true),
    ("notmyfault64.exe", true),
    ("livekd64.exe", false),
    ("dbgview64.exe", true),
    ("pipelist64.exe", false),
    ("Winobj64.exe", true),
    ("logonsessions64.exe", false),
    ("PsLoggedon64.exe", false),
    ("PsGetsid64.exe", false),
    ("psshutdown64.exe", false),
    ("pspasswd64.exe", false),
    ("psfile64.exe", false),
    ("ShellRunas.exe", false),
    ("hex2dec64.exe", false),
    ("du64.exe", false),
    ("DiskView64.exe", true),
    ("Diskmon64.exe", true),
    ("diskext64.exe", false),
    ("ntfsinfo64.exe", false),
    ("Contig64.exe", false),
    ("disk2vhd64.exe", true),
    ("sdelete64.exe", false),
    ("sync64.exe", false),
    ("streams64.exe", false),
    ("FindLinks64.exe", false),
    ("junction64.exe", false),
    ("movefile64.exe", false),
    ("pendmoves64.exe", false),
    ("efsdump.exe", false),
    ("Volumeid64.exe", false),
    ("Cacheset64.exe", true),
    ("ldmdump.exe", false),
    ("sigcheck64.exe", false),
    ("accesschk64.exe", false),
    ("AccessEnum.exe", true),
    ("ShareEnum64.exe", true),
    ("strings64.exe", false),
    ("RegDelNull64.exe", false),
    ("ru64.exe", false),
    ("regjump.exe", false),
    ("tcpview64.exe", true),
    ("tcpvcon64.exe", false),
    ("psping64.exe", false),
    ("whois64.exe", false),
    ("RDCMan.exe", true),
    ("ADExplorer64.exe", true),
    ("ADInsight64.exe", true),
    ("adrestore64.exe", false),
    ("portmon.exe", true),
];

/// (fichier, identifiant du préréglage, arguments)
pub const PRESETS: &[(&str, &str, &str)] = &[
    ("pslist64.exe", "all", "-nobanner"),
    ("autorunsc64.exe", "nomicrosoft", "-nobanner -a * -m"),
    ("PsService64.exe", "query", "-nobanner query"),
    ("PsInfo64.exe", "full", "-nobanner -d -s"),
    ("Coreinfo64.exe", "default", "-nobanner"),
    ("Clockres64.exe", "default", "-nobanner"),
    ("LoadOrdC64.exe", "default", ""),
    ("psloglist64.exe", "system30", "-nobanner -n 30 -s system"),
    ("Sysmon64.exe", "config", "-c"),
    ("pipelist64.exe", "default", "-nobanner"),
    ("logonsessions64.exe", "processes", "-nobanner -p"),
    ("PsLoggedon64.exe", "default", "-nobanner"),
    ("PsGetsid64.exe", "local", "-nobanner"),
    ("psfile64.exe", "default", "-nobanner"),
    ("hex2dec64.exe", "example", "-nobanner 0x1F"),
    ("du64.exe", "users", "-nobanner -l 1 C:\\Users"),
    ("diskext64.exe", "default", "-nobanner"),
    ("ntfsinfo64.exe", "c", "-nobanner C"),
    ("sync64.exe", "default", "-nobanner"),
    ("pendmoves64.exe", "default", "-nobanner"),
    ("sigcheck64.exe", "system32", "-nobanner -u -e C:\\Windows\\System32"),
    ("accesschk64.exe", "services", "-nobanner -uwcqv Utilisateurs *"),
    ("RegDelNull64.exe", "hkcu", "-nobanner HKCU"),
    ("ru64.exe", "software", "-nobanner -l 1 HKCU\\Software"),
    ("tcpvcon64.exe", "all", "-nobanner -a -c -n"),
    ("psping64.exe", "tcp443", "-nobanner -n 10 1.1.1.1:443"),
    ("whois64.exe", "microsoft", "-nobanner microsoft.com"),
    ("junction64.exe", "users", "-nobanner -s -q C:\\Users"),
];

pub fn allowed(file: &str) -> bool {
    FILES.iter().any(|(f, _)| *f == file)
}

/// Vrai pour un outil à fenêtre ; `None` si le fichier n'est pas autorisé.
pub fn is_gui(file: &str) -> Option<bool> {
    FILES.iter().find(|(f, _)| *f == file).map(|(_, g)| *g)
}

/// Arguments d'un préréglage ; `None` si l'outil n'a pas ce préréglage.
pub fn preset(file: &str, id: &str) -> Option<&'static str> {
    PRESETS.iter().find(|(f, i, _)| *f == file && *i == id).map(|(_, _, a)| *a)
}

pub fn has_presets(file: &str) -> bool {
    PRESETS.iter().any(|(f, _, _)| *f == file)
}
