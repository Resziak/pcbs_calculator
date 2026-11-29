//! The part data mixes numbers, text and blanks. They are read with JavaScript's
//! conversion rules.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Js {
    #[default]
    Missing,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
}

impl Js {
    /// `Number(x)`
    pub fn num(&self) -> f64 {
        match self {
            Js::Missing => f64::NAN,
            Js::Null => 0.0,
            Js::Bool(b) => f64::from(u8::from(*b)),
            Js::Num(n) => *n,
            Js::Str(s) => parse_number(s),
        }
    }
    /// `Number(x) || d`
    pub fn num_or(&self, d: f64) -> f64 {
        or(self.num(), d)
    }
    pub fn truthy(&self) -> bool {
        match self {
            Js::Missing | Js::Null => false,
            Js::Bool(b) => *b,
            Js::Num(n) => *n != 0.0 && !n.is_nan(),
            Js::Str(s) => !s.is_empty(),
        }
    }
    pub fn nullish(&self) -> bool {
        matches!(self, Js::Missing | Js::Null)
    }
    /// `String(x)`
    pub fn text(&self) -> String {
        match self {
            Js::Missing => "undefined".into(),
            Js::Null => "null".into(),
            Js::Bool(b) => b.to_string(),
            Js::Num(n) => num_str(*n),
            Js::Str(s) => s.clone(),
        }
    }
    pub fn is_missing(&self) -> bool {
        matches!(self, Js::Missing)
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Js::Str(s) => Some(s),
            _ => None,
        }
    }
    /// `x === true`
    pub fn is_true(&self) -> bool {
        matches!(self, Js::Bool(true))
    }
    /// `x === false`
    pub fn is_false(&self) -> bool {
        matches!(self, Js::Bool(false))
    }
    /// For optional number arguments: absent stays absent, anything else is `Number(x)`.
    pub fn opt(&self) -> Option<f64> {
        (!self.nullish()).then(|| self.num())
    }
}

/// `Number("...")`
pub fn parse_number(s: &str) -> f64 {
    let s = s.trim();
    match s {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ if s.bytes().any(|b| b.is_ascii_alphabetic() && b != b'e' && b != b'E') => f64::NAN,
        _ => s.parse().unwrap_or(f64::NAN),
    }
}

/// `parseInt(s)`
pub fn parse_int(s: &str) -> f64 {
    let s = s.trim_start();
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1.0, r),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

/// `x || d` for numbers: 0 and NaN are false.
pub fn or(x: f64, d: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        d
    } else {
        x
    }
}
pub fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}
/// `Math.min`: NaN wins.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `String(number)`
pub fn num_str(n: f64) -> String {
    if n.is_nan() {
        "NaN".into()
    } else if n.is_infinite() {
        if n > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        }
    } else if n == 0.0 {
        "0".into()
    } else {
        n.to_string()
    }
}

impl<'de> Deserialize<'de> for Js {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Value::deserialize(d)? {
            Value::Bool(b) => Js::Bool(b),
            Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => Js::Str(s),
            _ => Js::Null,
        })
    }
}

/// Whole numbers are written without a decimal point, as JavaScript does.
pub fn serialize_num<S: Serializer>(n: &f64, s: S) -> Result<S::Ok, S::Error> {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        s.serialize_i64(*n as i64)
    } else if n.is_finite() {
        s.serialize_f64(*n)
    } else {
        s.serialize_none()
    }
}

impl Serialize for Js {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Js::Missing | Js::Null => s.serialize_none(),
            Js::Bool(b) => s.serialize_bool(*b),
            Js::Num(n) => serialize_num(n, s),
            Js::Str(v) => s.serialize_str(v),
        }
    }
}
