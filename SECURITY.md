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

## Known limitation (Windows)

When Boîte à outils runs as administrator after the UAC prompt, Microsoft's WebView2 component still runs its browser (which displays the interface) **without** administrator rights, at medium integrity, under the desktop user. This is how WebView2 is designed, and the interface data folder is therefore kept in that user's folder. As a consequence, a malicious program already running under the same user account, without administrator rights, could drive the elevated interface and ask it for the operations it offers. Every request is validated on the elevated side (fixed list of commands, addresses and system tools; paths and names checked), but that is not yet a full barrier. In particular, launching a Sysinternals tool (`sysint.run`, for example PsExec64) still accepts free-form arguments: from the interface, such a program could therefore run a command with administrator rights. Planned hardening: restricting those arguments, confirmation of sensitive operations in a separate window owned by the elevated process, and a closed list of operations accepted from the interface.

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

## Limite connue (Windows)

Quand la Boîte à outils tourne en administrateur après l'invite UAC, le composant WebView2 de Microsoft fait quand même tourner son navigateur (celui qui affiche l'interface) **sans** les droits administrateur, en intégrité moyenne, sous l'utilisateur du bureau. C'est le fonctionnement prévu de WebView2, et le dossier de données de l'interface est donc gardé dans le dossier de cet utilisateur. Conséquence : un programme malveillant qui tourne déjà sous le même compte, sans droits administrateur, pourrait piloter l'interface élevée et lui demander les opérations qu'elle propose. Chaque demande est vérifiée côté élevé (liste fixe de commandes, d'adresses et d'outils système ; chemins et noms contrôlés), mais ce n'est pas encore une barrière complète. En particulier, le lancement d'un outil Sysinternals (`sysint.run`, par exemple PsExec64) accepte encore des arguments libres : depuis l'interface, un tel programme pourrait donc faire exécuter une commande avec les droits administrateur. Renforcement prévu : restriction de ces arguments, confirmation des opérations sensibles dans une fenêtre distincte appartenant au processus élevé, et liste fermée des opérations acceptées depuis l'interface.
