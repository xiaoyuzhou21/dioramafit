//! Interface language: `--lang zh|en` explicitly (anywhere in the
//! argument list, including alongside `--help` or a subcommand),
//! otherwise the locale (`LC_ALL` > `LC_MESSAGES` > `LANG`; the first
//! non-empty value containing `zh`, case-insensitively, means Chinese,
//! anything else English). Help, the human summary, theme
//! descriptions and error messages follow the selected language; JSON
//! field names stay English for stable machine consumption.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// Parse an explicit `--lang` value: `zh`, `zh-CN`, `zh_CN.UTF-8`,
    /// `en`, `en-US`, … Anything else is rejected.
    pub fn parse(value: &str) -> Option<Lang> {
        let v = value.trim().to_ascii_lowercase();
        if v == "zh" || v.starts_with("zh-") || v.starts_with("zh_") {
            Some(Lang::Zh)
        } else if v == "en" || v.starts_with("en-") || v.starts_with("en_") {
            Some(Lang::En)
        } else {
            None
        }
    }

    /// Locale detection from the environment, POSIX precedence:
    /// the first non-empty of LC_ALL, LC_MESSAGES, LANG decides.
    pub fn from_env() -> Lang {
        let get = |k: &str| std::env::var(k).ok();
        Self::detect(
            get("LC_ALL").as_deref(),
            get("LC_MESSAGES").as_deref(),
            get("LANG").as_deref(),
        )
    }

    pub fn detect(lc_all: Option<&str>, lc_messages: Option<&str>, lang: Option<&str>) -> Lang {
        for v in [lc_all, lc_messages, lang].into_iter().flatten() {
            let v = v.trim();
            if !v.is_empty() {
                return if v.to_ascii_lowercase().contains("zh") {
                    Lang::Zh
                } else {
                    Lang::En
                };
            }
        }
        Lang::En
    }

    pub fn is_zh(self) -> bool {
        self == Lang::Zh
    }
}

/// Pick the message for `lang` (Chinese first argument, English second).
pub fn t<'a>(lang: Lang, zh: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_precedence_and_zh_detection() {
        // LC_ALL beats LC_MESSAGES beats LANG; first non-empty decides.
        assert_eq!(
            Lang::detect(
                Some("zh_CN.UTF-8"),
                Some("en_US.UTF-8"),
                Some("en_US.UTF-8")
            ),
            Lang::Zh
        );
        assert_eq!(
            Lang::detect(
                Some("en_US.UTF-8"),
                Some("zh_CN.UTF-8"),
                Some("zh_CN.UTF-8")
            ),
            Lang::En
        );
        assert_eq!(
            Lang::detect(None, Some("zh_TW.UTF-8"), Some("en_US.UTF-8")),
            Lang::Zh
        );
        assert_eq!(
            Lang::detect(Some(""), Some("  "), Some("zh-Hans-CN")),
            Lang::Zh
        );
        assert_eq!(Lang::detect(None, None, Some("C.UTF-8")), Lang::En);
        assert_eq!(Lang::detect(None, None, None), Lang::En);
        // Case-insensitive substring, per the shared standard.
        assert_eq!(Lang::detect(None, None, Some("ZH_cn")), Lang::Zh);
    }

    #[test]
    fn explicit_lang_parsing() {
        assert_eq!(Lang::parse("zh"), Some(Lang::Zh));
        assert_eq!(Lang::parse("zh-CN"), Some(Lang::Zh));
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("EN_us"), Some(Lang::En));
        assert_eq!(Lang::parse("fr"), None);
        assert_eq!(Lang::parse(""), None);
        assert_eq!(Lang::parse("zho"), None);
    }
}
