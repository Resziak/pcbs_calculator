use pcbs_core::i18n::{t as translate, Lang};

fn t(key: &str, args: &[&str]) -> String {
    translate(Lang::En, key, args)
}

#[test]
fn matches_browser_tags_on_the_primary_subtag() {
    assert_eq!(Lang::from_tag("pt-BR"), Some(Lang::Pt));
    assert_eq!(Lang::from_tag("zh_TW"), Some(Lang::Zh));
    assert_eq!(Lang::from_tag("DE"), Some(Lang::De));
    assert_eq!(Lang::from_tag(""), None);
    assert_eq!(Lang::from_tag("ko"), None);
}

#[test]
fn every_language_has_a_code_a_name_and_a_direction() {
    for lang in Lang::ALL {
        assert_eq!(Lang::from_tag(lang.code()), Some(lang));
        assert!(!lang.name().is_empty());
        assert_eq!(lang.rtl(), lang == Lang::Ar);
    }
    assert_eq!(translate(Lang::Fr, "wr_remove", &["X"]), "Retirer X");
}

#[test]
fn unknown_key_is_returned_and_arguments_are_filled_in() {
    assert_eq!(t("nope", &[]), "nope");
    assert_eq!(t("level_badge", &["3", "40"]), "Level 3 · 40% through");
}

const OC_KEYS: [&str; 37] = [
    "tab_overclock",
    "oc_free_build",
    "oc_career",
    "oc_simple",
    "oc_detailed",
    "oc_motherboard",
    "oc_cooler",
    "oc_psu",
    "oc_storage",
    "oc_case",
    "oc_sticks",
    "oc_select",
    "oc_pick_all",
    "oc_clock",
    "oc_voltage",
    "oc_temp",
    "oc_timings",
    "oc_limit_voltage",
    "oc_limit_temp",
    "oc_limit_board",
    "oc_limit_cpu",
    "oc_too_hot_stock",
    "oc_no_data",
    "oc_ram_unverified",
    "oc_power",
    "oc_power_low",
    "oc_checked",
    "oc_unverified",
    "oc_scope",
    "oc_passed",
    "oc_crashed",
    "oc_too_hot",
    "oc_temp_seen",
    "oc_best",
    "oc_reset",
    "oc_limit_tested",
    "oc_ram_capped",
];

#[test]
fn too_hot_at_stock_text_is_about_the_margin() {
    assert_eq!(t("oc_too_hot_stock", &[]), "No safe temperature margin even at stock. Use a better cooler.");
}

/// Every text file under `dir`, joined.
fn sources(dir: &std::path::Path) -> String {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| match path.is_dir() {
            true => sources(&path),
            false if path.ends_with("i18n/data.rs") => String::new(),
            false => std::fs::read_to_string(path).unwrap(),
        })
        .collect()
}

#[test]
fn every_entry_is_used_and_resolves() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let used = sources(&crates.join("web/src")) + &sources(&crates.join("core/src"));
    let table = std::fs::read_to_string(crates.join("core/src/i18n/data.rs")).unwrap();
    let keys: Vec<&str> = table
        .lines()
        .filter_map(|l| l.trim().strip_prefix('"')?.split_once("\" => ["))
        .map(|(key, _)| key)
        .collect();
    assert!(keys.len() > 100, "only {} keys read", keys.len());
    for key in keys {
        assert!(used.contains(&format!("\"{key}\"")), "{key} is never used");
        assert_ne!(t(key, &[]), key, "{key}");
        let holes = |text: &str| (0..10).map(|i| text.matches(&format!("{{{i}}}")).count()).collect::<Vec<_>>();
        for lang in Lang::ALL {
            let text = translate(lang, key, &[]);
            assert!(!text.is_empty(), "{key}");
            assert_eq!(holes(&text), holes(&t(key, &[])), "{key}: {text}");
        }
    }
}

#[test]
fn used_keys_exist() {
    let more = [
        "compat_clear",
        "compat_clash",
        "cb_multi",
        "cb_single",
        "cb_target",
        "cb_offset",
        "data_title",
        "data_help_game",
        "data_not_saved",
        "classic_ui",
    ];
    for key in OC_KEYS.into_iter().chain(more) {
        assert_ne!(t(key, &[]), key, "{key}");
    }
    assert_eq!(t("compat_clash", &["A + B"]), "These parts do not fit together: A + B");
}
