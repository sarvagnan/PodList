fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo:rerun-if-changed=packaging/windows/PodList.rc");
    println!("cargo:rerun-if-changed=packaging/windows/PodList.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for(
            "packaging/windows/PodList.rc",
            ["podlist"],
            embed_resource::ParamsIncludeDirs(["packaging/windows"]),
        )
        .manifest_required()?;
    }
    Ok(())
}
