// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit
#![allow(dead_code)]
#[path = "../../src/planner.rs"]
mod planner;

#[cfg(test)]
mod tests {
    use super::planner::*;

    fn pos(a: &[String], k: &str) -> usize {
        a.iter()
            .position(|x| x == k)
            .unwrap_or_else(|| panic!("{k} absent de {a:?}"))
    }

    #[test]
    fn frequencies_map_to_schtasks_schedules() {
        let exe = r"C:\Program Files\Boite a outils\BoiteAOutils.exe";
        let d = create_args(Freq::Daily, exe);
        assert_eq!(d[pos(&d, "/SC") + 1], "DAILY");
        assert!(!d.contains(&"/D".to_string()));
        let w = create_args(Freq::Weekly, exe);
        assert_eq!(w[pos(&w, "/SC") + 1], "WEEKLY");
        assert_eq!(w[pos(&w, "/D") + 1], "SUN");
        let m = create_args(Freq::Monthly, exe);
        assert_eq!(m[pos(&m, "/SC") + 1], "MONTHLY");
        assert_eq!(m[pos(&m, "/D") + 1], "1");
    }

    #[test]
    fn task_runs_at_user_level_without_elevation() {
        for f in [Freq::Daily, Freq::Weekly, Freq::Monthly] {
            let a = create_args(f, r"C:\x\BoiteAOutils.exe");
            assert_eq!(a[pos(&a, "/RL") + 1], "LIMITED");
            assert!(
                !a.iter()
                    .any(|x| x == "/RU" || x == "HIGHEST" || x == "SYSTEM"),
                "{a:?}"
            );
            assert_eq!(a[pos(&a, "/TN") + 1], TASK_NAME);
            // la commande est entre guillemets (chemin avec espaces) et ne lance que le mode automatique
            assert_eq!(
                a[pos(&a, "/TR") + 1],
                format!("\"C:\\x\\BoiteAOutils.exe\" {FLAG}")
            );
        }
    }

    #[test]
    fn disabling_removes_the_exact_task() {
        let d = delete_args();
        assert_eq!(d[0], "/Delete");
        assert_eq!(d[pos(&d, "/TN") + 1], TASK_NAME);
        assert!(d.contains(&"/F".to_string()));
        // la même tâche que celle créée et interrogée
        let c = create_args(Freq::Daily, "x.exe");
        assert_eq!(c[pos(&c, "/TN") + 1], d[pos(&d, "/TN") + 1]);
        assert_eq!(query_args()[2], TASK_NAME);
    }

    #[test]
    fn frequency_parsing_roundtrips_and_rejects_garbage() {
        for f in [Freq::Daily, Freq::Weekly, Freq::Monthly] {
            assert_eq!(Freq::parse(f.id()), Some(f));
        }
        for bad in ["", "hourly", "DAILY", "daily ", "off", "1; calc"] {
            assert_eq!(Freq::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn only_safe_categories_are_allowed() {
        for risky in [
            "recycle", "thumbs", "shaders", "spotify", "update", "wer", "temp_win", "logs",
            "delivery", "",
        ] {
            assert!(!is_safe(risky), "{risky}");
        }
        assert!(SAFE_CATS.iter().all(|c| is_safe(c)));
    }

    /// Chaque catégorie autorisée existe dans clean.rs : sûre, sans droits administrateur.
    #[test]
    fn safe_categories_are_declared_safe_and_non_admin_in_clean_rs() {
        let src = include_str!("../../src/clean.rs");
        let table = src
            .lines()
            .filter(|l| l.trim_start().starts_with("Cat { id: \""))
            .collect::<Vec<_>>();
        assert!(table.len() >= 10, "table des catégories introuvable");
        for id in SAFE_CATS {
            let line = table
                .iter()
                .find(|l| l.contains(&format!("id: \"{id}\"")))
                .unwrap_or_else(|| panic!("{id} absent de clean.rs"));
            assert!(line.contains("risk: \"sur\""), "{id} n'est pas marqué sûr");
            assert!(
                line.contains("admin: false"),
                "{id} demande les droits administrateur"
            );
        }
    }

    #[test]
    fn log_lines_stay_on_one_line_and_tail_is_bounded() {
        let l = log_line("2026-12-03 12:30", "chromium\nx\ty", 10, 2, 1);
        assert_eq!(l.lines().count(), 1);
        assert_eq!(l.split('\t').count(), 5);
        assert!(tail("", 5).is_empty());
        let log: String = (0..100).map(|i| format!("l{i}\n")).collect();
        let t = tail(&log, 5);
        assert_eq!(t, vec!["l95", "l96", "l97", "l98", "l99"]);
        assert_eq!(tail("a\n\n\nb\n", 10), vec!["a", "b"]);
    }

    #[test]
    fn long_or_quoted_paths_get_a_clear_error() {
        assert_eq!(validate_exe(r"C:\x\BoiteAOutils.exe"), Ok(()));
        assert_eq!(validate_exe("C:\\x\\\"y.exe"), Err(ERR_PATH));
        assert_eq!(validate_exe(""), Err(ERR_PATH));
        // /TR : 261 caractères au plus, guillemets et drapeau compris
        let room = MAX_TR - format!("\"\" {FLAG}").chars().count();
        let ok = format!("C:\\{}", "a".repeat(room - 3));
        assert_eq!(command(&ok).chars().count(), MAX_TR);
        assert_eq!(validate_exe(&ok), Ok(()));
        assert_eq!(validate_exe(&format!("{ok}a")), Err(ERR_TOO_LONG));
        // les caractères non ASCII comptent pour un caractère
        let uni = format!("C:\\{}", "é".repeat(room - 3));
        assert_eq!(validate_exe(&uni), Ok(()));
    }

    #[test]
    fn stale_task_target_is_rewritten() {
        let cur = r"C:\Program Files\B\BoiteAOutils.exe";
        assert!(!needs_rewrite(Some(cur), cur));
        assert!(!needs_rewrite(Some(&cur.to_uppercase()), cur)); // Windows : casse ignorée
        assert!(needs_rewrite(Some(r"D:\old\BoiteAOutils.exe"), cur));
        assert!(needs_rewrite(None, cur));
        assert!(needs_rewrite(Some(""), cur));
    }

    #[test]
    fn uninstall_removes_the_scheduled_task_silently() {
        let a = delete_args();
        assert_eq!(
            a,
            vec!["/Delete", "/TN", "BoiteAOutils\\NettoyageAuto", "/F"]
        );
    }
}
