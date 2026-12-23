// Puts the app icon and version details into the Windows exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Fire Maker");
        res.set("FileDescription", "Fire Maker, an add-on maker for Minecraft Bedrock");
        res.set("CompanyName", "Ayub");
        if let Err(e) = res.compile() {
            panic!("Couldn't add the Windows icon: {e}");
        }
    }
}
