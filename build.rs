fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app_icon.ico");
        res.set("ProductName", "Reviva NexGen AtmosPlayer");
        res.set("FileDescription", "Reviva NexGen AtmosPlayer v1.0.1");
        res.set("ProductVersion", "1.0.0");
        res.set("FileVersion", "1.0.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon resource: {e}");
        }
    }
}
