// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
import SwiftUI
import Sparkle

/// Mise à jour automatique (Sparkle 2). Flux et clé publique EdDSA : voir Info.plist (SUFeedURL, SUPublicEDKey).
/// Aucune télémétrie : Sparkle n'envoie pas le profil système (SUEnableSystemProfiling absent = NO).
@MainActor
final class Updater: ObservableObject {
    static let shared = Updater()
    let controller = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
    @Published private(set) var canCheck = false
    private var observation: NSKeyValueObservation?

    private init() {
        observation = controller.updater.observe(\.canCheckForUpdates, options: [.initial, .new]) { [weak self] u, _ in
            let value = u.canCheckForUpdates
            Task { @MainActor in self?.canCheck = value }
        }
    }

    var automaticChecks: Bool {
        get { controller.updater.automaticallyChecksForUpdates }
        set { objectWillChange.send(); controller.updater.automaticallyChecksForUpdates = newValue }
    }

    func checkNow() { controller.checkForUpdates(nil) }
}

/// Entrée de menu « Rechercher les mises à jour… ».
struct CheckForUpdatesCommand: View {
    @ObservedObject private var updater = Updater.shared
    var body: some View {
        Button("Rechercher les mises à jour…") { updater.checkNow() }.disabled(!updater.canCheck)
    }
}

/// Réglage « Rechercher les mises à jour automatiquement » + bouton « Rechercher maintenant ».
struct UpdateSettingsSection: View {
    @ObservedObject private var updater = Updater.shared
    var body: some View {
        Section("Mises à jour") {
            Toggle("Rechercher les mises à jour automatiquement", isOn: Binding(get: { updater.automaticChecks }, set: { updater.automaticChecks = $0 }))
            Button("Rechercher maintenant") { updater.checkNow() }.disabled(!updater.canCheck)
            Text("Seule connexion ajoutée : github.com. La mise à jour est vérifiée par signature avant installation.")
                .font(.caption).foregroundStyle(.secondary)
        }
    }
}
