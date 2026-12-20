#[cfg(windows)]
fn main() {
    let mut resource = winres::WindowsResource::new();
    resource.set_icon("assets/dayframe.ico");
    resource
        .compile()
        .expect("failed to embed the Dayframe Windows icon");
}

#[cfg(not(windows))]
fn main() {}
