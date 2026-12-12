use ameliorations::disk_history::*;

const DAY: u64 = 86400;
fn d(n: &str, total: u64, free: u64) -> Drive {
    Drive { name: n.into(), total, free }
}

#[test]
fn records_and_prunes_after_90_days() {
    let now = 200 * DAY;
    let mut h = vec![];
    h = record(h, now - 100 * DAY, vec![d("C:", 100, 50)]);
    h = record(h, now - 89 * DAY, vec![d("C:", 100, 40)]);
    h = record(h, now, vec![d("C:", 100, 30)]);
    assert_eq!(h.len(), 2, "le relevé de 100 jours est oublié");
    assert_eq!(h[0].time, now - 89 * DAY);
}

#[test]
fn repeated_launches_replace_the_previous_sample() {
    let h = record(vec![], 1000 * DAY, vec![d("C:", 100, 50)]);
    let h = record(h, 1000 * DAY + 600, vec![d("C:", 100, 45)]);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].drives[0].free, 45);
    let h = record(h, 1000 * DAY + 8000, vec![d("C:", 100, 44)]);
    assert_eq!(h.len(), 2);
}

#[test]
fn unreadable_drives_and_clock_changes() {
    let h = record(vec![], 500 * DAY, vec![d("C:", 0, 0), d("D:", 10, 20)]);
    assert!(h.is_empty(), "aucun disque valide : pas de relevé");
    let h = record(vec![], 500 * DAY, vec![d("C:", 100, 0)]);
    assert_eq!(h.len(), 1, "disque plein (0 octet libre) enregistré");
    // horloge reculée : les relevés « du futur » sont retirés
    let h = record(h, 400 * DAY, vec![d("C:", 100, 10)]);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].time, 400 * DAY);
}

#[test]
fn several_drives_and_series() {
    let mut h = record(vec![], 10 * DAY, vec![d("C:", 100, 50), d("D:", 1000, 900)]);
    h = record(h, 11 * DAY, vec![d("C:", 100, 40)]); // D: débranché
    h = record(h, 12 * DAY, vec![d("C:", 100, 30), d("D:", 1000, 800)]);
    assert_eq!(series(&h, "C:").len(), 3);
    assert_eq!(series(&h, "d:"), vec![(10 * DAY, 100, 1000), (12 * DAY, 200, 1000)]);
    assert!(series(&h, "Z:").is_empty());
}

#[test]
fn cap_on_samples() {
    let mut h = vec![];
    for i in 0..(MAX_SAMPLES as u64 + 50) {
        h = record(h, 1_000_000 + i * MIN_GAP, vec![d("C:", 100, 50)]);
    }
    assert_eq!(h.len(), MAX_SAMPLES.min(90 * 24 + 1));
}

#[test]
fn file_round_trip_and_corruption() {
    let h = record(vec![], 77 * DAY, vec![d("C:", 100, 50), d("E:", 5, 5)]);
    assert_eq!(parse(&serialize(&h)), h);
    for bad in ["", "null", "{", "[]", r#"{"samples":3}"#, r#"{"samples":[{"t":1}]}"#, r#"{"samples":[{"t":1,"d":[{"n":"C:","t":0,"f":0}]}]}"#, r#"{"samples":[{"t":1,"d":[{"n":"C:","t":5,"f":9}]}]}"#] {
        let p = parse(bad);
        assert!(p.iter().all(|s| s.drives.iter().all(|d| d.total > 0 && d.free <= d.total)), "{bad}");
    }
    assert!(parse("{").is_empty());
    // désordre dans le fichier : trié à la lecture
    let p = parse(r#"{"samples":[{"t":9,"d":[{"n":"C:","t":2,"f":1}]},{"t":3,"d":[{"n":"C:","t":2,"f":1}]}]}"#);
    assert_eq!(p[0].time, 3);
}

#[test]
fn days_to_full_trend() {
    // +1 Go par jour, 10 Go libres
    let gb = 1_000_000_000u64;
    let pts: Vec<_> = (0..5).map(|i| (i * DAY, 90 * gb + i * gb, 100 * gb)).collect();
    assert_eq!(days_to_full(&pts), Some(6)); // 6 Go libres au dernier relevé
    // stable, en baisse, trop peu de données ou trop court
    assert_eq!(days_to_full(&[(0, 5, 10), (DAY * 3, 5, 10), (DAY * 6, 5, 10)]), None);
    assert_eq!(days_to_full(&[(0, 9, 10), (DAY * 3, 8, 10), (DAY * 6, 7, 10)]), None);
    assert_eq!(days_to_full(&pts[..2]), None);
    assert_eq!(days_to_full(&[(0, 1, 10), (60, 2, 10), (120, 3, 10)]), None);
    // disque déjà plein
    assert_eq!(days_to_full(&[(0, 8, 10), (DAY * 3, 9, 10), (DAY * 6, 10, 10)]), Some(0));
}

#[test]
fn drive_names_from_the_user_file_are_validated() {
    assert!(valid_drive_name("C:"));
    assert!(valid_drive_name("z:"));
    for bad in ["", "C", "C:\\", "<img src=x onerror=alert(1)>", "\"><svg>", "CC:", ":C", "é:"] {
        assert!(!valid_drive_name(bad), "{bad}");
    }
    // lecture : un nom piégé est écarté, les autres disques restent
    let json = r#"{"samples":[{"t":100,"d":[{"n":"<img src=x onerror=alert(1)>","t":10,"f":5},{"n":"C:","t":10,"f":5}]}]}"#;
    let h = parse(json);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].drives.len(), 1);
    assert_eq!(h[0].drives[0].name, "C:");
    // écriture : même filtre
    let h = record(vec![], 1000, vec![d("\"><x>", 10, 5), d("D:", 10, 5)]);
    assert_eq!(h[0].drives.len(), 1);
    assert_eq!(record(vec![], 1000, vec![d("\"><x>", 10, 5)]).len(), 0);
}
