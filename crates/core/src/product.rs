//! What product.toml says. Empty values are things only the maintainer can fill in.

pub const NAME: &str = env!("PRODUCT_NAME");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the source code is.
pub const SOURCE: &str = env!("PRODUCT_SOURCE");
/// The forms on GitHub for what doesn't work, and for something new.
pub const PROBLEM: &str = "problem.yml";
pub const IDEA: &str = "idea.yml";
const SUPPORT: &str = env!("PRODUCT_SUPPORT");

/// A page about the app, such as HELP.md. It is kept with the source code.
pub fn page(name: &str) -> String { format!("{SOURCE}/blob/main/{name}") }
/// Where new versions are.
pub fn releases() -> String { format!("{SOURCE}/releases/latest") }
/// The form for a new issue, by its file in .github/ISSUE_TEMPLATE.
pub fn form(name: &str) -> String { format!("{SOURCE}/issues/new?template={name}") }
pub fn support() -> Option<&'static str> { (!SUPPORT.is_empty()).then_some(SUPPORT) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_are_usable() {
        assert!(!NAME.is_empty() && !SOURCE.ends_with('/'));
        assert!(SOURCE.starts_with("https://"));
        assert!(support().is_none_or(|s| s.contains('@')));
    }
    #[test]
    fn the_forms_exist() {
        for name in [PROBLEM, IDEA] {
            assert!(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.github/ISSUE_TEMPLATE")).join(name).is_file(), "{name}");
            assert!(form(name).ends_with(&format!("/issues/new?template={name}")));
        }
    }
}
