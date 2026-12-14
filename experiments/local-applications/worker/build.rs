fn main() {
    #[cfg(feature = "restricted")]
    {
        println!("cargo:rerun-if-changed=policy.c");
        cc::Build::new()
            .file("policy.c")
            .compile("tn_worker_policy");
        println!("cargo:rustc-link-lib=seccomp");
    }
}
