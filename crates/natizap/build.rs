//! On Windows, embeds the app icon in the executable as resource 1,
//! where GPUI looks for the window icon: without it the taskbar and
//! Alt-Tab show a generic placeholder. The same resource file carries
//! the version information Explorer shows in the file's properties,
//! named YAYAChats like the installed executable. Other systems carry
//! their icon in their packages and need nothing here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=natizap.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows/yayachats.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = format!(
            "YAYACHATS_VERSION={},{},{},0",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH")
        );
        let version_string = format!("YAYACHATS_VERSION_STRING=\"{}\"", env!("CARGO_PKG_VERSION"));
        embed_resource::compile("natizap.rc", &[version.as_str(), version_string.as_str()])
            .manifest_required()
            .expect("the icon resource compiles");
    }
}
