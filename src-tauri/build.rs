fn main() {
    let attributes = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    tauri_build::try_build(attributes).expect("Tauri build setup");
    // Tauri's default resource target is binaries only. Unit-test executables
    // also link native dialogs and require Common Controls v6 at process startup.
    println!("cargo:rerun-if-changed=windows.rc");
    println!("cargo:rerun-if-changed=windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for_everything("windows.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Windows manifest");
    }
}
