//! The language of the texts klangd itself shows, in the panel and on the desktop.

/// The variables that name the language of texts, the first one set counts.
const LOCALE_VARS: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Lang {
    German,
    #[default]
    English,
}

impl Lang {
    /// The one of this process.
    pub(crate) fn from_env() -> Lang {
        Lang::of(|name| std::env::var(name).ok())
    }

    /// As the window has it (`lang.js`): German for a locale of "de", else English.
    fn of(var: impl Fn(&str) -> Option<String>) -> Lang {
        let set = |name| var(name).filter(|value| !value.is_empty());
        match LOCALE_VARS.into_iter().find_map(set) {
            Some(locale) if locale.starts_with("de") => Lang::German,
            _ => Lang::English,
        }
    }

    pub(crate) fn t(self, german: &'static str, english: &'static str) -> &'static str {
        match self {
            Lang::German => german,
            Lang::English => english,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_locale_set_names_the_language() {
        let lang = |set: &[(&str, &str)]| {
            Lang::of(|name| {
                let found = set.iter().find(|(var, _)| *var == name);
                found.map(|(_, value)| value.to_string())
            })
        };
        assert_eq!(lang(&[]), Lang::English);
        assert_eq!(lang(&[("LANG", "de_DE.UTF-8")]), Lang::German);
        let over = [("LC_MESSAGES", "en_GB.UTF-8"), ("LANG", "de_DE.UTF-8")];
        assert_eq!(lang(&over), Lang::English);
        let empty = [("LC_ALL", ""), ("LC_MESSAGES", "de_AT.UTF-8")];
        assert_eq!(lang(&empty), Lang::German);
    }
}
