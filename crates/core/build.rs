//! Passes product.toml on to `product.rs`, so the app and its setup can't disagree.
fn main() {
    let file = "../../product.toml";
    println!("cargo:rerun-if-changed={file}");
    let all: toml::Table = std::fs::read_to_string(file).expect("read product.toml").parse().expect("product.toml is not valid");
    for key in ["name", "source", "support"] {
        let value = all.get(key).and_then(|v| v.as_str()).unwrap_or_else(|| panic!("product.toml needs `{key}`"));
        println!("cargo:rustc-env=PRODUCT_{}={value}", key.to_uppercase());
    }
}
