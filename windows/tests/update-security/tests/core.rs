use base64::Engine;
use serde_json::json;
use std::io::Cursor;
use update_core::*;

fn enc(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s)
}

/// Paire de clés et signature produites comme `tauri signer` : fichier .pub / .sig encodés en base64.
fn signed(data: &[u8]) -> (String, Vec<u8>) {
    signed_for(data, "2.5.0")
}

fn signed_for(data: &[u8], version: &str) -> (String, Vec<u8>) {
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let comment = format!("timestamp:1\tfile:BoiteAOutils-Setup.exe\tversion:{version}");
    let sig = minisign::sign(
        Some(&kp.pk),
        &kp.sk,
        Cursor::new(data),
        Some(&comment),
        Some("test"),
    )
    .unwrap();
    (
        enc(&kp.pk.to_box().unwrap().to_string()),
        enc(&sig.into_string()).into_bytes(),
    )
}

fn release(tag: &str, assets: &[(&str, u64)]) -> serde_json::Value {
    json!({
        "tag_name": tag, "draft": false, "prerelease": false, "body": "Nouveautés",
        "assets": assets.iter().map(|(n, s)| json!({ "name": n, "size": s, "browser_download_url": "https://evil.example/x" })).collect::<Vec<_>>()
    })
}
const BOTH: [(&str, u64); 2] = [(EXE_NAME, 5_000_000), (SIG_NAME, 400)];

#[test]
fn tags_and_ordering() {
    assert!(parse_tag("v2.5.0").is_some() && parse_tag("2.5.0").is_some());
    for bad in [
        "",
        "v",
        "v2.5",
        "v2.5.0-beta.1",
        "v2.5.0+x",
        "latest",
        "v2.5.0 ",
        "vv2.5.0",
        "v-1.0.0",
    ] {
        assert!(parse_tag(bad).is_none(), "{bad:?}");
    }
    assert!(is_newer("2.4.1", "v2.5.0"));
    assert!(
        is_newer("2.4.9", "2.4.10"),
        "comparaison numérique, pas alphabétique"
    );
    assert!(!is_newer("2.4.1", "v2.4.1"), "même version");
    assert!(!is_newer("2.4.1", "v2.4.0"), "retour arrière");
    assert!(!is_newer("2.4.1", "v1.9.9"));
    assert!(!is_newer("2.4.1", "garbage") && !is_newer("garbage", "2.9.9"));
}

#[test]
fn release_selection() {
    let r = parse_release(&release("v2.5.0", &BOTH), "2.4.1")
        .unwrap()
        .unwrap();
    assert_eq!(r.version, "2.5.0");
    // l'adresse n'est jamais celle de la réponse du serveur
    assert_eq!(r.exe_url, "https://github.com/jeremdevgit/boite-a-outils/releases/download/v2.5.0/BoiteAOutils-Setup.exe");
    assert_eq!(r.sig_url, format!("{}.sig", r.exe_url));
    assert_eq!(r.size, 5_000_000);
    // pas plus récente
    assert_eq!(
        parse_release(&release("v2.4.1", &BOTH), "2.4.1").unwrap(),
        None
    );
    assert_eq!(
        parse_release(&release("v2.4.0", &BOTH), "2.4.1").unwrap(),
        None
    );
    // signature absente de la publication : pas de proposition
    assert_eq!(
        parse_release(&release("v2.5.0", &[(EXE_NAME, 5)]), "2.4.1").unwrap(),
        None
    );
    assert_eq!(
        parse_release(&release("v2.5.0", &[(SIG_NAME, 5)]), "2.4.1").unwrap(),
        None
    );
    // nom d'asset exact uniquement
    assert_eq!(
        parse_release(
            &release(
                "v2.5.0",
                &[("BoiteAOutils-Setup.exe.exe", 5), (SIG_NAME, 5)]
            ),
            "2.4.1"
        )
        .unwrap(),
        None
    );
    assert_eq!(
        parse_release(
            &release("v2.5.0", &[("boiteaoutils-setup.exe", 5), (SIG_NAME, 5)]),
            "2.4.1"
        )
        .unwrap(),
        None
    );
    // brouillon, préversion, tag illisible
    let mut j = release("v2.5.0", &BOTH);
    j["prerelease"] = json!(true);
    assert_eq!(parse_release(&j, "2.4.1").unwrap(), None);
    j["prerelease"] = json!(false);
    j["draft"] = json!(true);
    assert_eq!(parse_release(&j, "2.4.1").unwrap(), None);
    assert!(parse_release(&release("nightly", &BOTH), "2.4.1").is_err());
}

#[test]
fn size_limits() {
    assert!(parse_release(&release("v2.5.0", &[(EXE_NAME, 0), (SIG_NAME, 5)]), "2.4.1").is_err());
    assert!(parse_release(
        &release("v2.5.0", &[(EXE_NAME, MAX_SIZE + 1), (SIG_NAME, 5)]),
        "2.4.1"
    )
    .is_err());
    assert!(parse_release(
        &release("v2.5.0", &[(EXE_NAME, MAX_SIZE), (SIG_NAME, 5)]),
        "2.4.1"
    )
    .unwrap()
    .is_some());
}

#[test]
fn hosts() {
    for ok in [
        "https://api.github.com/repos/x",
        "https://github.com/a/b",
        "https://objects.githubusercontent.com/x?y=1",
        "https://release-assets.githubusercontent.com/z",
    ] {
        assert!(url_allowed(ok), "{ok}");
    }
    for bad in [
        "http://github.com/a",
        "https://evil.example/",
        "https://github.com.evil.example/",
        "https://github.com@evil.example/",
        "https://evil.example\\@github.com/",
        "https://github.com:444/a",
        "ftp://github.com/",
        "https://sub.github.com/",
        "//github.com/a",
        "https://github.com.",
        "",
    ] {
        assert!(!url_allowed(bad), "{bad}");
    }
}

#[test]
fn notes_are_plain_and_truncated() {
    assert_eq!(clean_notes("  a\r\nb \x1b[31m\0 "), "a\nb [31m");
    let long = "é".repeat(NOTES_MAX + 50);
    let n = clean_notes(&long);
    assert_eq!(n.chars().count(), NOTES_MAX + 1);
    assert!(n.ends_with('…'));
    assert_eq!(
        clean_notes(&"x".repeat(NOTES_MAX)).chars().count(),
        NOTES_MAX
    );
}

#[test]
fn valid_signature_accepted() {
    let data = b"installateur authentique".to_vec();
    let (pk, sig) = signed(&data);
    verify_signature(&data, &sig, &pk, "2.5.0").unwrap();
}

#[test]
fn modified_file_refused() {
    let data = b"installateur authentique".to_vec();
    let (pk, sig) = signed(&data);
    let mut tampered = data.clone();
    tampered[0] ^= 1;
    assert_eq!(
        verify_signature(&tampered, &sig, &pk, "2.5.0"),
        Err(ERR_SIG_BAD.to_string())
    );
    tampered = data.clone();
    tampered.push(0);
    assert_eq!(
        verify_signature(&tampered, &sig, &pk, "2.5.0"),
        Err(ERR_SIG_BAD.to_string())
    );
}

#[test]
fn other_key_refused() {
    let data = b"installateur".to_vec();
    let (_, sig) = signed(&data);
    let (other_pk, _) = signed(b"autre");
    assert!(verify_signature(&data, &sig, &other_pk, "2.5.0").is_err());
    // et la clé embarquée du dépôt ne valide pas une signature de test
    assert!(verify_embedded(&data, &sig, "2.5.0").is_err());
}

#[test]
fn missing_or_garbled_signature_refused() {
    let data = b"x".to_vec();
    let (pk, sig) = signed(&data);
    assert_eq!(
        verify_signature(&data, b"", &pk, "2.5.0"),
        Err(ERR_SIG_MISSING.to_string())
    );
    assert_eq!(
        verify_signature(&data, b" \r\n ", &pk, "2.5.0"),
        Err(ERR_SIG_MISSING.to_string())
    );
    assert!(verify_signature(&data, b"%%% pas du base64 %%%", &pk, "2.5.0").is_err());
    assert!(verify_signature(
        &data,
        enc("untrusted comment: x\nnope\n").as_bytes(),
        &pk,
        "2.5.0"
    )
    .is_err());
    assert!(verify_signature(&data, &sig[..sig.len() / 2], &pk, "2.5.0").is_err());
    assert!(verify_signature(&data, &vec![b'A'; 5000], &pk, "2.5.0").is_err());
    // clé publique illisible
    assert!(verify_signature(&data, &sig, "AAAA", "2.5.0").is_err());
}

#[test]
fn embedded_key_is_the_published_one() {
    // la ligne boite-a-outils-windows= de cles-publiques-maj.txt
    let text = String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(PUBLIC_KEY)
            .unwrap(),
    )
    .unwrap();
    assert!(text.starts_with("untrusted comment: minisign public key: 2C7DC3B21020A3F0"));
    assert!(minisign_verify::PublicKey::decode(&text).is_ok());
}

#[test]
fn failed_update_is_detected_at_next_launch() {
    let t = attempt_trace("2.4.1", "2.5.0");
    assert_eq!(
        failed_attempt(&t, "2.4.1"),
        Some("2.5.0".to_string()),
        "version inchangée : échec"
    );
    assert_eq!(
        failed_attempt(&t, "2.5.0"),
        None,
        "version changée : réussie"
    );
    assert_eq!(failed_attempt(&t, "2.6.0"), None);
    assert_eq!(failed_attempt("pas\ndu json", "2.4.1"), None);
    assert_eq!(
        failed_attempt(r#"{"from":"2.4.1","to":"<script>"}"#, "2.4.1"),
        None
    );
    assert_eq!(
        failed_attempt(r#"{"from":"2.4.1","to":"2.4.0"}"#, "2.4.1"),
        None
    );
}

#[test]
fn signature_must_name_the_announced_version() {
    let data = b"installateur".to_vec();
    let (pk, sig) = signed_for(&data, "2.4.0"); // ancien installateur, signature valide
    assert_eq!(verify_signature(&data, &sig, &pk, "2.4.0"), Ok(()));
    assert_eq!(
        verify_signature(&data, &sig, &pk, "2.5.0"),
        Err(ERR_VERSION.to_string()),
        "republié sous un nouveau tag"
    );
    assert_eq!(
        verify_signature(&data, &sig, &pk, "2.4"),
        Err(ERR_VERSION.to_string())
    );
    assert_eq!(
        verify_signature(&data, &sig, &pk, ""),
        Err(ERR_VERSION.to_string())
    );
    // sans mention de version dans le commentaire signé
    let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let s = minisign::sign(
        Some(&kp.pk),
        &kp.sk,
        Cursor::new(&data[..]),
        Some("timestamp:1"),
        None,
    )
    .unwrap();
    let (pk2, sig2) = (
        enc(&kp.pk.to_box().unwrap().to_string()),
        enc(&s.into_string()).into_bytes(),
    );
    assert_eq!(
        verify_signature(&data, &sig2, &pk2, "2.5.0"),
        Err(ERR_VERSION.to_string())
    );
    // 2.5.0 ne vaut pas 2.5.01 ni « version:2.5.0x »
    let (pk3, sig3) = signed_for(&data, "2.5.0x");
    assert!(verify_signature(&data, &sig3, &pk3, "2.5.0").is_err());
}
