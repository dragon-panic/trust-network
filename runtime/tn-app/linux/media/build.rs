fn main() {
    if cfg!(feature = "display") {
        println!("cargo:rerun-if-changed=display.c");
        cc::Build::new().file("display.c").compile("display");
        println!("cargo:rustc-link-lib=SDL3");
    }
    println!("cargo:rerun-if-changed=../policy.c");
    println!("cargo:rerun-if-changed=codecs.c");
    println!("cargo:rerun-if-changed=photo.c");
    let mut build = cc::Build::new();
    build
        .define("TN_MEDIA", "1")
        .file("../policy.c")
        .file("codecs.c")
        .file("photo.c");
    if cfg!(feature = "compare") {
        build.define("TN_COMPARE", "1");
    }
    build.compile("isolated_codecs");
    if !cfg!(feature = "compare") {
        println!("cargo:rustc-link-lib=dav1d");
    }
    println!("cargo:rustc-link-lib=turbojpeg");
    println!("cargo:rustc-link-lib=png");
    println!("cargo:rustc-link-lib=opus");
    println!("cargo:rustc-link-lib=seccomp");
}
