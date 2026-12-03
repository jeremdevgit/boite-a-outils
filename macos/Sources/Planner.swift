// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
import SwiftUI
import AppKit

// MARK: - Nettoyage automatique (LaunchAgent de l'utilisateur, sans droits administrateur)

enum AutoCleanFrequency: String, CaseIterable, Identifiable {
    case off, daily, weekly, monthly
    var id: String { rawValue }

    var title: String {
        switch self {
        case .off: String(localized: "Désactivé")
        case .daily: String(localized: "Tous les jours")
        case .weekly: String(localized: "Toutes les semaines")
        case .monthly: String(localized: "Tous les mois")
        }
    }

    /// StartCalendarInterval de launchd (heure locale). Weekday 0 = dimanche.
    var calendar: [String: Int]? {
        switch self {
        case .off: nil
        case .daily: ["Hour": 12, "Minute": 30]
        case .weekly: ["Weekday": 0, "Hour": 12, "Minute": 30]
        case .monthly: ["Day": 1, "Hour": 12, "Minute": 30]
        }
    }

    static func from(calendar c: [String: Any]?) -> AutoCleanFrequency? {
        guard let c else { return nil }
        if c["Day"] != nil { return .monthly }
        if c["Weekday"] != nil { return .weekly }
        return c["Hour"] != nil ? .daily : nil
    }
}

enum AutoClean {
    static let label = "com.boiteaoutils.mac.autoclean"
    static let flag = "--auto-clean"
    /// Catégories que le nettoyage automatique peut toucher : caches et journaux que les apps
    /// recréent seules. Jamais la corbeille, les sauvegardes iPhone, Mail, les installeurs,
    /// les téléchargements, les fichiers de développement ni les états de fenêtres.
    static let safeIDs: Set<String> = ["caches", "logs"]
    /// Éléments ajoutés depuis moins de ce nombre de jours : ignorés.
    static let minAgeDays = 1

    /// Dossier des LaunchAgents (modifiable par les tests).
    nonisolated(unsafe) static var agentsDir = FS.home.appendingPathComponent("Library/LaunchAgents")
    /// Faux dans les tests : le plist est écrit mais launchd n'est pas sollicité.
    nonisolated(unsafe) static var useLaunchctl = true
    nonisolated(unsafe) static var logURL = FS.home.appendingPathComponent("Library/Logs/BoiteAOutils/nettoyage-auto.log")

    static var plistURL: URL { agentsDir.appendingPathComponent("\(label).plist") }
    static var domain: String { "gui/\(getuid())" }

    /// Contenu du LaunchAgent : l'app elle-même, en mode sans interface, à l'heure choisie.
    static func plist(_ freq: AutoCleanFrequency, executable: String) -> [String: Any]? {
        guard let cal = freq.calendar else { return nil }
        return [
            "Label": label,
            "ProgramArguments": [executable, flag],
            "StartCalendarInterval": cal,
            "RunAtLoad": false,
            "LimitLoadToSessionType": "Aqua",
            "ProcessType": "Background",
            "LowPriorityIO": true,
        ]
    }

    static var installedPlist: [String: Any]? {
        guard let d = NSDictionary(contentsOf: plistURL) as? [String: Any], d["Label"] as? String == label else { return nil }
        return d
    }

    static var installedFrequency: AutoCleanFrequency? {
        AutoCleanFrequency.from(calendar: installedPlist?["StartCalendarInterval"] as? [String: Any])
    }

    /// Exécutable visé par l'agent installé.
    static var installedExecutable: String? { (installedPlist?["ProgramArguments"] as? [String])?.first }

    /// Vrai si l'agent est installé mais que son exécutable n'existe plus (app déplacée ou supprimée).
    static var targetMissing: Bool {
        guard let e = installedExecutable else { return false }
        return !FileManager.default.fileExists(atPath: e)
    }

    /// App lancée depuis un emplacement temporaire (App Translocation) : le chemin disparaîtra.
    static func isTranslocated(_ executable: String) -> Bool { executable.contains("/AppTranslocation/") }

    /// Au lancement : réécrit l'agent vers l'exécutable courant s'il pointe ailleurs ; le retire s'il est illisible.
    /// Renvoie vrai si l'agent a été réécrit.
    @discardableResult
    static func repair(executable: String = Bundle.main.executablePath ?? "") -> Bool {
        guard FS.exists(plistURL) else { return false }
        guard let freq = installedFrequency else { _ = apply(.off); return false }
        guard !executable.isEmpty, !isTranslocated(executable), installedExecutable != executable else { return false }
        return apply(freq, executable: executable) == nil
    }

    /// Active (ou remplace) la planification ; `.off` retire l'agent et son fichier.
    @discardableResult
    static func apply(_ freq: AutoCleanFrequency, executable: String = Bundle.main.executablePath ?? "") -> String? {
        if freq != .off && isTranslocated(executable) {
            return String(localized: "L'application tourne depuis un emplacement temporaire. Déplacez-la dans le dossier Applications, puis relancez-la.")
        }
        if useLaunchctl { _ = Shell.exec("/bin/launchctl", ["bootout", "\(domain)/\(label)"]) }
        guard let dict = plist(freq, executable: executable) else {
            do { if FS.exists(plistURL) { try FS.fm.removeItem(at: plistURL) } } catch { return error.localizedDescription }
            return nil
        }
        guard !executable.isEmpty else { return "executable" }
        do {
            try FS.fm.createDirectory(at: agentsDir, withIntermediateDirectories: true)
            let data = try PropertyListSerialization.data(fromPropertyList: dict, format: .xml, options: 0)
            try data.write(to: plistURL, options: .atomic)
        } catch { return error.localizedDescription }
        if useLaunchctl {
            let r = Shell.exec("/bin/launchctl", ["bootstrap", domain, plistURL.path])
            if !r.ok { try? FS.fm.removeItem(at: plistURL); return r.output }
        }
        return nil
    }

    // MARK: Exécution sans interface

    struct Outcome: Equatable { let id: String; let freed: Int64; let removed: Int; let failed: Int }

    /// Cibles autorisées parmi `targets` (liste blanche + suppression jamais définitive).
    static func allowed(_ targets: [CleanTarget]) -> [CleanTarget] {
        targets.filter { safeIDs.contains($0.id) }.map { var t = $0; t.olderThanDays = max(t.olderThanDays ?? 0, minAgeDays); return t }
    }

    /// Fichiers (jamais les dossiers ni les liens) de la cible modifiés depuis plus de `minAgeDays` jours.
    /// Les dossiers de premier niveau exclus ou ignorés par l'utilisateur sont sautés.
    static func oldFiles(in t: CleanTarget, ignored: Set<String>, now: Date) -> [(url: URL, size: Int64)] {
        let skipNames: Set<String> = [".DS_Store", ".localized"]
        let keys: [URLResourceKey] = [.isRegularFileKey, .isSymbolicLinkKey, .contentModificationDateKey, .totalFileAllocatedSizeKey, .fileAllocatedSizeKey]
        let limit = Double(max(t.olderThanDays ?? 0, minAgeDays)) * 86_400
        var out: [(URL, Int64)] = []
        for r in t.roots {
            let base = r.hasPrefix("/") ? URL(fileURLWithPath: r) : FS.home.appendingPathComponent(r)
            let baseDepth = base.pathComponents.count
            guard let en = FS.fm.enumerator(at: base, includingPropertiesForKeys: keys, options: [], errorHandler: { _, _ in true }) else { continue }
            for case let u as URL in en {
                let name = u.lastPathComponent
                if (u.pathComponents.count == baseDepth + 1 && t.excluded.contains(name)) || ignored.contains(u.path) { en.skipDescendants(); continue }
                if skipNames.contains(name) { continue }
                guard let v = try? u.resourceValues(forKeys: Set(keys)), v.isSymbolicLink != true, v.isRegularFile == true else { continue }
                guard let d = v.contentModificationDate, now.timeIntervalSince(d) >= limit else { continue }
                out.append((url: u, size: Int64(v.totalFileAllocatedSize ?? v.fileAllocatedSize ?? 0)))
            }
        }
        return out
    }

    /// Met à la corbeille (annulable) les fichiers anciens des catégories autorisées.
    static func run(targets: [CleanTarget] = CleanTarget.all, ignored: Set<String> = IgnoreList.get("cleaner"), now: Date = Date(),
                    remove: (URL) throws -> Void = { try FS.remove($0, permanently: false) }) -> [Outcome] {
        var out: [Outcome] = []
        for t in allowed(targets) {
            var freed: Int64 = 0, removed = 0, failed = 0
            for f in oldFiles(in: t, ignored: ignored, now: now) {
                do { try remove(f.url); freed += f.size; removed += 1 } catch { failed += 1 }
            }
            out.append(Outcome(id: t.id, freed: freed, removed: removed, failed: failed))
        }
        return out
    }

    static func logLine(date: String, _ o: Outcome) -> String {
        let id = o.id.replacingOccurrences(of: "\t", with: " ").replacingOccurrences(of: "\n", with: " ")
        return "\(date)\t\(id)\t\(o.freed)\t\(o.removed)\t\(o.failed)"
    }

    static func appendLog(_ outcomes: [Outcome], date: Date = Date()) {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH:mm"
        let text = outcomes.map { logLine(date: f.string(from: date), $0) + "\n" }.joined()
        guard !text.isEmpty else { return }
        try? FS.fm.createDirectory(at: logURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        if let h = try? FileHandle(forWritingTo: logURL) {
            h.seekToEndOfFile(); h.write(Data(text.utf8)); try? h.close()
        } else { try? text.write(to: logURL, atomically: true, encoding: .utf8) }
    }

    /// Dernières lignes du journal : (date, catégorie, libéré, ignorés).
    static func recentLog(limit: Int = 30) -> [(date: String, id: String, freed: Int64, failed: Int)] {
        let text = (try? String(contentsOf: logURL, encoding: .utf8)) ?? ""
        let rows = text.split(separator: "\n").compactMap { line -> (String, String, Int64, Int)? in
            let p = line.split(separator: "\t", omittingEmptySubsequences: false)
            guard p.count == 5, let freed = Int64(p[2]), let failed = Int(p[4]) else { return nil }
            return (String(p[0]), String(p[1]), freed, failed)
        }
        return Array(rows.suffix(limit).reversed()).map { (date: $0.0, id: $0.1, freed: $0.2, failed: $0.3) }
    }

    /// Point d'entrée de `--auto-clean` (lancé par launchd).
    static func runHeadless() {
        appendLog(run())
    }
}

// MARK: - Rapport de santé

struct ReportData {
    var date = ""
    var computer = "", user = "", home = ""
    var os = "", model = "", chip = ""
    var memTotal: Int64 = 0, diskTotal: Int64 = 0, diskFree: Int64 = 0
    var uptime: TimeInterval = 0
    var battery = ""
    var startup: [(name: String, enabled: Bool, program: String)] = []
    var sensors: [(group: String, items: [(name: String, value: Double)])] = []
}

enum HealthReport {
    static func isWordChar(_ c: Character?) -> Bool { c.map { $0.isLetter || $0.isNumber || $0 == "_" } ?? false }

    /// Remplace `needle` (casse ASCII ignorée) ; avec `bounded`, seulement comme mot entier.
    static func replace(_ text: String, _ needle: String, with by: String, bounded: Bool) -> String {
        guard !needle.isEmpty else { return text }
        let chars = Array(text), n = Array(needle)
        func low(_ c: Character) -> String { c.lowercased() }
        var out = "", i = 0
        while i < chars.count {
            if i + n.count <= chars.count, (0..<n.count).allSatisfy({ low(chars[i + $0]) == low(n[$0]) }) {
                let before: Character? = i > 0 ? chars[i - 1] : nil
                let after: Character? = i + n.count < chars.count ? chars[i + n.count] : nil
                if !bounded || (!isWordChar(before) && !isWordChar(after)) { out += by; i += n.count; continue }
            }
            out.append(chars[i]); i += 1
        }
        return out
    }

    /// Masque le dossier personnel (d'abord), puis le nom d'utilisateur et celui de l'ordinateur.
    static func redact(_ text: String, user: String, home: String, computer: String) -> String {
        var s = text
        var h = home
        while h.count > 1 && h.hasSuffix("/") { h.removeLast() }
        if h.count > 1 { s = replace(s, h, with: "~", bounded: false) }
        if user.count >= 2 { s = replace(s, user, with: String(localized: "utilisateur"), bounded: true) }
        if computer.count >= 2 { s = replace(s, computer, with: String(localized: "ordinateur"), bounded: true) }
        return s
    }

    static func duration(_ t: TimeInterval) -> String {
        let f = DateComponentsFormatter()
        f.allowedUnits = [.day, .hour, .minute]; f.unitsStyle = .short; f.maximumUnitCount = 2
        return f.string(from: t) ?? ""
    }

    static func esc(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;").replacingOccurrences(of: "'", with: "&#39;")
    }

    static func html(_ d: ReportData, redact hide: Bool) -> String {
        func m(_ s: String) -> String { esc(hide ? redact(s, user: d.user, home: d.home, computer: d.computer) : s) }
        func row(_ k: String, _ v: String) -> String { v.isEmpty ? "" : "<tr><th>\(esc(k))</th><td>\(v)</td></tr>" }
        func section(_ title: String, _ body: String, table: Bool = true) -> String {
            "<h2>\(esc(title))</h2>" + (body.isEmpty ? "<p class=\"muted\">\(esc(String(localized: "Aucune donnée")))</p>" : (table ? "<table>\(body)</table>" : body))
        }
        var hw = row(String(localized: "Ordinateur"), m(d.computer)) + row(String(localized: "Utilisateur"), m(d.user))
        hw += row(String(localized: "Système"), m(d.os)) + row(String(localized: "Modèle"), m(d.model)) + row(String(localized: "Processeur"), m(d.chip))
        if d.memTotal > 0 { hw += row(String(localized: "Mémoire"), esc(formatBytes(d.memTotal))) }
        if !d.battery.isEmpty { hw += row(String(localized: "Batterie"), esc(d.battery)) }
        if d.uptime > 0 { hw += row(String(localized: "Allumé depuis"), esc(Self.duration(d.uptime))) }
        var disk = ""
        if d.diskTotal > 0 {
            let used = Int(Double(d.diskTotal - d.diskFree) / Double(d.diskTotal) * 100)
            disk = "<tr><th>/</th><td>\(esc(String(localized: "\(formatBytes(d.diskFree)) libres sur \(formatBytes(d.diskTotal))"))) (\(used) %)<div class=\"bar\"><i style=\"width:\(used)%\"></i></div></td></tr>"
        }
        let startup = d.startup.map { "<tr><th>\(m($0.name))</th><td>\(esc($0.enabled ? String(localized: "Actif") : String(localized: "Désactivé")))<div class=\"cmd\">\(m($0.program))</div></td></tr>" }.joined()
        let sensors = d.sensors.filter { !$0.items.isEmpty }.map { g in
            "<h3>\(esc(g.group))</h3><table>" + g.items.map { row($0.name, esc(String(format: "%.1f", $0.value))) }.joined() + "</table>"
        }.joined()
        let privacy = hide ? String(localized: "Nom d'utilisateur et chemins personnels masqués.") : String(localized: "Ce rapport contient votre nom d'utilisateur et vos chemins personnels.")
        return """
        <!DOCTYPE html>
        <html lang="\(esc(Langue.html))"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
        <title>\(esc(String(localized: "Rapport de santé"))) — \(esc(d.date))</title>
        <style>body{font:15px/1.5 -apple-system,system-ui,sans-serif;max-width:860px;margin:2rem auto;padding:0 1rem;color:#1d2330}h1{margin-bottom:0}h2{margin-top:2rem;border-bottom:1px solid #d5d9e2;padding-bottom:.2rem}h3{margin:1rem 0 .2rem}table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:.3rem .5rem;border-bottom:1px solid #eceff4;vertical-align:top}th{width:32%;font-weight:600}.muted,.cmd{color:#6b7385;font-size:.85em;word-break:break-all}.bar{height:6px;background:#e3e7ee;border-radius:3px;margin-top:3px}.bar i{display:block;height:100%;background:#3b82f6;border-radius:3px}@media(prefers-color-scheme:dark){body{background:#12151c;color:#e6e9f0}h2,th,td{border-color:#2a3040}.bar{background:#2a3040}}</style></head><body>
        <h1>\(esc(String(localized: "Rapport de santé")))</h1>
        <p class="muted">\(esc(String(localized: "Généré le"))) \(esc(d.date)) · \(esc(String(localized: "Boîte à outils")))<br>\(esc(privacy))</p>
        \(section(String(localized: "Matériel"), hw))\(section(String(localized: "Espace disque"), disk))\(section(String(localized: "Démarrage"), startup))\(section(String(localized: "Capteurs"), sensors, table: false))
        </body></html>
        """
    }

    /// Rassemble les informations (lecture seule) ; à appeler hors du fil principal sauf `startup`.
    static func collect(startup: [LaunchItem]) -> ReportData {
        let info = SystemInfo.collect()
        var d = ReportData()
        let f = DateFormatter()
        f.dateStyle = .medium; f.timeStyle = .short
        d.date = f.string(from: Date())
        d.computer = info.computerName
        d.user = NSUserName()
        d.home = FS.home.path
        d.os = info.osVersion; d.model = info.model; d.chip = info.chip
        d.memTotal = info.memTotal; d.diskTotal = info.diskTotal; d.diskFree = info.diskFree
        d.uptime = info.uptime
        if let b = info.battery {
            d.battery = [b.percent.map { "\($0) %" }, b.cycles.map { String(localized: "\($0) cycles") }, b.condition].compactMap { $0 }.joined(separator: " · ")
        }
        d.startup = startup.filter { !$0.isApple }.map { (name: $0.label, enabled: $0.enabled, program: $0.program) }
        let grouped = Dictionary(grouping: Sensors.readAll(), by: \.group)
        d.sensors = grouped.keys.sorted().map { k in (group: k, items: grouped[k]!.sorted { $0.key < $1.key }.map { (name: $0.key, value: $0.value) }) }
        return d
    }
}

// MARK: - Interface

final class PlannerModel: ObservableObject, @unchecked Sendable {
    @Published var frequency: AutoCleanFrequency = AutoClean.installedFrequency ?? .off
    @Published var targetMissing = AutoClean.targetMissing
    @Published var message: String?
    @Published var busy = false
    @Published var redact = true
    @Published var log: [(date: String, id: String, freed: Int64, failed: Int)] = AutoClean.recentLog()

    func reload() { frequency = AutoClean.installedFrequency ?? .off; targetMissing = AutoClean.targetMissing; log = AutoClean.recentLog() }

    func setFrequency(_ f: AutoCleanFrequency) {
        if let err = AutoClean.apply(f) { message = String(localized: "Nettoyage automatique impossible : \(err)") }
        else { message = f == .off ? String(localized: "Nettoyage automatique désactivé") : String(localized: "Nettoyage automatique activé") }
        reload()
    }

    func createReport(startup: [LaunchItem]) {
        busy = true
        let hide = redact
        DispatchQueue.global(qos: .userInitiated).async {
            let html = HealthReport.html(HealthReport.collect(startup: startup), redact: hide)
            DispatchQueue.main.async {
                self.busy = false
                let panel = NSSavePanel()
                panel.allowedContentTypes = [.html]
                let f = DateFormatter(); f.locale = Locale(identifier: "en_US_POSIX"); f.dateFormat = "yyyy-MM-dd"
                panel.nameFieldStringValue = "Rapport-sante-\(f.string(from: Date())).html"
                panel.directoryURL = FS.home.appendingPathComponent("Documents")
                guard panel.runModal() == .OK, let url = panel.url else { return }
                do {
                    try html.write(to: url, atomically: true, encoding: .utf8)
                    self.message = String(localized: "Rapport enregistré") + " : " + url.path
                    FS.reveal([url])
                } catch { self.message = String(localized: "Rapport non enregistré : \(error.localizedDescription)") }
            }
        }
    }
}

struct PlannerView: View {
    @ObservedObject var model: PlannerModel
    @ObservedObject var startup: StartupModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PageHeader(title: String(localized: "Rapport et planification"),
                           subtitle: String(localized: "Un rapport de santé à garder ou à envoyer, et un nettoyage automatique qui ne touche qu'aux fichiers sans risque."),
                           icon: "doc.text.magnifyingglass", color: .teal)
                GroupBox {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Rapport de santé").font(.headline)
                        Text("Matériel, espace disque, éléments de démarrage et capteurs, datés, dans un seul fichier HTML dont vous choisissez l'emplacement.")
                            .foregroundStyle(.secondary)
                        Toggle("Masquer mon nom d'utilisateur et mes chemins personnels", isOn: $model.redact)
                        HStack {
                            Button("Créer le rapport") { startup.load(); model.createReport(startup: startup.items) }
                                .buttonStyle(.borderedProminent).disabled(model.busy)
                            if model.busy { ProgressView().controlSize(.small) }
                        }
                    }.padding(6).frame(maxWidth: .infinity, alignment: .leading)
                }
                GroupBox {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Nettoyage automatique").font(.headline)
                        Text("Désactivé par défaut. Une fois activé, le nettoyage s'exécute sans droits administrateur et ne vide que les catégories sans risque listées ci-dessous.")
                            .foregroundStyle(.secondary)
                        Picker("Fréquence", selection: Binding(get: { model.frequency }, set: { model.setFrequency($0) })) {
                            ForEach(AutoCleanFrequency.allCases) { Text($0.title).tag($0) }
                        }.pickerStyle(.segmented).frame(maxWidth: 520)
                        Text("Catégories nettoyées automatiquement").font(.subheadline.bold())
                        ForEach(CleanTarget.all.filter { AutoClean.safeIDs.contains($0.id) }, id: \.id) { t in
                            Label(t.name, systemImage: t.icon)
                        }
                        if model.targetMissing {
                            Label("Le programme planifié est introuvable : réactivez le nettoyage automatique depuis cette application.", systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                        }
                        Text("Seuls les fichiers modifiés depuis plus d'un jour sont placés dans la Corbeille : ils restent récupérables.").font(.caption).foregroundStyle(.secondary)
                        Text("Le nettoyage automatique ne s'exécute que lorsque votre session est ouverte.").font(.caption).foregroundStyle(.secondary)
                        Text("Journal du nettoyage automatique").font(.subheadline.bold())
                        if model.log.isEmpty {
                            Text("Aucun nettoyage automatique pour l'instant.").foregroundStyle(.secondary)
                        } else {
                            ForEach(Array(model.log.enumerated()), id: \.offset) { _, l in
                                Text("\(l.date) · \(CleanTarget.all.first { $0.id == l.id }?.name ?? l.id) · \(String(localized: "\(formatBytes(l.freed)) déplacés vers la Corbeille"))")
                                    .font(.caption.monospacedDigit())
                            }
                        }
                    }.padding(6).frame(maxWidth: .infinity, alignment: .leading)
                }
                if let m = model.message { Text(m).foregroundStyle(.secondary).textSelection(.enabled) }
            }
            .padding(24)
        }
        .onAppear { model.reload() }
    }
}
