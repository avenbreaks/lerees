use std::collections::BTreeMap;

use regex::Regex;

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct Masker {
    key_patterns: Vec<Regex>,
}

impl Masker {
    pub fn from_patterns(patterns: &[String]) -> Result<Self, AppError> {
        let mut key_patterns = Vec::with_capacity(patterns.len());

        for pattern in patterns {
            let regex = Regex::new(pattern).map_err(|e| {
                AppError::bad_request(
                    "E_ENV_MASK_REGEX",
                    format!("invalid env mask regex {pattern}: {e}"),
                )
            })?;
            key_patterns.push(regex);
        }

        Ok(Self { key_patterns })
    }

    pub fn should_mask_key(&self, key: &str) -> bool {
        self.key_patterns.iter().any(|re| re.is_match(key))
    }

    pub fn mask_value(&self, value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }

        let visible = value.chars().take(2).collect::<String>();
        format!("{visible}***")
    }

    pub fn redact_with_secret_values(&self, text: &str, secret_values: &[String]) -> String {
        let mut output = text.to_string();
        for secret in secret_values {
            if secret.len() < 4 {
                continue;
            }
            output = output.replace(secret, "***");
        }
        output
    }

    pub fn mask_env_map(&self, env_map: BTreeMap<String, String>) -> BTreeMap<String, String> {
        env_map
            .into_iter()
            .map(|(k, v)| {
                if self.should_mask_key(&k) {
                    (k, self.mask_value(&v))
                } else {
                    (k, v)
                }
            })
            .collect()
    }
}

pub fn collect_secret_values(masker: &Masker) -> Vec<String> {
    std::env::vars()
        .filter_map(|(k, v)| {
            if masker.should_mask_key(&k) {
                Some(v)
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{collect_secret_values, Masker};

    #[test]
    fn should_mask_matching_keys() {
        let masker =
            Masker::from_patterns(&[".*_TOKEN.*".to_string(), "PASSWORD".to_string()]).unwrap();
        assert!(masker.should_mask_key("ACCESS_TOKEN"));
        assert!(masker.should_mask_key("PASSWORD"));
        assert!(!masker.should_mask_key("PORT"));
    }

    #[test]
    fn masks_env_values() {
        let masker = Masker::from_patterns(&["SECRET".to_string()]).unwrap();
        let mut m = BTreeMap::new();
        m.insert("MY_SECRET".to_string(), "abcdef".to_string());
        m.insert("PORT".to_string(), "3000".to_string());

        let masked = masker.mask_env_map(m);
        assert_eq!(masked.get("MY_SECRET").unwrap(), "ab***");
        assert_eq!(masked.get("PORT").unwrap(), "3000");
    }

    #[test]
    fn redacts_known_secret_values() {
        let masker = Masker::from_patterns(&["TOKEN".to_string()]).unwrap();
        let redacted = masker.redact_with_secret_values(
            "TOKEN=supersecret and supersecret appears twice: supersecret",
            &["supersecret".to_string()],
        );
        assert!(!redacted.contains("supersecret"));
    }

    #[test]
    fn collect_secret_values_smoke() {
        let masker = Masker::from_patterns(&["PATH".to_string()]).unwrap();
        let values = collect_secret_values(&masker);
        assert!(!values.is_empty());
    }
}
