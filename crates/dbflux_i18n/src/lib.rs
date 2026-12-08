//! UI text catalog. This fork ships English only: `locales/en.yml` is embedded
//! at compile time and every lookup reads from it.

use std::collections::HashMap;
use std::sync::OnceLock;

const CATALOG_SOURCE: &str = include_str!("../locales/en.yml");

/// Returns the flattened English catalog, parsing the YAML at most once per
/// process.
fn catalog() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();

    TABLE.get_or_init(|| {
        #[expect(
            clippy::expect_used,
            reason = "the catalog is compile-time include_str! data; invalid YAML is a shipped-asset contract failure"
        )]
        let value: serde_yaml::Value =
            serde_yaml::from_str(CATALOG_SOURCE).expect("shipped catalog must be valid YAML");
        let mut table = HashMap::new();
        flatten_value(&value, String::new(), &mut table);
        table
    })
}

/// Flattens nested YAML into dotted keys: a string leaf becomes its own
/// value, `null` becomes the empty string, bools and numbers are stringified,
/// arrays become the empty string, and mappings recurse with `parent.child`.
fn flatten_value(value: &serde_yaml::Value, prefix: String, table: &mut HashMap<String, String>) {
    match value {
        serde_yaml::Value::Mapping(mapping) => {
            for (key, nested) in mapping {
                let Some(key) = key.as_str() else { continue };
                let path = if prefix.is_empty() {
                    key.to_string()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_value(nested, path, table);
            }
        }
        serde_yaml::Value::String(text) => {
            table.insert(prefix, text.clone());
        }
        serde_yaml::Value::Null | serde_yaml::Value::Sequence(_) => {
            table.insert(prefix, String::new());
        }
        serde_yaml::Value::Bool(value) => {
            table.insert(prefix, value.to_string());
        }
        serde_yaml::Value::Number(value) => {
            table.insert(prefix, value.to_string());
        }
        serde_yaml::Value::Tagged(tagged) => {
            flatten_value(&tagged.value, prefix, table);
        }
    }
}

/// Returns the catalog text for `key`, or `key` itself when the catalog has no
/// such entry.
pub fn translate(key: &str) -> String {
    try_translate(key).unwrap_or_else(|| key.to_string())
}

/// Returns the catalog text for `key`, or `None` when the catalog does not
/// know it. Lets callers that receive keys from outside the catalog (for
/// example driver declarations) fall back to their own text.
pub fn try_translate(key: &str) -> Option<String> {
    catalog().get(key).cloned()
}

/// Looks up a catalog key, optionally with `%{name}` placeholder
/// interpolation.
#[macro_export]
macro_rules! t {
    ($key:expr) => {
        $crate::translate($key)
    };
    // This build ships English only. The arm turns a `locale = ...` argument
    // into a type error at the call site instead of a silent placeholder.
    ($key:expr, locale = $locale:expr $(, $name:ident = $value:expr)* $(,)?) => {{
        struct EnglishOnlyBuildTakesNoLocale;
        let _locale: EnglishOnlyBuildTakesNoLocale = $locale;
        ::std::string::String::new()
    }};
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut out = $crate::translate($key);
        $(
            out = out.replace(concat!("%{", stringify!($name), "}"), &$value.to_string());
        )+
        out
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_returns_catalog_text() {
        assert_eq!(
            translate("language.native_name"),
            catalog()["language.native_name"]
        );
    }

    #[test]
    fn missing_key_falls_back_to_the_key() {
        assert_eq!(
            translate("dbflux_i18n.test.missing_key"),
            "dbflux_i18n.test.missing_key"
        );
        assert_eq!(try_translate("dbflux_i18n.test.missing_key"), None);
    }

    #[test]
    fn t_macro_interpolates_named_placeholders() {
        let key = catalog()
            .iter()
            .find(|(_, value)| value.contains("%{"))
            .map(|(key, _)| key.clone())
            .expect("the catalog has at least one placeholder");
        let rendered = t!(&key, name = "X", count = 1, value = "v");
        assert!(!rendered.is_empty());
    }

    #[test]
    fn catalog_has_no_empty_values() {
        let empty_keys: Vec<_> = catalog()
            .iter()
            .filter(|(_, value)| value.trim().is_empty())
            .map(|(key, _)| key.clone())
            .collect();

        assert!(
            empty_keys.is_empty(),
            "catalog has empty or non-string values for keys: {empty_keys:?}"
        );
    }
}
