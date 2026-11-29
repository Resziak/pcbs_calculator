use crate::js::num_str;

/// `new Intl.NumberFormat('en-US').format(n)`
pub fn format_number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    let sign = if n.is_sign_negative() { "-" } else { "" };
    if n.is_infinite() {
        return format!("{sign}∞");
    }
    // Round the shortest decimal form half-up to three places.
    let text = n.abs().to_string();
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut digits: Vec<u8> = int.bytes().chain(frac.bytes().chain(std::iter::repeat(b'0')).take(3)).collect();
    if frac.as_bytes().get(3).is_some_and(|d| *d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let split = digits.len() - 3;
    let mut out = String::from(sign);
    for (i, d) in digits[..split].iter().enumerate() {
        if i > 0 && (split - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*d as char);
    }
    let frac: String = digits[split..].iter().map(|d| *d as char).collect();
    let frac = frac.trim_end_matches('0');
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    out
}

pub fn format_size_gb(gb: f64) -> String {
    if gb >= 1000.0 {
        format!("{}TB", num_str((gb / 1000.0 + 0.5).floor()))
    } else {
        format!("{}GB", num_str(gb))
    }
}
