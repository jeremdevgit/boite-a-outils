#![allow(dead_code)]
#[path = "../../src/disk_history.rs"]
pub mod disk_history;
#[path = "../../src/winget_table.rs"]
pub mod winget_table;
/// Environnement factice de la garde (la vraie version interroge Windows : src/host.rs).
pub mod host {
    use std::path::Path;
    pub fn service_exists(n: &str) -> bool {
        n == "Spooler" || n == "Test Svc"
    }
    pub fn is_protected_path(p: &Path) -> bool {
        let s = p.to_string_lossy().to_lowercase();
        s.starts_with("c:\\windows") || s.trim_end_matches('\\').len() <= 3
    }
    pub fn path_is_direct(_: &Path) -> bool {
        true
    }
    pub fn startup_dirs() -> Vec<String> {
        vec!["C:\\Users\\u\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup".into()]
    }
    pub fn clean_cats() -> Vec<(&'static str, &'static str)> {
        vec![("temp_user", "Fichiers temporaires"), ("wer", "Rapports d'erreurs")]
    }
    pub fn system_drive() -> String {
        "C:".into()
    }
    pub fn uninstall_name(_: &str) -> Option<String> {
        Some("Programme".into())
    }
    pub fn winget_pending() -> Result<Vec<String>, String> {
        Ok(vec!["Vendor.App".into(), "Other.Tool".into()])
    }
    pub fn journal_entry(_: u64) -> Option<(String, Option<String>)> {
        Some(("service_set".into(), Some("Spooler".into())))
    }
}
#[path = "../../src/confirm_text.rs"]
pub mod confirm_text;
#[path = "../../src/reg_table.rs"]
pub mod reg_table;
#[path = "../../src/sysint_table.rs"]
pub mod sysint_table;
#[path = "../../src/guard.rs"]
pub mod guard;
