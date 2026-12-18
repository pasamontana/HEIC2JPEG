fn main() {
    println!("cargo:rustc-link-lib=advapi32");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        vcpkg::Config::new().find_package("libheif").expect("Install libheif using vcpkg x64-windows-static");
    } else { println!("cargo:rustc-link-lib=heif"); }
}
