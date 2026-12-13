// SPDX-License-Identifier: GPL-2.0-or-later — Copyright (C) 2026 jeremdevgit
//! Fail-closed installation policy shared by the Windows installers.
use std::path::{Path, PathBuf};

pub const INVALID_PATH: &str = "Le chemin contient des caractères interdits.";
pub const UNSAFE_DIRECTORY: &str = "Le dossier d'installation doit être protégé en écriture.";
pub const PERMISSIONS_FAILED: &str = "Impossible de protéger le dossier d'installation.";

/// Validate the original spelling, before Path::components can hide aliases.
pub fn checked_spelling(input: &str) -> Result<String, String> {
    let raw = input;
    let raw = if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        &raw[1..raw.len() - 1]
    } else {
        raw
    };
    let s = raw.replace('/', "\\");
    let b = s.as_bytes();
    if b.len() <= 3
        || !b[0].is_ascii_alphabetic()
        || b[1] != b':'
        || b[2] != b'\\'
        || s.chars().any(|c| c.is_control() || "<>\"|?*".contains(c))
        || s[2..].contains(':')
    {
        return Err(INVALID_PATH.into());
    }
    let s = s.trim_end_matches('\\');
    for part in s[3..].split('\\') {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p).is_some_and(|n| {
                matches!(
                    n,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
        if part.is_empty() || part == "." || part == ".." || part.ends_with(['.', ' ']) || device {
            return Err(INVALID_PATH.into());
        }
    }
    Ok(s.to_owned())
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::Security::Authorization::*;
    use windows_sys::Win32::Security::*;
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;

    const REPARSE_POINT: u32 = 0x400;
    const PARENT_DANGER: u32 = 0x40 | 0x10000 | 0x40000 | 0x80000 | 0x10000000;
    const OBJECT_DANGER: u32 = PARENT_DANGER | 0x2 | 0x4 | 0x10 | 0x100 | 0x40000000;
    const TRUSTED: &[&str] = &[
        "S-1-5-18",
        "S-1-5-32-544",
        "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
    ];
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    struct OwnedDescriptor(PSECURITY_DESCRIPTOR);
    impl Drop for OwnedDescriptor {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    LocalFree(self.0);
                }
            }
        }
    }

    unsafe fn trusted_sid(sid: PSID) -> bool {
        if sid.is_null() || IsValidSid(sid) == 0 {
            return false;
        }
        let mut text = std::ptr::null_mut();
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return false;
        }
        let mut len = 0;
        while *text.add(len) != 0 {
            len += 1;
        }
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        TRUSTED.contains(&value.as_str())
    }
    /// SID de niveau de confiance d'un processus protégé : autorité S-1-19
    /// (SECURITY_PROCESS_TRUST_AUTHORITY), type 512 (PROTECTION_TYPE_LITE) ou 1024
    /// (PROTECTION_TYPE_FULL), niveaux observés 4096 (Windows) et 8192 (WinTcb). Aucun compte ni
    /// processus ordinaire ne peut porter ce SID : Windows le pose sur les fichiers des
    /// applications du Store (WindowsApps, dont winget.exe). Lu par l'API, jamais par sa chaîne.
    unsafe fn process_trust_sid(sid: PSID) -> bool {
        if sid.is_null() || IsValidSid(sid) == 0 {
            return false;
        }
        let authority = GetSidIdentifierAuthority(sid);
        if authority.is_null() || (*authority).Value != [0, 0, 0, 0, 0, 19] {
            return false;
        }
        let count = GetSidSubAuthorityCount(sid);
        if count.is_null() || *count != 2 {
            return false;
        }
        let kind = GetSidSubAuthority(sid, 0);
        let level = GetSidSubAuthority(sid, 1);
        // niveaux observés : 4096 (Windows), 8192 (WinTcb)
        !kind.is_null() && !level.is_null() && matches!(*kind, 512 | 1024) && matches!(*level, 4096 | 8192)
    }
    /// Conservatively reject unknown allow ACEs and untrusted owners. Deny ACEs
    /// never make this check more permissive; complex DACLs therefore fail closed.
    unsafe fn descriptor_is_safe(owner: PSID, acl: *const ACL, danger: u32) -> bool {
        if !trusted_sid(owner) || acl.is_null() || IsValidAcl(acl) == 0 {
            return false;
        }
        for i in 0..(*acl).AceCount as u32 {
            let mut ptr = std::ptr::null_mut();
            if GetAce(acl, i, &mut ptr) == 0 || ptr.is_null() {
                return false;
            }
            let header = &*ptr.cast::<ACE_HEADER>();
            if header.AceFlags & INHERIT_ONLY_ACE as u8 != 0 {
                continue;
            }
            match header.AceType {
                // ACCESS_ALLOWED_ACE, et ACCESS_ALLOWED_CALLBACK_ACE (ACE conditionnelle, même
                // disposition suivie d'une condition) : la condition ne peut que restreindre,
                // la traiter comme inconditionnelle est prudent (WindowsApps en contient :
                // BUILTIN\Users en lecture « WIN://SYSAPPID »)
                0 | 9 => {
                    if (header.AceSize as usize) < std::mem::size_of::<ACCESS_ALLOWED_ACE>() {
                        return false;
                    }
                    let ace = &*ptr.cast::<ACCESS_ALLOWED_ACE>();
                    let sid = std::ptr::addr_of!(ace.SidStart).cast_mut().cast();
                    // en-tête (4) + masque (4) + SID entièrement contenus dans l'ACE
                    if IsValidSid(sid) == 0 || 8 + GetLengthSid(sid) as usize > header.AceSize as usize {
                        return false;
                    }
                    // propriétaire : trusted_sid seul (inchangé) ; ACE : aussi les niveaux de confiance
                    if ace.Mask & danger != 0 && !trusted_sid(sid) && !process_trust_sid(sid) {
                        return false;
                    }
                }
                1 | 6 => {} // ACCESS_DENIED[_OBJECT]_ACE
                _ => return false,
            }
        }
        true
    }
    fn safe_acl(path: &Path, danger: u32) -> bool {
        let mut owner = std::ptr::null_mut();
        let mut acl = std::ptr::null_mut();
        let mut sd = std::ptr::null_mut();
        let name = wide(&path.to_string_lossy());
        let status = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                std::ptr::null_mut(),
                &mut acl,
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        let _guard = OwnedDescriptor(sd);
        status == 0 && unsafe { descriptor_is_safe(owner, acl, danger) }
    }
    fn not_reparse(path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & REPARSE_POINT == 0)
    }
    fn safe_parents(path: &Path) -> bool {
        path.ancestors()
            .all(|p| not_reparse(p) && safe_acl(p, PARENT_DANGER))
    }
    pub fn normalize(input: &str) -> Result<PathBuf, String> {
        let path = PathBuf::from(checked_spelling(input)?);
        let mut suffix = Vec::new();
        let mut parent = path.as_path();
        loop {
            match std::fs::symlink_metadata(parent) {
                Ok(m) => {
                    if !m.is_dir() || m.file_attributes() & REPARSE_POINT != 0 {
                        return Err(UNSAFE_DIRECTORY.into());
                    }
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    suffix.push(parent.file_name().ok_or(INVALID_PATH)?.to_os_string());
                    parent = parent.parent().ok_or(INVALID_PATH)?;
                }
                Err(_) => return Err(UNSAFE_DIRECTORY.into()),
            }
        }
        // Reject every reparse ancestor before canonicalization follows anything.
        if !parent.ancestors().all(not_reparse) {
            return Err(UNSAFE_DIRECTORY.into());
        }
        let canonical = std::fs::canonicalize(parent).map_err(|_| UNSAFE_DIRECTORY)?;
        let text = canonical.to_string_lossy();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        let mut result = PathBuf::from(text);
        for part in suffix.into_iter().rev() {
            result.push(part);
        }
        // Root itself is never an install destination; spelling also rejects UNC/device namespaces.
        checked_spelling(&result.to_string_lossy())?;
        Ok(result)
    }
    pub fn trusted(path: &Path) -> bool {
        let Ok(spelling) = checked_spelling(&path.to_string_lossy()) else {
            return false;
        };
        let path = PathBuf::from(spelling);
        let normalized = if path.is_file() {
            let Some(parent) = path.parent() else {
                return false;
            };
            let Ok(parent) = normalize(&parent.to_string_lossy()) else {
                return false;
            };
            parent.join(path.file_name().unwrap())
        } else {
            let Ok(path) = normalize(&path.to_string_lossy()) else {
                return false;
            };
            path
        };
        not_reparse(&normalized)
            && safe_acl(&normalized, OBJECT_DANGER)
            && normalized.parent().is_some_and(safe_parents)
    }
    pub fn seal_file(path: &Path) -> Result<(), String> {
        if !path.is_file() || !not_reparse(path) || !path.parent().is_some_and(trusted) {
            return Err(UNSAFE_DIRECTORY.into());
        }
        set_acl(path)?;
        if !trusted(path) {
            return Err(PERMISSIONS_FAILED.into());
        }
        Ok(())
    }

    fn descriptor(private: bool) -> Result<OwnedDescriptor, String> {
        let sddl = wide(if private {
            "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
        } else {
            "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;BU)"
        });
        let mut sd = std::ptr::null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(PERMISSIONS_FAILED.into());
        }
        Ok(OwnedDescriptor(sd))
    }
    fn set_acl_with(path: &Path, private: bool) -> Result<(), String> {
        let guard = descriptor(private)?;
        let sd = guard.0;
        let mut acl = std::ptr::null_mut();
        let mut owner = std::ptr::null_mut();
        let mut present = 0;
        let mut defaulted = 0;
        if unsafe { GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted) } == 0
            || present == 0
            || unsafe { GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted) } == 0
        {
            return Err(PERMISSIONS_FAILED.into());
        }
        let name = wide(&path.to_string_lossy());
        let status = unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION
                    | DACL_SECURITY_INFORMATION
                    | PROTECTED_DACL_SECURITY_INFORMATION,
                owner,
                std::ptr::null_mut(),
                acl,
                std::ptr::null(),
            )
        };
        if status != 0 {
            return Err(PERMISSIONS_FAILED.into());
        }
        Ok(())
    }
    fn set_acl(path: &Path) -> Result<(), String> {
        set_acl_with(path, false)
    }
    // The protected descriptor is applied by Windows as part of exclusive
    // creation. There is never an inherited-writable interval in which another
    // user could retain a WRITE_DAC handle before we tighten permissions.
    fn create_protected_with(path: &Path, private: bool) -> Result<(), String> {
        let guard = descriptor(private)?;
        let attrs = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: guard.0,
            bInheritHandle: 0,
        };
        let name = wide(&path.to_string_lossy());
        if unsafe { CreateDirectoryW(name.as_ptr(), &attrs) } == 0 {
            if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
                return Err(PERMISSIONS_FAILED.into());
            }
            // A concurrent creator may have won. Do not take over their object,
            // even temporarily: previously opened handles would remain valid.
        }
        if !trusted(path) {
            return Err(UNSAFE_DIRECTORY.into());
        }
        Ok(())
    }
    fn create_protected(path: &Path) -> Result<(), String> {
        create_protected_with(path, false)
    }
    pub fn prepare(path: &Path) -> Result<(), String> {
        prepare_with(path, false)
    }
    pub fn prepare_private(path: &Path) -> Result<(), String> {
        prepare_with(path, true)
    }
    fn prepare_with(path: &Path, private: bool) -> Result<(), String> {
        let normalized = normalize(&path.to_string_lossy())?;
        let mut missing = Vec::new();
        let mut ancestor = normalized.as_path();
        while !ancestor.exists() {
            missing.push(ancestor.to_path_buf());
            ancestor = ancestor.parent().ok_or(UNSAFE_DIRECTORY)?;
        }
        if !safe_parents(ancestor) {
            return Err(UNSAFE_DIRECTORY.into());
        }
        if missing.is_empty() && !trusted(&normalized) {
            return Err(UNSAFE_DIRECTORY.into());
        }
        for directory in missing.into_iter().rev() {
            if !directory.parent().is_some_and(safe_parents) {
                return Err(UNSAFE_DIRECTORY.into());
            }
            create_protected_with(&directory, private)?;
        }
        // Only objects already proven protected can reach this adjustment.
        set_acl_with(&normalized, private)?;
        if !trusted(&normalized) {
            return Err(PERMISSIONS_FAILED.into());
        }
        Ok(())
    }
    #[cfg(test)]
    mod windows_tests {
        use super::*;
        /// System32 par l'API (jamais %SystemRoot%), sans dépendre du module win.
        fn system32() -> PathBuf {
            use windows_sys::Win32::System::Com::CoTaskMemFree;
            use windows_sys::Win32::UI::Shell::{FOLDERID_System, SHGetKnownFolderPath};
            let mut p = std::ptr::null_mut();
            assert_eq!(unsafe { SHGetKnownFolderPath(&FOLDERID_System, 0, std::ptr::null_mut(), &mut p) }, 0);
            let mut n = 0;
            while unsafe { *p.add(n) } != 0 {
                n += 1;
            }
            let path = PathBuf::from(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) }));
            unsafe { CoTaskMemFree(p.cast()) };
            path
        }
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);
        fn root() -> PathBuf {
            use windows_sys::Win32::System::Com::CoTaskMemFree;
            use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};
            let mut p = std::ptr::null_mut();
            assert_eq!(
                unsafe {
                    SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p)
                },
                0
            );
            let mut n = 0;
            while unsafe { *p.add(n) } != 0 {
                n += 1;
            }
            let path = PathBuf::from(String::from_utf16_lossy(unsafe {
                std::slice::from_raw_parts(p, n)
            }));
            unsafe { CoTaskMemFree(p.cast()) };
            path.join(format!(
                "InstallPolicyTest-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
            ))
        }
        fn sid(text: &str) -> (PSID, impl Drop) {
            struct Free(PSID);
            impl Drop for Free {
                fn drop(&mut self) {
                    unsafe { LocalFree(self.0) };
                }
            }
            let mut p = std::ptr::null_mut();
            assert_ne!(unsafe { ConvertStringSidToSidW(wide(text).as_ptr(), &mut p) }, 0, "{text}");
            (p, Free(p))
        }
        fn sddl_safe(sddl: &str) -> bool {
            let mut sd = std::ptr::null_mut();
            assert_ne!(
                unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) },
                0,
                "{sddl}"
            );
            let _guard = OwnedDescriptor(sd);
            let (mut owner, mut defaulted, mut present) = (std::ptr::null_mut(), 0, 0);
            let mut acl = std::ptr::null_mut();
            unsafe {
                assert_ne!(GetSecurityDescriptorOwner(sd, &mut owner, &mut defaulted), 0);
                assert_ne!(GetSecurityDescriptorDacl(sd, &mut present, &mut acl, &mut defaulted), 0);
                descriptor_is_safe(owner, acl, OBJECT_DANGER)
            }
        }
        #[test]
        fn protected_process_trust_sids_are_classified_by_the_api() {
            for ok in ["S-1-19-512-4096", "S-1-19-1024-8192", "S-1-19-1024-4096", "S-1-19-512-8192"] {
                let (p, _f) = sid(ok);
                assert!(unsafe { process_trust_sid(p) }, "{ok}");
            }
            for bad in ["S-1-19-512-1536", "S-1-19-1024-0", "S-1-19-256-4096", "S-1-19-512", "S-1-19-512-4096-1", "S-1-5-21-1-2-3-1001", "S-1-5-32-545", "S-1-16-12288", "S-1-15-2-1"] {
                let (p, _f) = sid(bad);
                assert!(!unsafe { process_trust_sid(p) }, "{bad}");
            }
            // ACL de winget.exe (WindowsApps) : ACE explicite du niveau de confiance avec WDAC/WO
            assert!(sddl_safe("O:S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464D:(A;;FA;;;S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464)(A;;FA;;;SY)(A;;0x1200a9;;;BU)(A;;0x1200a9;;;RC)(A;;0x1D01A9;;;S-1-19-512-4096)"));
            assert!(sddl_safe("O:SYD:(A;;FA;;;SY)(A;;0xC0000;;;S-1-19-1024-8192)"));
            // tout autre SID avec WDAC/WO/écriture reste refusé
            assert!(!sddl_safe("O:SYD:(A;;FA;;;SY)(A;;0xC0000;;;S-1-19-256-4096)"));
            assert!(!sddl_safe("O:SYD:(A;;FA;;;SY)(A;;0x40000;;;S-1-5-21-1-2-3-1001)"));
            assert!(!sddl_safe("O:SYD:(A;;FA;;;SY)(A;;0x2;;;S-1-5-21-1-2-3-1001)"));
            // propriétaire : contrôle inchangé (un niveau de confiance n'est pas un propriétaire admis)
            assert!(!sddl_safe("O:S-1-19-512-4096D:(A;;FA;;;SY)"));
            assert!(sddl_safe("O:BAD:(A;;FA;;;SY)(A;;FA;;;BA)"));
            // ACE conditionnelles (WindowsApps) : lecture admise, écriture refusée comme une ACE simple
            assert!(sddl_safe("O:BAD:(A;;FA;;;SY)(XA;;0x1200a9;;;BU;(Exists WIN://SYSAPPID))"));
            assert!(!sddl_safe("O:BAD:(A;;FA;;;SY)(XA;;FA;;;BU;(Exists WIN://SYSAPPID))"));
            assert!(!sddl_safe("O:BAD:(A;;FA;;;SY)(XA;;0x40000;;;S-1-5-21-1-2-3-1001;(Exists WIN://SYSAPPID))"));
        }
        #[test]
        fn protected_install_and_writable_acl_rejected() {
            let p = root();
            prepare(&p).expect("CI runner must support a protected installation fixture");
            assert!(trusted(&p));
            let file = p.join("test.exe");
            std::fs::write(&file, b"demo").unwrap();
            seal_file(&file).unwrap();
            assert!(trusted(&file));
            let command = system32().join("icacls.exe");
            assert!(std::process::Command::new(command)
                .arg(&p)
                .args(["/grant", "*S-1-1-0:(OI)(CI)M", "/Q"])
                .status()
                .unwrap()
                .success());
            assert!(!trusted(&p));
            assert!(prepare(&p).is_err());
            std::fs::remove_dir_all(p).unwrap();
        }
        #[test]
        fn concurrent_untrusted_creator_is_never_taken_over() {
            let p = root();
            prepare(&p).unwrap();
            let child = p.join("concurrent-winner");
            std::fs::create_dir(&child).unwrap();
            let command = system32().join("icacls.exe");
            assert!(std::process::Command::new(command)
                .arg(&child)
                // Full control guarantees the fixture has dangerous WRITE_DAC
                // and delete rights, independent of inherited Modify semantics.
                .args(["/grant", "*S-1-1-0:(OI)(CI)F", "/Q"])
                .status()
                .unwrap()
                .success());
            assert!(!trusted(&child));
            // Simulate the competitor winning immediately before the atomic
            // create operation. Its DACL must not be replaced by our descriptor.
            assert!(create_protected(&child).is_err());
            assert!(!trusted(&child));
            assert!(prepare(&child).is_err());
            assert_eq!(
                super::super::preferred_directory(Some(child.clone()), child.clone()),
                child.with_file_name("concurrent-winner-Secure")
            );
            // Keep the positive nested-creation control independent from the
            // intentionally attacker-writable sibling above.
            let nested_root = root();
            let nested = nested_root.join("nested").join("fresh");
            prepare(&nested).unwrap();
            assert!(trusted(&nested));
            assert_eq!(
                super::super::preferred_directory(Some(nested.clone()), p.join("unused")),
                nested
            );
            std::fs::remove_dir_all(p).unwrap();
            std::fs::remove_dir_all(nested_root).unwrap();
        }
        #[test]
        fn junction_ancestor_rejected() {
            let p = root();
            prepare(&p).unwrap();
            let target = system32();
            let junction = p.join("link");
            let command = system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
            // Paths are fresh test fixtures, not external input. Use PowerShell's
            // native junction creation rather than cmd.exe's special quoting.
            let script = format!("$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null", junction.display(), target.display());
            assert!(std::process::Command::new(command)
                .args(["-NoProfile", "-NonInteractive", "-Command"])
                .arg(script)
                .status()
                .unwrap()
                .success());
            assert!(normalize(&junction.join("app").to_string_lossy()).is_err());
            assert!(!trusted(&junction));
            std::fs::remove_dir(&junction).unwrap();
            std::fs::remove_dir_all(p).unwrap();
        }
    }
}
#[cfg(windows)]
pub use platform::{normalize, prepare, prepare_private, seal_file, trusted};
#[cfg(not(windows))]
pub fn normalize(input: &str) -> Result<PathBuf, String> {
    checked_spelling(input).map(PathBuf::from)
}
#[cfg(not(windows))]
pub fn prepare(_: &Path) -> Result<(), String> {
    Err(UNSAFE_DIRECTORY.into())
}
#[cfg(not(windows))]
pub fn seal_file(_: &Path) -> Result<(), String> {
    Err(UNSAFE_DIRECTORY.into())
}
#[cfg(not(windows))]
pub fn trusted(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_rejected_before_path_parsing() {
        for value in [
            r"C:\Program Files\..\Users\AuditUser\App",
            r"C:\Program Files\.\App",
            r"C:\Program Files\App.",
            r"C:\Program Files\App ",
            r"C:\Program Files\NUL.txt",
            r"C:\Program Files\App:stream",
            r"C:relative",
            r"\\?\C:\App",
            r"\\server\share\App",
            r"C:\\App",
            "C:\\App\0bad",
            r"C:\",
        ] {
            assert!(checked_spelling(value).is_err(), "{value:?}");
        }
    }
    #[test]
    fn ordinary_absolute_paths_allowed() {
        assert_eq!(
            checked_spelling(r"C:\Program Files\Application").unwrap(),
            r"C:\Program Files\Application"
        );
        assert_eq!(
            checked_spelling(r#""C:\Program Files\Application""#).unwrap(),
            r"C:\Program Files\Application"
        );
        assert_eq!(
            checked_spelling("C:/Program Files/Application").unwrap(),
            r"C:\Program Files\Application"
        );
    }
}

/// Choose a protected existing installation, or a fresh protected sibling.
pub fn preferred_directory(existing: Option<PathBuf>, default: PathBuf) -> PathBuf {
    if let Some(path) = existing {
        if trusted(&path) {
            if let Ok(path) = normalize(&path.to_string_lossy()) {
                return path;
            }
        }
    }
    if default.exists() && !trusted(&default) {
        let mut name = default.file_name().unwrap_or_default().to_os_string();
        name.push("-Secure");
        return default.with_file_name(name);
    }
    default
}

#[cfg(not(windows))]
pub fn prepare_private(_: &Path) -> Result<(), String> {
    Err(UNSAFE_DIRECTORY.into())
}
