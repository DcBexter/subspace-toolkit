fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // The icon Explorer and shortcuts show for the EXE.
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .compile()
        .expect("embed the application icon");
}
