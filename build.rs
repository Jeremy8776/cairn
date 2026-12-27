//! Puts the icon and version details into the program.

fn main() {
    println!("cargo:rerun-if-changed=assets/cairn.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/cairn.ico").set("FileDescription", "Cairn").set("ProductName", "Cairn");
    r.compile().expect("the icon could not be added; this needs the Windows SDK");
}
