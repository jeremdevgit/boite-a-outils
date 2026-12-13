// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Confirmation native des commandes sensibles en mode administrateur. La boîte de dialogue Win32 est
//! créée par le processus hôte, appartient à la fenêtre principale et ne contient que le texte construit
//! par la garde à partir d'arguments validés ; le bouton par défaut est « Non ». Une demande à la fois
//! (file d'attente), une confirmation par demande, aucune autorisation mémorisée.

use crate::confirm_text::{render, Prompt};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::Mutex;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TURN: Mutex<()> = Mutex::new(());
static WAITING: AtomicUsize = AtomicUsize::new(0);
/// Au-delà, les demandes sont refusées d'office : un programme ne peut pas noyer l'utilisateur de boîtes de dialogue.
const MAX_WAITING: usize = 4;

/// Fenêtre principale, propriétaire des boîtes de dialogue.
pub fn set_window(hwnd: isize) {
    WINDOW.store(hwnd, Ordering::SeqCst);
}

/// Hook de test : jamais compilé sans la fonctionnalité `test-hooks`, que seuls les tests de la CI activent
/// (aucune variable d'environnement n'est lue : l'environnement d'un processus élevé est contrôlé par l'utilisateur).
#[cfg(feature = "test-hooks")]
pub mod hook {
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::Mutex;
    /// 0 : vraie boîte de dialogue, 1 : « Oui » automatique, 2 : « Non » automatique
    static ANSWER: AtomicU8 = AtomicU8::new(0);
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    pub fn answer(a: Option<bool>) {
        ANSWER.store(match a { None => 0, Some(true) => 1, Some(false) => 2 }, Ordering::SeqCst);
    }
    pub fn current() -> Option<bool> {
        match ANSWER.load(Ordering::SeqCst) { 1 => Some(true), 2 => Some(false), _ => None }
    }
    pub fn record(text: String) {
        SEEN.lock().unwrap().push(format!("bao-confirm-hook\n{text}"));
    }
    /// Textes des confirmations présentées depuis le dernier appel.
    pub fn take() -> Vec<String> {
        std::mem::take(&mut *SEEN.lock().unwrap())
    }
}

/// Demande l'accord de l'utilisateur ; `Err("annulé par l'utilisateur")` s'il refuse ou si la demande ne peut pas être posée.
pub fn ask(p: &Prompt) -> Result<(), String> {
    let (title, body) = render(p, crate::langue::index_windows());
    #[cfg(feature = "test-hooks")]
    if let Some(yes) = hook::current() {
        hook::record(format!("{title}\n{body}"));
        return if yes { Ok(()) } else { Err(crate::guard::CANCELLED.into()) };
    }
    if WAITING.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING {
        WAITING.fetch_sub(1, Ordering::SeqCst);
        return Err("trop de demandes de confirmation en attente".into());
    }
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let r = show(&title, &body);
    WAITING.fetch_sub(1, Ordering::SeqCst);
    r
}

fn show(title: &str, body: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let hwnd = WINDOW.load(Ordering::SeqCst) as windows_sys::Win32::Foundation::HWND;
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
        return Err("fenêtre principale indisponible : confirmation impossible".into());
    }
    let (t, b) = (crate::win::w(title), crate::win::w(body));
    // bouton par défaut : Non ; icône d'avertissement ; devant les autres fenêtres
    let r = unsafe { MessageBoxW(hwnd, b.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND) };
    if r == IDYES { Ok(()) } else { Err(crate::guard::CANCELLED.into()) }
}

/// Garde complète : classement, validation, confirmation si nécessaire (processus élevé), puis exécution
/// avec les seuls arguments validés. Sans élévation : aucun gain de droits, donc aucune confirmation.
pub fn guarded<T>(cmd: &str, a: &serde_json::Value, exec: impl FnOnce(&serde_json::Value) -> Result<T, String>) -> Result<T, String> {
    guarded_with(crate::win::is_elevated(), cmd, a, exec)
}

pub fn guarded_with<T>(elevated: bool, cmd: &str, a: &serde_json::Value, exec: impl FnOnce(&serde_json::Value) -> Result<T, String>) -> Result<T, String> {
    let c = crate::guard::check(cmd, a)?;
    if elevated && c.class == crate::guard::Class::Sensitive {
        ask(c.prompt.as_ref().ok_or("confirmation indisponible")?)?;
    }
    exec(&c.args)
}
