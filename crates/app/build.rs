//! Gives the program its icon and the details that Task Manager and File Explorer show.
fn main() {
    println!("cargo:rerun-if-changed=../../product.toml");
    println!("cargo:rerun-if-changed=../../tools/setup/app.ico");
    // Only the file's name goes into the program, not the folder it was built in.
    println!("cargo:rustc-link-arg-bins=/PDBALTPATH:%_PDB%");
    let product: toml::Table = std::fs::read_to_string("../../product.toml").expect("read product.toml").parse().expect("product.toml is not valid");
    let name = product["name"].as_str().expect("name");
    let author = product["author"].as_str().unwrap_or_default();
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../tools/setup/app.ico").set("ProductName", name).set("FileDescription", name).set("InternalName", "shell-layer").set("OriginalFilename", "shell-layer.exe");
    if !author.is_empty() { r.set("CompanyName", author); }
    r.set("LegalCopyright", "Free and open source, under the GNU GPL, version 3");
    // The heap that Windows' own apps use. It needs about a fifth less memory here, and drawing takes as long as before.
    r.set_manifest(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings><heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType></windowsSettings>
  </application>
</assembly>"#);
    r.compile().expect("add the icon. This needs rc.exe from the Windows SDK");
}
