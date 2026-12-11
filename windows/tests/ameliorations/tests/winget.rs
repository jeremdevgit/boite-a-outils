use ameliorations::winget_table::*;

const EN: &str = "Name                         Id                       Version      Available    Source\r\n\
-----------------------------------------------------------------------------------------\r\n\
7-Zip                        7zip.7zip                23.01        24.08        winget\r\n\
Mozilla Firefox (x64 fr)     Mozilla.Firefox          130.0        131.0        winget\r\n\
Visual Studio Code           Microsoft.VisualStudioCode 1.90.0     1.95.0       winget\r\n\
2 upgrades available.\r\n";

const FR: &str = "Nom                          ID                       Version      Disponible   Source\n\
-----------------------------------------------------------------------------------------\n\
Git                          Git.Git                  2.45.0       2.47.0       winget\n\
2 mises à niveau disponibles.\n";

#[test]
fn parses_upgrade_tables_in_english_and_french() {
    let en = parse_table(EN);
    assert!(en.len() >= 2, "{en:?}");
    assert_eq!(en[0]["id"], "7zip.7zip");
    assert_eq!(en[0]["version"], "23.01");
    assert_eq!(en[0]["available"], "24.08");
    assert_eq!(en[1]["name"], "Mozilla Firefox (x64 fr)");
    let fr = parse_table(FR);
    assert_eq!(fr.len(), 1);
    assert_eq!(fr[0]["id"], "Git.Git");
    assert_eq!(fr[0]["available"], "2.47.0");
}

#[test]
fn footer_and_noise_are_not_packages() {
    for p in parse_table(EN).iter().chain(parse_table(FR).iter()) {
        let id = p["id"].as_str().unwrap();
        assert!(!id.contains(' ') || id.starts_with("ARP\\"), "{id}");
    }
}

#[test]
fn empty_or_unexpected_output_gives_nothing() {
    assert!(parse_table("").is_empty());
    assert!(parse_table("No installed package found matching input criteria.").is_empty());
    assert!(parse_table("\u{0}\u{1}garbage\n---\n").is_empty());
    assert!(parse_table("Name Id\n--------------------------------\n").is_empty());
}

#[test]
fn old_or_unreadable_winget_versions() {
    for ok in ["v1.4.0", "v1.9.25200", "1.6.3133", "v2.0.0", " v1.10.340\r\n", "V1.4"] {
        assert!(version_ok(ok), "{ok}");
    }
    for bad in ["v1.3.2691", "v1.2.10271", "v0.9", "", "winget", "v1", "v1.x.0", "-1.9.0"] {
        assert!(!version_ok(bad), "{bad}");
    }
}
