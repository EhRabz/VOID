fn main() {
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-changed=../src");
    println!("cargo:rerun-if-changed=../public");
    println!("cargo:rerun-if-changed=icons/void.ico");
    println!("cargo:rerun-if-changed=icons/void-window.rgba");
    println!("cargo:rerun-if-changed=../public/void.png");
    let attrs = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().window_icon_path("icons/void.ico"),
    );
    tauri_build::try_build(attrs).expect("VOID launcher resource build failed");
}
