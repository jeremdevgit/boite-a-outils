#![allow(dead_code)]
#[path = "../../src/install_security.rs"]
mod install_security;
#[cfg(windows)]
#[path = "../../src/user_context.rs"]
mod user_context;
#[cfg(windows)]
#[path = "../../src/win.rs"]
mod win;
#[cfg(windows)]
#[path = "../../src/files.rs"]
mod files;
#[cfg(windows)]
#[path = "../../src/ps.rs"]
mod ps;
#[cfg(windows)]
#[path = "../../src/journal.rs"]
mod journal;
#[cfg(windows)]
#[path = "../../src/winget_table.rs"]
mod winget_table;
#[cfg(windows)]
#[path = "../../src/winget.rs"]
mod winget;
#[cfg(windows)]
#[path = "../../src/update_core.rs"]
mod update_core;
#[cfg(windows)]
#[path = "../../src/update_store.rs"]
mod update_store;
#[cfg(windows)]
#[path = "../../src/backup_paths.rs"]
mod backup_paths;
/// Catégories de nettoyage factices : clean.rs dépend de modules sans rapport avec ces tests.
#[cfg(windows)]
mod clean {
    pub struct Cat {
        pub id: &'static str,
        pub label: &'static str,
    }
    pub const CATS: &[Cat] = &[Cat { id: "temp_user", label: "Fichiers temporaires" }, Cat { id: "wer", label: "Rapports d'erreurs" }];
}
#[cfg(windows)]
#[path = "../../src/langue.rs"]
mod langue;
#[path = "../../src/confirm_text.rs"]
mod confirm_text;
#[path = "../../src/reg_table.rs"]
mod reg_table;
#[path = "../../src/sysint_table.rs"]
mod sysint_table;
#[cfg(windows)]
#[path = "../../src/host.rs"]
mod host;
#[cfg(windows)]
#[path = "../../src/guard.rs"]
mod guard;
#[cfg(windows)]
#[path = "../../src/confirm.rs"]
mod confirm;
#[cfg(all(test, windows))]
mod regression;
#[cfg(all(test, windows))]
mod confirmations;
