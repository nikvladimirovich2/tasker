//! Fluent-based UI strings. Files live in `locales/*.ftl` and are compiled into the binary.

use std::collections::BTreeSet;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use tasker_core::parse::Keywords;
use unic_langid::LanguageIdentifier;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    SrLatn,
    SrCyrl,
    Zh,
}

pub const SOURCES: [(Lang, &str, &str); 5] = [
    (Lang::En, "en", include_str!("../../../locales/en.ftl")),
    (Lang::Ru, "ru", include_str!("../../../locales/ru.ftl")),
    (Lang::SrLatn, "sr-Latn", include_str!("../../../locales/sr-Latn.ftl")),
    (Lang::SrCyrl, "sr-Cyrl", include_str!("../../../locales/sr-Cyrl.ftl")),
    (Lang::Zh, "zh-Hans", include_str!("../../../locales/zh-Hans.ftl")),
];

impl Lang {
    pub fn code(self) -> &'static str {
        SOURCES.iter().find(|(l, _, _)| *l == self).map(|(_, c, _)| *c).unwrap_or("en")
    }

    fn source(self) -> &'static str {
        SOURCES.iter().find(|(l, _, _)| *l == self).map(|(_, _, s)| *s).unwrap_or(SOURCES[0].2)
    }

    /// Language names are shown in their own language.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::SrLatn | Lang::SrCyrl => "Srpski / Српски",
            Lang::Zh => "中文（简体）",
        }
    }

    /// `setting` = "system" | "en" | "ru" | "sr" | "zh"; `serbian_cyrillic` picks the script.
    pub fn resolve(setting: &str, serbian_cyrillic: bool) -> Lang {
        let code = if setting == "system" || setting.is_empty() {
            sys_locale::get_locale().unwrap_or_else(|| "en".into()).to_lowercase()
        } else {
            setting.to_lowercase()
        };
        if code.starts_with("ru") {
            Lang::Ru
        } else if code.starts_with("sr") || code.starts_with("sh") {
            if serbian_cyrillic {
                Lang::SrCyrl
            } else {
                Lang::SrLatn
            }
        } else if code.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }
}

pub struct I18n {
    pub lang: Lang,
    bundle: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

fn bundle(lang: Lang) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = lang.code().parse().unwrap_or_default();
    let mut b = FluentBundle::new(vec![id]);
    // egui would render Unicode isolation marks as boxes
    b.set_use_isolating(false);
    let res = FluentResource::try_new(lang.source().to_string()).unwrap_or_else(|(res, errs)| {
        tracing::warn!("{} ftl errors: {errs:?}", lang.code());
        res
    });
    let _ = b.add_resource(res);
    b
}

impl I18n {
    pub fn new(lang: Lang) -> I18n {
        I18n { lang, bundle: bundle(lang), fallback: bundle(Lang::En) }
    }

    fn fmt(&self, key: &str, args: Option<&FluentArgs>) -> String {
        for b in [&self.bundle, &self.fallback] {
            if let Some(p) = b.get_message(key).and_then(|m| m.value()) {
                let mut errs = vec![];
                return b.format_pattern(p, args, &mut errs).into_owned();
            }
        }
        key.to_string()
    }

    pub fn t(&self, key: &str) -> String {
        self.fmt(key, None)
    }

    pub fn ta(&self, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
        let mut a = FluentArgs::new();
        for (k, v) in args {
            a.set(*k, v.clone());
        }
        self.fmt(key, Some(&a))
    }

    pub fn tn(&self, key: &str, n: i64) -> String {
        self.ta(key, &[("n", n.into())])
    }

    fn list(&self, key: &str) -> Vec<String> {
        let v = self.t(key);
        v.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty() && s != "-").collect()
    }

    /// Quick-add keywords of the current language, with English always accepted too.
    pub fn keywords(&self) -> Keywords {
        let own = Keywords {
            today: self.list("kw-today"),
            tomorrow: self.list("kw-tomorrow"),
            in_words: self.list("kw-in"),
            after_words: self.list("kw-after"),
            minutes: self.list("kw-minutes"),
            hours: self.list("kw-hours"),
            days: self.list("kw-days"),
        };
        own.merged(&Keywords::english())
    }
}

/// Message keys defined in an .ftl source (top-level `key = ...` lines).
pub fn keys_of(src: &str) -> BTreeSet<String> {
    src.lines()
        .filter_map(|l| {
            let (k, _) = l.split_once(" = ")?;
            (!k.starts_with(' ') && !k.starts_with('#') && !k.is_empty()).then(|| k.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;
    use tasker_core::time::{from_local, to_local};

    #[test]
    fn every_language_has_exactly_the_english_keys_and_parses_cleanly() {
        let en = keys_of(SOURCES[0].2);
        assert!(en.len() > 100, "{}", en.len());
        for (lang, code, src) in SOURCES {
            let keys = keys_of(src);
            let missing: Vec<_> = en.difference(&keys).collect();
            let extra: Vec<_> = keys.difference(&en).collect();
            assert!(missing.is_empty() && extra.is_empty(), "{code}: missing {missing:?}, extra {extra:?}");
            FluentResource::try_new(src.to_string()).unwrap_or_else(|(_, e)| panic!("{code}: {e:?}"));
            let i = I18n::new(lang);
            for k in &en {
                let v = i.ta(
                    k,
                    &[
                        ("n", 2.into()),
                        ("i", 1.into()),
                        ("min", 10.into()),
                        ("unit", "day".into()),
                        ("time", "10:00".into()),
                        ("expr", "x".into()),
                        ("path", "p".into()),
                        ("msg", "m".into()),
                        ("file", "f".into()),
                    ],
                );
                assert!(!v.is_empty() && v != *k, "{code}: {k} did not format");
                assert!(!v.contains('\u{2068}'), "isolation marks must be off");
            }
        }
    }

    #[test]
    fn every_key_used_in_the_code_exists() {
        let en = keys_of(SOURCES[0].2);
        let mut src = String::new();
        for f in ["src/ui.rs", "src/main.rs", "src/notify.rs", "src/platform/mod.rs"] {
            src += &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/").to_string() + f).unwrap_or_default();
        }
        let re_like = |s: &str| -> Vec<String> {
            let mut out = vec![];
            for call in [".t(\"", ".tn(\"", ".ta(\"", "tr(\""] {
                for part in s.split(call).skip(1) {
                    if let Some(end) = part.find('"') {
                        out.push(part[..end].to_string());
                    }
                }
            }
            out
        };
        let used = re_like(&src);
        assert!(used.len() > 50, "found only {} keys", used.len());
        for k in used {
            if !k.contains('{') {
                assert!(en.contains(&k), "key {k} used in code but missing in en.ftl");
            }
        }
    }

    #[test]
    fn plurals_follow_language_rules() {
        let ru = I18n::new(Lang::Ru);
        assert_eq!(ru.tn("overdue-count", 1), "1 просрочена");
        assert_eq!(ru.tn("overdue-count", 3), "3 просрочены");
        assert_eq!(ru.tn("overdue-count", 5), "5 просрочено");
        assert_eq!(ru.tn("overdue-count", 21), "21 просрочена");
        let sr = I18n::new(Lang::SrLatn);
        assert_eq!(sr.ta("repeat-unit", &[("unit", "week".into()), ("n", 2.into())]), "nedelje");
        assert_eq!(sr.ta("repeat-unit", &[("unit", "week".into()), ("n", 5.into())]), "nedelja");
        let cy = I18n::new(Lang::SrCyrl);
        assert_eq!(cy.t("view-today"), "Данас");
        assert_eq!(I18n::new(Lang::En).tn("settings-imported", 1), "Imported 1 task.");
    }

    #[test]
    fn quick_add_keywords_work_in_all_languages() {
        use chrono_tz::Europe::Belgrade;
        let now = from_local(NaiveDateTime::parse_from_str("2026-11-27 12:00", "%Y-%m-%d %H:%M").unwrap(), &Belgrade);
        let cases = [
            (Lang::En, "x @tomorrow 18:30", "x @in 2h"),
            (Lang::Ru, "x @завтра 18:30", "x @через 2 часа"),
            (Lang::SrLatn, "x @sutra 18:30", "x @za 2 sata"),
            (Lang::SrCyrl, "x @сутра 18:30", "x @за 2 сата"),
            (Lang::Zh, "x @明天 18:30", "x @2小时后"),
        ];
        for (lang, tomorrow, in2h) in cases {
            let kw = I18n::new(lang).keywords();
            let a = tasker_core::parse::parse(tomorrow, &kw, now, &Belgrade).unwrap();
            assert_eq!(to_local(a.due_at.unwrap(), &Belgrade).format("%d %H:%M").to_string(), "28 18:30", "{lang:?}");
            let b = tasker_core::parse::parse(in2h, &kw, now, &Belgrade).unwrap();
            assert_eq!(b.due_at.unwrap() - now, 7200, "{lang:?}");
            // today + N minutes / days are mandatory too
            for expr in ["x @15 min", "x @in 3 days", "x @today 23:00"] {
                assert!(tasker_core::parse::parse(expr, &kw, now, &Belgrade).unwrap().due_at.is_some(), "{lang:?} {expr}");
            }
        }
    }
}
