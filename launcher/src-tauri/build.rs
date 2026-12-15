fn main() {
    println!("cargo:rerun-if-changed=icons/void-3.3.7.ico");
    println!("cargo:rerun-if-changed=icons/void-window.rgba");
    println!("cargo:rerun-if-changed=../public/void-3.3.7.png");
    let attrs = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().window_icon_path("icons/void-3.3.7.ico"),
    );
    tauri_build::try_build(attrs).expect("VOID launcher resource build failed");
}
