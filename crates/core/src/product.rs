//! What product.toml says. Empty values are things only the maintainer can fill in.

pub const NAME: &str = env!("PRODUCT_NAME");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the source code is.
pub const SOURCE: &str = env!("PRODUCT_SOURCE");
const SITE: &str = env!("PRODUCT_SITE");
const SUPPORT: &str = env!("PRODUCT_SUPPORT");

/// A page of the website, if there is one.
pub fn page(name: &str) -> Option<String> { (!SITE.is_empty()).then(|| format!("{SITE}/{name}")) }
pub fn support() -> Option<&'static str> { (!SUPPORT.is_empty()).then_some(SUPPORT) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_are_usable() {
        assert!(!NAME.is_empty() && !SITE.ends_with('/') && !SOURCE.ends_with('/'));
        assert!(SITE.is_empty() || SITE.starts_with("https://"));
        assert!(SOURCE.starts_with("https://"));
        assert!(support().is_none_or(|s| s.contains('@')));
    }
}
