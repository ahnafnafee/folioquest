fn main() {
    println!("cargo:rerun-if-changed=assets/folioquest.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/folioquest.ico")
            .set("ProductName", "FolioQuest")
            .set("FileDescription", "FolioQuest")
            .compile()
            .expect("Compile Windows icon");
    }
}
