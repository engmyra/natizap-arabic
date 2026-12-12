//! On Windows, embeds the app icon in the executable as resource 1,
//! where GPUI looks for the window icon: without it the taskbar and
//! Alt-Tab show a generic placeholder. Other systems carry their
//! icon in their packages and need nothing here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=natizap.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows/natizap.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("natizap.rc", embed_resource::NONE)
            .manifest_required()
            .expect("the icon resource compiles");
    }
}
