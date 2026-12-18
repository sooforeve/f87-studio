fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/appico.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/appico.ico");
    res.set("ProductName", "F87 Studio");
    res.set("FileDescription", "AULA F87 PRO Control Center");
    res.set("CompanyName", "F87 Studio");
    res.set("FileVersion", "1.0.0");
    res.set("ProductVersion", "1.0.0");
    if let Err(e) = res.compile() {
        eprintln!("cargo:warning=Windows resource compilation failed: {e}");
    }
}
