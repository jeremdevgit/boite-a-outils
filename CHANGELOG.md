# Historique des versions

## Windows 2.5.0 · macOS 1.8.0 — 2026-12-12 — Mise à jour automatique et améliorations

- Windows : mise à jour automatique signée. Vérification 10 s après le lancement puis toutes les 24 h (désactivable dans « Application », bouton « Rechercher maintenant »), bandeau « Version X disponible » avec les nouveautés en texte brut, « Installer » / « Plus tard ». L'installateur est téléchargé dans le magasin privé protégé, sa signature minisign est vérifiée sur ce fichier (ouvert sans partage en écriture jusqu'au lancement, pas de fenêtre TOCTOU), puis il s'exécute en silencieux (`/S --relance`) et l'application repart. Refus si la signature est absente ou invalide, si la version n'est pas strictement supérieure, si le fichier dépasse 200 Mo ou si le nom du fichier diffère. Seule connexion ajoutée : GitHub.
- CI : l'installateur est signé dans le job de publication (secrets `UPDATE_SIGNING_KEY` et `UPDATE_SIGNING_KEY_PASSWORD`) et son `.sig` est publié ; tests de la mise à jour (versions, signature, adresses, magasin protégé, jonctions).
- Windows : thème clair/sombre qui suit Windows (réglable dans « Application », barre de titre assortie) ; tableau de bord d'accueil avec santé globale sur 100, alertes (disque presque plein, état SMART, pilotes, logiciels à mettre à jour) et historique de l'espace disque sur 90 jours (relevé à chaque lancement, stocké localement, prévision de saturation).
- Windows : démarrage plus rapide : la réparation de la tâche planifiée et le relevé disque tournent en arrière-plan, les analyses de l'accueil sont gardées une heure (résultats datés) au lieu d'être refaites à chaque ouverture, et la durée d'ouverture de la fenêtre est affichée dans « Application ». Listes Démarrage, Services et Processus virtualisées (plus de plafond de 300/400 lignes).
- Windows : page « Mises à jour des logiciels » (liste `winget upgrade`, cases à cocher, une mise à jour à la fois, chaque réussite inscrite dans l'Historique ; winget toujours résolu depuis le paquet Microsoft protégé ; message clair si winget est absent ou antérieur à 1.4), page « Réseau » (cartes, Wi-Fi et force du signal, DNS en cours ; test de débit optionnel vers speed.cloudflare.com, annoncé et confirmé, jamais automatique) et page « Batterie » (usure, capacité d'origine et actuelle, cycles ; message pour les PC de bureau). Lectures sous jeton utilisateur ; l'élévation n'est demandée que si Windows refuse la lecture de la batterie.
- Windows : si une mise à jour automatique a été lancée mais que la version n'a pas changé au lancement suivant, l'application l'indique avec un lien vers la version.
- Windows : sécurité des nouveautés : les noms de disque de l'historique sont validés (« C: ») et échappés, la charge de la batterie n'est acceptée que comme entier, une politique CSP stricte (scripts « self » uniquement) s'ajoute à l'interface, l'historique d'espace disque et les étiquettes des ports USB sont écrits dans le magasin privé protégé en mode administrateur (plus dans %LOCALAPPDATA%), et une mise à jour de logiciel échouée n'est plus inscrite comme réussie.
- Windows : par sécurité, les étiquettes des ports USB, le réglage du nettoyage automatique (planificateur), le journal de nettoyage automatique et l'historique d'espace disque enregistrés par une version précédente dans %LOCALAPPDATA% ne sont pas repris en mode administrateur : ils sont désormais gardés dans le magasin privé protégé (réglages à refaire une fois). Les réglages de la barre des tâches restent dans le dossier de l'utilisateur (relus par un processus sans droits) mais ne sont plus lus ni écrits avec les droits administrateur.
- Windows : suivi de relecture. Le dossier de données n'est plus créé avec les droits administrateur (seulement sous jeton utilisateur, son chemin dérivant de variables modifiables par l'utilisateur) ; l'ancien historique des opérations de %LOCALAPPDATA% n'est plus lu du tout en mode administrateur (il repart dans le magasin privé protégé : l'ancien historique n'est pas repris) ; une tâche de nettoyage automatique créée sans fichier de réglage affichait « off » alors qu'elle tournait : la fréquence et l'exécutable sont relus dans le XML de la tâche (`schtasks /Query /XML`), l'exécutable est reciblé au lancement, et sinon l'interface indique « activé (fréquence à confirmer) ».
- Windows : correction du message « Microsoft Edge ne peut pas lire ni écrire dans son répertoire de données » (versions 2.4.x, installateur et application). Lancée en administrateur par l'invite UAC, l'application gardait les données de l'interface (WebView2) dans le magasin privé réservé aux administrateurs ; or WebView2 lance son navigateur avec le jeton de l'Explorateur, donc sans les droits administrateur, et il ne pouvait pas y écrire (mesuré sur un serveur Windows avec UAC actif). Le dossier suit maintenant l'Explorateur : s'il tourne sans droits, `%LOCALAPPDATA%\BoiteAOutils\WebView2-App-Admin` (et `WebView2-Setup-Admin` pour l'installateur) de son utilisateur, créé en empruntant son jeton et refusé s'il contient une jonction ; si l'Explorateur est élevé (UAC désactivé, compte Administrateur intégré) ou introuvable, le magasin privé, qui reste fermé aux comptes sans droits. Si l'interface ne démarre toujours pas, le message indique le dossier concerné et les pistes, et propose (sans l'ouvrir d'office) la page d'aide de Microsoft WebView2.
- Windows : l'accueil affichait parfois « Impossible d'afficher cette page — diskHistory is not defined » : l'interface démarrait avant le chargement de tous ses scripts ; elle attend désormais la fin du chargement de la page. La date « Analyse du … » du tableau de bord était fausse (millisecondes lues comme des secondes).
- Windows : durcissement autour de l'interface. Le cache du tableau de bord (désormais dans un dossier modifiable par l'utilisateur) est validé et échappé avant affichage ; en mode administrateur, les liens https et les pages `ms-settings:` sont ouverts par l'Explorateur de l'utilisateur, jamais par un ShellExecute élevé (associations modifiables par l'utilisateur), et les consoles système sont lancées par leur chemin complet dans System32. Les dossiers de Windows, de Program Files et de l'utilisateur (explorer.exe, DLL PawnIO, nettoyage, dossiers protégés, test de disque) sont lus par l'API Windows et non plus dans les variables d'environnement, modifiables par l'utilisateur. Les programmes et scripts lancés en administrateur (PowerShell, winget, outils Sysinternals, consoles système) ne reçoivent plus l'environnement de l'utilisateur : il est reconstruit à partir de l'API (dossier de Windows, dossier temporaire privé, PATH limité à Windows), et les scripts prennent le dossier de Windows par `[Environment]::GetFolderPath('Windows')`. SECURITY.md décrit la limite connue : le navigateur WebView2 tourne sans droits administrateur, un programme malveillant du même compte pourrait piloter l'interface élevée (dont `sysint.run`, qui accepte encore des arguments libres).
- Dernière installation manuelle : les versions antérieures ne contiennent pas ce système et doivent être mises à jour à la main une fois.
- macOS : mise à jour automatique (Sparkle 2) : vérification au lancement puis toutes les 24 h, menu « Boîte à outils › Rechercher les mises à jour… », réglage « Rechercher les mises à jour automatiquement » et bouton « Rechercher maintenant » dans Personnalisation. Chaque mise à jour est vérifiée par signature EdDSA avant installation ; seule connexion ajoutée : github.com ; aucune télémétrie.
- `macos/make_installer.sh` produit aussi l'archive de mise à jour (`.zip`) et l'`appcast.xml` signé (clé lue sur le volume chiffré, arrêt clair s'il est absent ; `RELEASE_TAG` requis). L'appcast est lu sur la release permanente `canal-maj-macos` (préversion), indépendante des releases Windows. `build.sh` embarque Sparkle et signe le bundle de l'intérieur vers l'extérieur.
- **Dernière installation manuelle** : la première version macOS contenant ce système doit être installée à la main ; les suivantes se mettront à jour seules.

### English

- Windows: signed automatic update. Check 10 s after launch then every 24 h (can be turned off in "Application", "Check now" button), "Version X available" banner with plain-text release notes, "Install" / "Later". The installer is downloaded into the protected private store, its minisign signature is verified on that very file (held open without write sharing until launch, no TOCTOU window), then it runs silently (`/S --relance`) and the app restarts. Refused when the signature is missing or invalid, when the version is not strictly newer, when the file exceeds 200 MB or when the file name differs. Only added connection: GitHub.
- CI: the installer is signed in the publication job (secrets `UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_KEY_PASSWORD`) and its `.sig` is published; tests for the update (versions, signature, addresses, protected store, junctions).
- Windows: light/dark theme following Windows (can be set in "Application", matching title bar); home dashboard with an overall health score out of 100, alerts (disk almost full, SMART status, drivers, software to update) and a 90-day disk space history (sampled at each launch, stored locally, with a time-to-full estimate).
- Windows: faster startup: scheduled-task repair and the disk sample run in the background, home checks are kept for an hour (dated results) instead of being redone at each visit, and the time to show the window is displayed in "Application". Startup, Services and Processes lists are virtualized (no more 300/400-row cap).
- Windows: "Software updates" page (`winget upgrade` list, checkboxes, one update at a time, each success logged in History; winget still resolved from the protected Microsoft package; clear message when winget is missing or older than 1.4), "Network" page (adapters, Wi-Fi and signal strength, DNS in use; optional speed test to speed.cloudflare.com, announced and confirmed, never automatic) and "Battery" page (wear, original and current capacity, cycles; message for desktop PCs). Reads run under the user token; elevation is requested only if Windows refuses to read the battery.
- Windows: if an automatic update was started but the version has not changed at next launch, the app says so with a link to the release.
- Windows: hardening of the new features: disk names in the history are validated ("C:") and escaped, battery charge is only accepted as an integer, a strict CSP (scripts from 'self' only) is added to the interface, the disk-space history and USB port labels are written to the protected private store when elevated (no longer in %LOCALAPPDATA%), and a failed software update is no longer logged as a success.
- Windows: for security, USB port labels, the automatic-cleaning schedule setting, the automatic-cleaning log and the disk-space history saved by a previous version in %LOCALAPPDATA% are not carried over in administrator mode: they are now kept in the protected private store (settings must be set again once). Taskbar settings stay in the user's folder (read by an unprivileged process) but are no longer read or written with administrator rights.
- Windows: review follow-up. The data folder is no longer created with administrator rights (only under the user token, as its path derives from user-modifiable variables); the old operation history in %LOCALAPPDATA% is no longer read at all in administrator mode (history restarts in the protected private store: the old history is not carried over); an automatic-cleaning task created without a settings file showed "off" while running: its frequency and executable are now read back from the task XML (`schtasks /Query /XML`), the executable is retargeted at launch, and otherwise the interface says "enabled (frequency to be confirmed)".
- Windows: fixed the "Microsoft Edge can't read and write to its data directory" message (versions 2.4.x, installer and app). When run as administrator through the UAC prompt, the app kept the interface data (WebView2) in the administrators-only private store, but WebView2 starts its browser with the Explorer's token, so without administrator rights, and it could not write there (measured on a Windows server with UAC on). The folder now follows Explorer: when it runs without rights, its user's `%LOCALAPPDATA%\BoiteAOutils\WebView2-App-Admin` (and `WebView2-Setup-Admin` for the installer), created while impersonating its token and refused if it contains a junction; when Explorer is elevated (UAC turned off, built-in Administrator account) or cannot be found, the private store, which stays closed to non-admin accounts. If the interface still cannot start, the message shows the folder involved and what to check, and offers (without opening it automatically) Microsoft's WebView2 help page.
- Windows: the home page sometimes showed "Can't display this page — diskHistory is not defined": the interface started before all its scripts were loaded; it now waits until the page has finished loading. The dashboard "Checked on …" date was wrong (milliseconds read as seconds).
- Windows: hardening around the interface. The dashboard cache (now in a user-writable folder) is validated and escaped before display; in administrator mode, https links and `ms-settings:` pages are opened by the user's Explorer, never by an elevated ShellExecute (user-modifiable associations), and system consoles are started from their full System32 path. The Windows, Program Files and user folders (explorer.exe, PawnIO DLL, cleanup, protected folders, disk test) are read through the Windows API instead of user-modifiable environment variables. Programs and scripts started as administrator (PowerShell, winget, Sysinternals tools, system consoles) no longer receive the user's environment: it is rebuilt from the API (Windows folder, private temporary folder, PATH limited to Windows), and scripts get the Windows folder from `[Environment]::GetFolderPath('Windows')`. SECURITY.md describes the known limitation: the WebView2 browser runs without administrator rights, so malware running under the same account could drive the elevated interface (including `sysint.run`, which still accepts free-form arguments).
- Last manual install: earlier versions do not contain this system and must be updated by hand once.
- macOS: automatic updates (Sparkle 2): checks at launch then every 24 h, "Boîte à outils › Check for Updates…" menu item, "Check for updates automatically" setting and "Check now" button in Customize. Every update is verified by an EdDSA signature before installation; the only added connection is github.com; no telemetry.
- `macos/make_installer.sh` now also produces the update archive (`.zip`) and a signed `appcast.xml` (key read from the encrypted volume, clear stop if missing; `RELEASE_TAG` required). The appcast is read from the permanent `canal-maj-macos` pre-release, independent of Windows releases. `build.sh` embeds Sparkle and signs the bundle inside-out.
- **Last manual install**: the first macOS version containing this system must be installed by hand; later ones will update themselves.

## Windows 2.4.1 · macOS 1.7.0 — 2026-12-11 — Sécurité / Security (Windows)

- `serde_json` 1.0.157 : corrige RUSTSEC-2026-0649, RUSTSEC-2026-0650 et RUSTSEC-2026-0659 (lecture de JSON non fiable). `serde` 1.0.230 (la 1.0.229 a été retirée). Aucune nouvelle fonctionnalité.
- `serde_json` 1.0.157: fixes RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659 (untrusted JSON parsing). `serde` 1.0.230 (1.0.229 was yanked). No new features.

## Windows 2.4.0 · macOS 1.7.0 — 2026-12-03 — Rapport et nettoyage automatique

- Dépendances : cookie 0.18.3 (RUSTSEC-2026-0594), url 2.5.9, xxhash-rust 0.8.21, wry 0.58, tao 0.38, windows et windows-sys 0.101 ; `winres` (abandonné) remplacé par `winresource`.
- macOS : `swift-tools-version` 6.0 avec vérification stricte de la concurrence.
- Rapport de santé exportable (Windows et macOS) : un seul fichier HTML autonome (matériel, espace disque, démarrage, capteurs, date). Nom d'utilisateur, nom de l'ordinateur et chemins personnels masqués par défaut.
- Nettoyage automatique planifié (quotidien, hebdomadaire, mensuel), désactivé par défaut : LaunchAgent utilisateur sur macOS, tâche planifiée utilisateur sans élévation sur Windows. Uniquement des catégories sûres (macOS : caches et journaux, envoyés à la Corbeille ; Windows : temporaires utilisateur, caches de navigateurs, d'applications et de Steam). Journal des opérations dans l'app.
- Nettoyage automatique : macOS ne déplace vers la Corbeille que les fichiers modifiés depuis plus d'un jour (plus de dossiers de caches actifs entiers), journal « déplacé vers la Corbeille » ; Windows : suppression définitive, annoncée dans l'interface. Agent/tâche réécrits vers l'exécutable courant au lancement, activation refusée depuis App Translocation, avertissement si la cible a disparu ; la désinstallation Windows supprime la tâche planifiée.
- Rapport : masquage insensible à la casse Unicode et du dossier de profil Windows ; erreurs et textes de la page Rapport traduits dans les 8 langues ; erreur claire si le chemin dépasse 261 caractères.

### English

- Dependencies: cookie 0.18.3 (RUSTSEC-2026-0594), url 2.5.9, xxhash-rust 0.8.21, wry 0.58, tao 0.38, windows and windows-sys 0.101; abandoned `winres` replaced by `winresource`.
- macOS: `swift-tools-version` 6.0 with strict concurrency checking.
- Exportable health report (Windows and macOS): one self-contained HTML file (hardware, disk space, startup, sensors, date). User name, computer name and personal paths hidden by default.
- Scheduled automatic cleaning (daily, weekly, monthly), off by default: per-user LaunchAgent on macOS, non-elevated per-user scheduled task on Windows. Safe categories only (macOS: caches and logs, moved to the Trash; Windows: user temp files, browser, app and Steam caches). Operation log shown in the app.
- Automatic cleaning: macOS moves only files unmodified for over a day to the Trash (no more whole active cache folders), log says "moved to the Trash"; Windows: permanent deletion, stated in the interface. Agent/task rewritten to the current executable at launch, activation refused from App Translocation, warning when the target is gone; the Windows uninstaller removes the scheduled task.
- Report: Unicode case-insensitive masking and masking of the Windows profile folder name; Report page texts and errors translated in 8 languages; clear error when the path exceeds 261 characters.

## Windows 2.3.2 · macOS 1.6.1 — 2026-11-08 — Sécurité

- Windows : composants de chemin de sauvegarde contraints et identifiants winget validés avant toute création de dossier.
- Profils WebView2 placés dans le magasin privé protégé ; l’Explorateur reçoit des arguments séparés au lieu d’une ligne de commande brute.
- Tests de régression pour les composants de chemin et les identifiants de paquets.
- Suppression de l’exécution JavaScript depuis un fichier temporaire dans les hooks de test ; journalisation de test échappée dans le dossier privé de l’application ; échappement des chemins et noms de fichiers dans les diagnostics de l’arbre de disque.

### English

- Windows: constrain backup path components and validate winget package IDs before creating directories.
- Store WebView2 profiles in protected private storage and pass Explorer structured arguments instead of a raw command line.
- Add regression tests for path components and package IDs.
- Remove temporary-file JavaScript execution from the test-hook build; escape test logs in the application's private data directory and escape paths/filenames in ignored disk-tree diagnostics.

## Windows 2.3.1 et macOS 1.6.1 — 2026-11-08 — Sécurité

- Windows : annulations et sauvegardes sensibles dans un nouveau magasin privé protégé ; anciennes entrées consultables sans reprise automatique de leur autorité d'annulation. Cache Sysinternals protégé, chaîne de signature contrôlée dans le contexte machine.
- Nettoyage des emplacements modifiables par l'utilisateur et opérations HKCU exécutés sans autorité administrateur ; rejet des racines/ancêtres reparse. Winget résolu uniquement depuis le paquet Microsoft protégé ; aucun repli alias/PATH élevé. Modules/outils PowerShell résolus depuis Windows.
- Suppression des fichiers de nettoyage individuels protégée elle aussi contre les jonctions ; historique, cache d'icônes, images à la une et raccourcis du bureau traités sous jeton utilisateur restreint.
- Le benchmark disque s’exécute sans privilèges élevés et utilise un fichier temporaire unique ouvert de façon exclusive, conservé sur le même handle pendant toute la mesure.
- Native Windows regressions cover restricted child/thread tokens, protected-state access, root/ancestor junctions, normal user/system cleanup, history replay, Authenticode and HKCU uninstaller authority.
- Création atomique des dossiers avec propriétaire/DACL protégés dès l'origine ; refus d'une création concurrente non fiable. Migration par défaut vers un emplacement protégé, sans suivre les anciens dossiers non fiables ; rJb désactive l'ancien démarrage élevé avant migration.
- Create directories atomically with protected ownership/DACLs; reject an untrusted concurrent creator. Default upgrades choose a protected location and do not traverse unsafe old folders; rJb disables unsafe previous elevated startup before migration.
- Identification des programmes : alternatives des expressions régulières explicitement ancrées, sans changement du classement attendu.
- Chargement des traductions : chemins HTML constants ; lecture bornée des ressources de version et tableau réseau natif corrigé. Éditeur documenté dans EDITEUR.md.
- Translation loading uses constant paths; version resources are bounds-checked and flexible network-table access is corrected.
- Windows : rejet des chemins ambigus (`..`, noms de périphériques, flux alternatifs), résolution des chemins et rejet des jonctions/reparse points pour l'installation.
- Les droits réels des dossiers et de leurs parents sont vérifiés. Le propriétaire et la DACL sont explicitement protégés ; une erreur de protection arrête l'installation avant la copie des exécutables.
- Copie vers un fichier temporaire nouveau, puis protection et vérification avant remplacement.
- macOS : point d’entrée Swift Package pour permettre l’analyse CodeQL des sources natives.
- CI : Actions épinglées à des SHA, compilation en lecture seule et publication isolée avec droits d'écriture. Tests de régression Windows des ACL et jonctions.
- macOS : les noms de fichiers ZIP/TAR sont séparés des options de l’outil ; la compression ZIP multiple n’utilise plus de shell.

### English

- Windows: reject ambiguous install paths and reparse points; validate resolved paths and actual directory/parent permissions.
- Protect and verify ownership/DACLs; abort on security failures. Stage binaries in new files and verify permissions before replacement.
- Pin Actions to commit SHAs, isolate release write permissions and run native Windows security regression tests.
- macOS 1.6.1 separates user filenames from ZIP/TAR options and removes the ZIP shell command.


## Windows 2.3.0 et macOS 1.6 — 2026-11-07

- Interface en huit langues : français, anglais, espagnol, allemand, italien, portugais, chinois simplifié et japonais ; choix automatique et sélecteur de langue.
- Nouvel onglet de recherche de fichiers et dossiers sur Windows/macOS : index local en mémoire, jokers, recherche dans le chemin, filtres taille/date/type, tri et copie du chemin.
- Windows : filtres de statut ou de taille dans Démarrage, Services, Processus, Applications, Sysinternals et Historique ; filtres par taille pour les installateurs et archives oubliés, sélection et désélection groupées dans les listes utiles. Les éléments masqués par un filtre sont décochés.
- macOS : sélection et désélection groupées dans Nettoyage, Gros fichiers et Restes d'applications.
- Traduction Windows : les valeurs dynamiques restent des nœuds texte, sans interprétation HTML.
- README en anglais, français et espagnol ; captures anglaises réalisées avec des données de démonstration.

### English

- Interface in eight languages: French, English, Spanish, German, Italian, Portuguese, Simplified Chinese and Japanese, with automatic detection and a language selector.
- New file/folder search tab on Windows/macOS: session-local index, wildcards, full-path matching, type/size/date filters, sorting and path copying.
- Windows: contextual filters in Startup, Services, Processes, Apps, Sysinternals and History; size filters for forgotten installers and archives, and bulk selection in relevant lists. Filtering clears hidden selections.
- macOS: select/deselect all in Cleanup, Large files and App leftovers.
- Windows translation: dynamic values stay in text nodes and are never interpreted as HTML.
- English, French and Spanish READMEs; English screenshots use demonstration data.

## Windows 2.2.0 et macOS 1.5 — 2026-11-05 — Publication open source

- Code publié sous licence GNU GPL v3 ou ultérieure.
- Nouvelle page **Mes logiciels** (Windows et macOS) : les autres logiciels de l'auteur, avec le lien de téléchargement officiel ; crédit « jeremdevgit » dans l'application, l'installateur et les propriétés du fichier.
- **Installateur macOS** : l'ancienne version est fermée et retirée automatiquement avant l'installation ; installateurs produits dans `dist/` avec leurs empreintes SHA-256.
- **Windows** : l'installateur n'embarque plus les autres logiciels (téléchargement depuis leur page officielle) ; l'interface n'ouvre que des adresses d'une liste fixe, toujours sans droits administrateur.
- Versions Windows construites par GitHub Actions, avec contrôle automatique (aucun chemin ni identifiant de la machine de construction, aucune dépendance au Runtime Visual C++).

## Windows 2.1.0 — macOS 1.4

- Désinstallation automatique de la version précédente par l'installateur Windows (y compris une version installée ailleurs) ; historique et réglages conservés.
- Barre des tâches transparente, Mode Dieu, tests de stabilité, diagnostic avancé, ports USB et câbles, capteurs (Windows).
- Câbles & ports, capteurs, disques, écrans, sécurité, utilitaires, autorisations (macOS).
