fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("assets/icon.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        r.set("ProductName", "Tänzelplayer");
        r.set("FileDescription", "Tänzelplayer");
        if let Err(e) = r.compile() {
            println!("cargo:warning=Icon nicht eingebettet: {e}");
        }
    }
}
