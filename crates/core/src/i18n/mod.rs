mod data;

/// The text for `key` with `{0}`, `{1}` filled in; the key itself if there is none.
pub fn t(key: &str, args: &[&str]) -> String {
    let Some(text) = data::lookup(key) else {
        return key.to_string();
    };
    args.iter()
        .enumerate()
        .fold(text.to_string(), |out, (i, arg)| out.replace(&format!("{{{i}}}"), arg))
}
