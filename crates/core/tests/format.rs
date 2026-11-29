use pcbs_core::format::{format_number, format_size_gb};

#[test]
fn numbers_are_grouped_and_rounded_to_three_places() {
    for (value, text) in [
        (0.0, "0"),
        (999.0, "999"),
        (1000.0, "1,000"),
        (1234567.5, "1,234,567.5"),
        (-1234.0, "-1,234"),
        (1.2345, "1.235"),
        (9.9999, "10"),
        (999.9999, "1,000"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "∞"),
        (f64::NEG_INFINITY, "-∞"),
    ] {
        assert_eq!(format_number(value), text, "{value}");
    }
}

#[test]
fn sizes_switch_to_terabytes() {
    assert_eq!(format_size_gb(500.0), "500GB");
    assert_eq!(format_size_gb(1000.0), "1TB");
    assert_eq!(format_size_gb(2000.0), "2TB");
}
