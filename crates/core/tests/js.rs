use pcbs_core::format::*;
use pcbs_core::js::*;

#[test]
fn test_js_conversion_rules() {
    // Test all Js variants with num()
    assert!(Js::Missing.num().is_nan());
    assert_eq!(Js::Null.num(), 0.0);
    assert_eq!(Js::Bool(true).num(), 1.0);
    assert_eq!(Js::Bool(false).num(), 0.0);
    assert_eq!(Js::Num(42.0).num(), 42.0);
    assert_eq!(Js::Str("123".to_string()).num(), 123.0);
    assert_eq!(Js::Str("  456  ".to_string()).num(), 456.0);
    assert!(Js::Str("abc".to_string()).num().is_nan());
    assert!(Js::Str("123abc".to_string()).num().is_nan());
    assert_eq!(Js::Str("".to_string()).num(), 0.0);
    assert_eq!(Js::Str("Infinity".to_string()).num(), f64::INFINITY);
    assert_eq!(Js::Str("-Infinity".to_string()).num(), f64::NEG_INFINITY);

    // Test num_or()
    assert_eq!(Js::Missing.num_or(5.0), 5.0);
    assert_eq!(Js::Null.num_or(5.0), 5.0);
    assert_eq!(Js::Bool(false).num_or(5.0), 5.0);
    assert_eq!(Js::Num(0.0).num_or(5.0), 5.0);
    assert_eq!(Js::Num(f64::NAN).num_or(5.0), 5.0);
    assert_eq!(Js::Bool(true).num_or(5.0), 1.0);
    assert_eq!(Js::Num(42.0).num_or(5.0), 42.0);

    // Test truthy()
    assert!(!Js::Missing.truthy());
    assert!(!Js::Null.truthy());
    assert!(!Js::Bool(false).truthy());
    assert!(Js::Bool(true).truthy());
    assert!(!Js::Num(0.0).truthy());
    assert!(!Js::Num(f64::NAN).truthy());
    assert!(Js::Num(1.0).truthy());
    assert!(Js::Num(-1.0).truthy());
    assert!(!Js::Str("".to_string()).truthy());
    assert!(Js::Str("false".to_string()).truthy());

    // Test nullish()
    assert!(Js::Missing.nullish());
    assert!(Js::Null.nullish());
    assert!(!Js::Bool(true).nullish());
    assert!(!Js::Num(0.0).nullish());
    assert!(!Js::Str("".to_string()).nullish());

    // Test text()
    assert_eq!(Js::Missing.text(), "undefined");
    assert_eq!(Js::Null.text(), "null");
    assert_eq!(Js::Bool(true).text(), "true");
    assert_eq!(Js::Bool(false).text(), "false");
    assert_eq!(Js::Num(42.0).text(), "42");
    assert_eq!(Js::Str("hello".to_string()).text(), "hello");

    // Test is_missing()
    assert!(Js::Missing.is_missing());
    assert!(!Js::Null.is_missing());
    assert!(!Js::Bool(true).is_missing());
    assert!(!Js::Num(0.0).is_missing());
    assert!(!Js::Str("".to_string()).is_missing());

    // Test as_str()
    assert_eq!(Js::Str("hello".to_string()).as_str(), Some("hello"));
    assert_eq!(Js::Missing.as_str(), None);
    assert_eq!(Js::Null.as_str(), None);
    assert_eq!(Js::Bool(true).as_str(), None);
    assert_eq!(Js::Num(42.0).as_str(), None);

    // Test is_true()
    assert!(Js::Bool(true).is_true());
    assert!(!Js::Bool(false).is_true());
    assert!(!Js::Missing.is_true());
    assert!(!Js::Null.is_true());

    // Test is_false()
    assert!(Js::Bool(false).is_false());
    assert!(!Js::Bool(true).is_false());
    assert!(!Js::Missing.is_false());
    assert!(!Js::Null.is_false());

    // Test opt()
    assert_eq!(Js::Missing.opt(), None);
    assert_eq!(Js::Null.opt(), None);
    assert_eq!(Js::Bool(false).opt(), Some(0.0));
    assert_eq!(Js::Num(42.0).opt(), Some(42.0));
    assert_eq!(Js::Str("123".to_string()).opt(), Some(123.0));

    // Test parse_number()
    assert_eq!(parse_number(""), 0.0);
    assert_eq!(parse_number("123"), 123.0);
    assert_eq!(parse_number("  456  "), 456.0);
    assert!(parse_number("abc").is_nan());
    assert!(parse_number("123abc").is_nan());
    assert_eq!(parse_number("Infinity"), f64::INFINITY);
    assert_eq!(parse_number("+Infinity"), f64::INFINITY);
    assert_eq!(parse_number("-Infinity"), f64::NEG_INFINITY);
    assert_eq!(parse_number("123.456"), 123.456);

    // Test parse_int()
    assert!(parse_int("").is_nan());
    assert_eq!(parse_int("123"), 123.0);
    assert_eq!(parse_int("  456  "), 456.0);
    assert!(parse_int("abc").is_nan());
    assert_eq!(parse_int("123abc"), 123.0);
    assert_eq!(parse_int("-123"), -123.0);
    assert_eq!(parse_int("+123"), 123.0);

    // Test or()
    assert_eq!(or(0.0, 5.0), 5.0);
    assert_eq!(or(f64::NAN, 5.0), 5.0);
    assert_eq!(or(1.0, 5.0), 1.0);
    assert_eq!(or(42.0, 5.0), 42.0);

    // Test truthy(x)
    assert!(!truthy(0.0));
    assert!(!truthy(f64::NAN));
    assert!(truthy(1.0));
    assert!(truthy(-1.0));

    // Test js_min()
    assert_eq!(js_min(1.0, 2.0), 1.0);
    assert!(js_min(f64::NAN, 2.0).is_nan());
    assert!(js_min(1.0, f64::NAN).is_nan());

    // Test js_max()
    assert_eq!(js_max(1.0, 2.0), 2.0);
    assert!(js_max(f64::NAN, 2.0).is_nan());
    assert!(js_max(1.0, f64::NAN).is_nan());

    // Test num_str()
    assert_eq!(num_str(f64::NAN), "NaN");
    assert_eq!(num_str(f64::INFINITY), "Infinity");
    assert_eq!(num_str(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(num_str(0.0), "0");
    assert_eq!(num_str(42.0), "42");
    assert_eq!(num_str(42.5), "42.5");

    // Test format_number()
    assert_eq!(format_number(f64::NAN), "NaN");
    assert_eq!(format_number(f64::INFINITY), "∞");
    assert_eq!(format_number(f64::NEG_INFINITY), "-∞");
    assert_eq!(format_number(0.0), "0");
    assert_eq!(format_number(1234.56789), "1,234.568");
    assert_eq!(format_number(-1234.56789), "-1,234.568");
    assert_eq!(format_number(999.9999), "1,000");
    assert_eq!(format_number(1000.0), "1,000");

    // Test format_size_gb()
    assert_eq!(format_size_gb(1000.0), "1TB");
    assert_eq!(format_size_gb(500.0), "500GB");
    assert_eq!(format_size_gb(1000.5), "1TB");
}

#[test]
fn values_convert_to_and_from_json_like_javascript() {
    let read: Vec<Js> = serde_json::from_str(r#"[null, true, 2.5, "a", [1], {}]"#).unwrap();
    assert_eq!(read, [Js::Null, Js::Bool(true), Js::Num(2.5), Js::Str("a".into()), Js::Null, Js::Null]);
    let written = [
        Js::Missing,
        Js::Null,
        Js::Bool(false),
        Js::Num(42.0),
        Js::Num(42.5),
        Js::Num(f64::NAN),
        Js::Str("a".into()),
    ];
    assert_eq!(serde_json::to_string(&written).unwrap(), r#"[null,null,false,42,42.5,null,"a"]"#);
}
