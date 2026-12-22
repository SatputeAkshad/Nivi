//! Gives the program its icon.
fn main() {
    println!("cargo:rerun-if-changed=nivi.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("nivi.ico");
    resource.set("ProductName", "Nivi");
    resource.set("FileDescription", "Nivi");
    resource.compile().expect("the icon");
}
