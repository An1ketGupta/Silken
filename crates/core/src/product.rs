//! What product.toml says. Empty values are things only the seller can fill in.

pub const NAME: &str = env!("PRODUCT_NAME");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PRICE: &str = env!("PRODUCT_PRICE");
const SITE: &str = env!("PRODUCT_SITE");
const SUPPORT: &str = env!("PRODUCT_SUPPORT");

/// Where licences are sold and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shop {
    /// The start of the licence addresses, without a slash at the end.
    pub server: String,
    pub business: String,
    pub product: String,
}

/// None until there is something to buy. The trial then never ends, because nobody could buy a licence.
pub fn shop() -> Option<Shop> { shop_from(SITE, env!("PRODUCT_SHOP_BUSINESS"), env!("PRODUCT_SHOP_PRODUCT"), env!("PRODUCT_SHOP_MODE")) }

fn shop_from(site: &str, business: &str, product: &str, mode: &str) -> Option<Shop> {
    let server = match mode { "live" => "https://live.dodopayments.com", "test" => "https://test.dodopayments.com", _ => return None };
    // Without a website, the Buy button would lead nowhere.
    let ready = ![site, business, product].iter().any(|s| s.is_empty());
    ready.then(|| Shop { server: server.into(), business: business.into(), product: product.into() })
}

/// A page of the website, if there is one.
pub fn page(name: &str) -> Option<String> { (!SITE.is_empty()).then(|| format!("{SITE}/{name}")) }
pub fn support() -> Option<&'static str> { (!SUPPORT.is_empty()).then_some(SUPPORT) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_is_sold_until_everything_is_known() {
        for (a, b, c, d) in [("", "b", "p", "live"), ("s", "", "p", "live"), ("s", "b", "", "live"), ("s", "b", "p", "soon")] { assert_eq!(shop_from(a, b, c, d), None) }
        assert_eq!(shop_from("s", "b", "p", "live").unwrap().server, "https://live.dodopayments.com");
        assert_eq!(shop_from("s", "b", "p", "test").unwrap().server, "https://test.dodopayments.com");
    }
    #[test]
    fn addresses_are_usable() {
        assert!(!NAME.is_empty() && !PRICE.is_empty() && !SITE.ends_with('/'));
        assert!(SITE.is_empty() || SITE.starts_with("https://"));
        assert!(support().is_none_or(|s| s.contains('@')));
    }
}
