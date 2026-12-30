//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/dithpaper.ico")
        // Without the manifest Windows refuses the window behind the icons: children with layers need one that names Windows 10.
        .set_manifest_file("res/dithpaper.manifest")
        .set("ProductName", "Dithpaper")
        .set("FileDescription", "Dithpaper")
        .set("CompanyName", "Dithpaper contributors")
        .set("OriginalFilename", "dithpaper.exe")
        .set("InternalName", "dithpaper")
        .set("LegalCopyright", "Dithpaper contributors, GPL-3.0");
    r.compile().expect("the resource compiler of the Windows SDK");
}
