// Embeds the app icon and version info into the Windows exe (Explorer, Start menu, Apps list).
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico")
        .set("ProductName", "Yet Another Widget by Tufancan")
        .set("FileDescription", "Yet Another Widget by Tufancan")
        .set("CompanyName", "Tufancan")
        .set("LegalCopyright", "MIT License");
    if let Err(e) = res.compile() {
        println!("cargo:warning=icon/version resource not embedded: {e}");
    }
}
