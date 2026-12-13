# Security

**English** · [Français](#sécurité)

## Reporting a vulnerability

Please **do not** open a public issue for a security flaw.
Use GitHub's private reporting: the repository's **Security** tab → **Report a vulnerability**.
Describe the problem, the version affected, the steps to reproduce it and, if possible, a suggested fix.
You will get an answer as soon as possible; the fix will ship in a new release, crediting you if you agree.

## Supported versions

Only the latest release (*Releases* page) receives fixes.

## What the software guarantees

- No data is sent: no telemetry, no account. The only connection of the automatic update (Windows) is GitHub (api.github.com, github.com, objects.githubusercontent.com, release-assets.githubusercontent.com); every installer is signed with minisign, downloaded into the protected private store and verified on that very file before it runs.
- Windows: installed in a folder that only administrators can modify; system libraries loaded from System32 only; the interface can only open addresses taken from a fixed list; links opened without administrator rights.
- macOS: the installer package always installs into /Applications, owned by the system (root).

## Out of scope

- Boîte à outils runs with administrator rights to change Windows: malware that is already administrator on the machine isn't a scenario it can protect against.
- The executables aren't signed with a paid certificate (SmartScreen / Gatekeeper warning): check the SHA-256 hash published with each release.

## Elevated mode and the WebView2 browser (Windows)

When Boîte à outils runs as administrator after the UAC prompt, Microsoft's WebView2 component still runs its browser (which displays the interface) **without** administrator rights, at medium integrity, under the desktop user. This is how WebView2 is designed, and the interface data folder is therefore kept in that user's folder. A malicious program already running under the same user account, without administrator rights, could therefore drive that browser and send messages that the elevated host executes. Since version 2.6.0 this route is closed as follows:

- **Closed command table**: every command the interface can send is classified in a single table (read-only or sensitive); a command that is not in the table is refused. A test checks that every command handled by the host is classified.
- **Native confirmation**: in administrator mode, every sensitive command (changing a service, the registry, startup entries, deleting files, installing, cleaning, running a tool, undoing a change…) opens a Windows dialog created by the elevated host process itself, owned by the main window, with "No" as the default button. Its text is built in Rust only from the validated arguments (exact targets: service name and new state, the paths to delete, the package, the tool and preset, the cleanup categories, the registry values…), cleaned of control and direction characters and truncated, in the language of the application; it never contains text supplied by the page. Each request is confirmed separately (no "remember", no session authorization), grouped actions show their whole list in one dialog, dialogs are shown one at a time, and excess pending requests are refused. A refusal returns "cancelled by the user" and nothing is changed. The dialog belongs to the elevated process: a program at medium integrity cannot click it (UIPI).
- **Closed argument lists**: service names and states, registry values (only the ones the application manages, with their two known values), startup entries, winget package identifiers, DNS servers, repair tools, consoles and addresses opened are all checked before any confirmation; file actions refuse relative, UNC, `\\?\`, alternate-data-stream, wildcard, junction and system paths. `sysint.run` no longer accepts free arguments: a command-line Sysinternals tool only runs with a read-only preset from a Rust table, graphical tools run without arguments, and PsExec is no longer offered.
- **Test hook**: the automatic answer used by the CI exists only behind the `test-hooks` Cargo feature (off by default, never read from the environment); the release build does not enable it and refuses to ship if its marker is found in the executable.

What remains: there is no secure desktop, so a window in the foreground could hide the dialog text; repeated requests can cause fatigue; search, tree and scan commands list, with elevated rights, file names reserved to administrators; `journal.add` can write fake History entries; a read-only command can still read system information (processes, services, drivers, installed programs…); a program that already has administrator rights is not covered; a user who clicks "Yes" on a request they did not initiate authorizes it; without elevation (limited mode) there is no confirmation because nothing is gained.

---

# Sécurité

[English](#security) · **Français**

## Signaler une vulnérabilité

Merci de **ne pas** ouvrir de ticket public pour une faille de sécurité.
Utilise le signalement privé de GitHub : onglet **Security** du dépôt → **Report a vulnerability**.
Décris le problème, la version concernée, les étapes pour le reproduire et, si possible, une piste de correction.
Tu recevras une réponse dès que possible ; la correction sera publiée dans une nouvelle version, avec ton accord pour être cité.

## Versions suivies

Seule la dernière version publiée (page *Releases*) reçoit des correctifs.

## Ce que garantit le logiciel

- Aucune donnée n'est envoyée : pas de télémétrie, pas de compte. La seule connexion de la mise à jour automatique (Windows) est GitHub (api.github.com, github.com, objects.githubusercontent.com, release-assets.githubusercontent.com) ; chaque installateur est signé avec minisign, téléchargé dans le magasin privé protégé et vérifié sur ce fichier même avant d'être lancé.
- Windows : installation dans un dossier modifiable uniquement par les administrateurs ; bibliothèques système chargées depuis System32 uniquement ; l'interface ne peut ouvrir que des adresses tirées d'une liste fixe ; liens ouverts sans droits administrateur.
- macOS : paquet d'installation qui installe toujours dans /Applications, appartenant au système (root).

## Hors périmètre

- La Boîte à outils fonctionne avec les droits administrateur pour modifier Windows : un logiciel malveillant déjà administrateur sur la machine n'est pas un scénario contre lequel elle peut protéger.
- Les exécutables ne sont pas signés par un certificat payant (avertissement SmartScreen / Gatekeeper) : vérifie l'empreinte SHA-256 publiée avec chaque version.

## Mode administrateur et navigateur WebView2 (Windows)

Quand la Boîte à outils tourne en administrateur après l'invite UAC, le composant WebView2 de Microsoft fait quand même tourner son navigateur (celui qui affiche l'interface) **sans** les droits administrateur, en intégrité moyenne, sous l'utilisateur du bureau. C'est le fonctionnement prévu de WebView2, et le dossier de données de l'interface est donc gardé dans le dossier de cet utilisateur. Un programme malveillant qui tourne déjà sous le même compte, sans droits administrateur, pourrait donc piloter ce navigateur et envoyer des messages que l'hôte élevé exécute. Depuis la version 2.6.0 cette voie est fermée ainsi :

- **Table fermée des commandes** : chaque commande que l'interface peut envoyer est classée dans une table unique (lecture seule ou sensible) ; une commande absente de la table est refusée. Un test vérifie que chaque commande traitée par l'hôte est classée.
- **Confirmation native** : en mode administrateur, toute commande sensible (modifier un service, le registre, un programme au démarrage, supprimer des fichiers, installer, nettoyer, lancer un outil, annuler une modification…) ouvre une boîte de dialogue Windows créée par le processus hôte élevé lui-même, appartenant à la fenêtre principale, avec « Non » comme bouton par défaut. Son texte est construit en Rust à partir des seuls arguments validés (cibles exactes : nom du service et nouvel état, chemins à supprimer, paquet, outil et préréglage, catégories de nettoyage, valeurs du registre…), nettoyé des caractères de contrôle et de direction, tronqué, dans la langue de l'application ; il ne contient jamais de texte fourni par la page. Chaque demande est confirmée séparément (pas de « se souvenir », aucune autorisation de session), les actions groupées montrent toute leur liste en une seule boîte, les boîtes s'affichent une à la fois et les demandes en trop sont refusées. Un refus renvoie « annulé par l'utilisateur » et rien n'est modifié. La boîte appartient au processus élevé : un programme en intégrité moyenne ne peut pas cliquer dessus (UIPI).
- **Listes fermées d'arguments** : noms et états de services, valeurs du registre (seulement celles que l'application gère, avec leurs deux valeurs connues), entrées de démarrage, identifiants de paquets winget, serveurs DNS, outils de réparation, consoles et adresses ouvertes sont vérifiés avant toute confirmation ; les actions sur les fichiers refusent les chemins relatifs, UNC, `\\?\`, flux de données alternatifs, jokers, jonctions et dossiers système. `sysint.run` n'accepte plus d'arguments libres : un outil Sysinternals en ligne de commande ne se lance qu'avec un préréglage en lecture seule d'une table Rust, les outils à fenêtre sans argument, et PsExec n'est plus proposé.
- **Crochet de test** : la réponse automatique utilisée par la CI n'existe que derrière la fonctionnalité Cargo `test-hooks` (désactivée par défaut, jamais lue dans l'environnement) ; la version distribuée ne l'active pas et la construction refuse de livrer si son marqueur est trouvé dans l'exécutable.

Ce qui reste : il n'y a pas de bureau sécurisé, donc une fenêtre au premier plan peut masquer le texte de la boîte ; des demandes répétées peuvent lasser ; les commandes de recherche, d'arborescence et d'analyse listent, avec les droits élevés, des noms de fichiers réservés aux administrateurs ; `journal.add` peut écrire de fausses entrées dans l'Historique ; une commande en lecture seule peut toujours lire des informations système (processus, services, pilotes, programmes installés…) ; un programme qui a déjà les droits administrateur n'est pas concerné ; un utilisateur qui clique « Oui » sur une demande qu'il n'a pas faite l'autorise ; sans élévation (mode limité) il n'y a pas de confirmation, rien n'étant gagné.
