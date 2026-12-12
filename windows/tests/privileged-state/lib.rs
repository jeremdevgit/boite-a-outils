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
#[cfg(all(test, windows))]
mod regression;
