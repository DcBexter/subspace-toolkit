fn main() {
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    // The icon Explorer and shortcuts show for the EXE.
    winresource::WindowsResource::new()
        .set_icon("packaging/icon.ico")
        .compile()
        .expect("embed the application icon");
}
