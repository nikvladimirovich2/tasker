fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icons/tasker.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/icons/tasker.ico");
        res.set("ProductName", "Tasker");
        res.set("FileDescription", "Tasker - personal task manager");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
