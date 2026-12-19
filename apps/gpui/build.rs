fn main() {
    if std::env::var_os("CARGO_FEATURE_NATIVE").is_some() {
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let dir = match std::env::var("PODLIST_SWIFT_CONFIG").as_deref() {
            Ok("benchmark") => format!("{root}/target/full/apple/.build/release"),
            Ok("try") => format!("{root}/target/try-swift/release"),
            Ok("debug") => format!("{root}/../apple/.build/debug"),
            _ => format!("{root}/../apple/.build/release"),
        };
        println!("cargo:rerun-if-env-changed=PODLIST_SWIFT_CONFIG");
        println!("cargo:rerun-if-changed={dir}/libPodListGPUI.dylib");
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-arg-bin=podlist=-Wl,-rpath,@executable_path/../Frameworks");
    }
}
