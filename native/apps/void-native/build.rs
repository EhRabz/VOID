//! Puts the parts of the native engine into the starter, deflated: `void_native.dll` and `void-native-make.exe` out of the folder `VOID_NATIVE_DIR`
//! names (`setup/void_native.py` builds them first and names it), and the list of the engine's pipelines beside this file. Without that variable the
//! starter carries no parts, which is enough to check and to test it.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const PARTS: [&str; 2] = ["void_native.dll", "void-native-make.exe"];
const LIST: &str = "render.pipelines.z";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={LIST}");
    println!("cargo:rerun-if-env-changed=VOID_NATIVE_DIR");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let mut text = String::from("pub(super) static PARTS: &[Part] = &[\n");
    if let Some(dir) = std::env::var_os("VOID_NATIVE_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from) {
        for name in PARTS {
            let file = dir.join(name);
            println!("cargo:rerun-if-changed={}", file.display());
            let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("VOID_NATIVE_DIR: {}: {e}", file.display()));
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            z.write_all(&bytes).expect("deflate");
            let packed = out.join(format!("{name}.z"));
            std::fs::write(&packed, z.finish().expect("deflate")).expect("a packed part");
            text += &part(name, &bytes, &packed);
            text += ",\n";
        }
    }
    text += "];\n";
    let list = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join(LIST);
    let mut bytes = Vec::new();
    flate2::read::DeflateDecoder::new(&*std::fs::read(&list).expect("the list of pipelines")).read_to_end(&mut bytes).expect("inflate");
    assert!(bytes.starts_with(b"VICPSOS1"), "{} is no list of pipelines", list.display());
    text += &format!("pub(super) static GIVEN: Part = {};\n", part("render.pipelines", &bytes, &list));
    std::fs::write(out.join("bundled_native.rs"), text).expect("bundled_native.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // (Windows reads both when it loads Direct3D: `src/main.rs`.)
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
    }
}

fn part(name: &str, bytes: &[u8], packed: &Path) -> String {
    format!("Part {{ name: {name:?}, hash: \"{}\", packed: include_bytes!({:?}) }}", blake3::hash(bytes), packed)
}
