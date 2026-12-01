// On Windows the program gets the Hearth icon (taskbar, shortcuts, the installer), the same way the earlier app had it.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../tauri/icons/icon.ico");
        res.set("ProductName", "Hearth");
        res.set("FileDescription", "Hearth");
        if let Err(e) = res.compile() { println!("cargo:warning=could not add the icon: {e}"); }
    }
}
