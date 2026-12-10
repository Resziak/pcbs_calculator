use pcbs_core::settings::{parse_classic, parse_level};

#[test]
fn corrupt_saved_level_is_ignored() {
    assert!(parse_level(Some("garbage")).is_none());
    assert!(parse_level(Some("{\"level\":\"3\",\"percent\":1}")).is_none());
    assert!(parse_level(Some("null")).is_none());
    assert!(parse_level(None).is_none());
}

#[test]
fn saved_level_round_trips_unchanged() {
    let text = "{\"level\":12,\"percent\":40,\"isSandbox\":true}";
    let level = parse_level(Some(text)).unwrap();
    assert!(level.is_sandbox);
    assert_eq!(serde_json::to_string(&level).unwrap(), text);
    assert!(!parse_level(Some("{\"level\":1,\"percent\":0}")).unwrap().is_sandbox);
}

#[test]
fn saved_classic_defaults_to_modern_and_parses_true() {
    assert!(!parse_classic(None));
    assert!(!parse_classic(Some("false")));
    assert!(!parse_classic(Some("garbage")));
    assert!(parse_classic(Some("true")));
}
