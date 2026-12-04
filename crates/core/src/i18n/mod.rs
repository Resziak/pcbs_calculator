mod data;

/// The interface languages, in the order the texts are listed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
    Hi,
    Es,
    Fr,
    Ar,
    Pt,
    Ru,
    De,
    Ja,
}

impl Lang {
    pub const ALL: [Lang; 10] = [
        Lang::En,
        Lang::Zh,
        Lang::Hi,
        Lang::Es,
        Lang::Fr,
        Lang::Ar,
        Lang::Pt,
        Lang::Ru,
        Lang::De,
        Lang::Ja,
    ];

    pub fn code(self) -> &'static str {
        ["en", "zh", "hi", "es", "fr", "ar", "pt", "ru", "de", "ja"][self as usize]
    }

    /// The language's name for itself.
    pub fn name(self) -> &'static str {
        [
            "English",
            "中文",
            "हिन्दी",
            "Español",
            "Français",
            "العربية",
            "Português",
            "Русский",
            "Deutsch",
            "日本語",
        ][self as usize]
    }

    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }

    /// The language of a browser tag such as `pt-BR`.
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let primary = tag.split(['-', '_']).next().unwrap_or_default();
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(primary))
    }
}

/// The text for `key` with `{0}`, `{1}` filled in; the key itself if there is none.
pub fn t(lang: Lang, key: &str, args: &[&str]) -> String {
    let Some(texts) = data::lookup(key) else {
        return key.to_string();
    };
    args.iter()
        .enumerate()
        .fold(texts[lang as usize].to_string(), |out, (i, arg)| out.replace(&format!("{{{i}}}"), arg))
}
