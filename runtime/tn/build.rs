fn main() {
    let policy = "../tn-app/linux/policy.c";
    println!("cargo:rerun-if-changed={policy}");
    cc::Build::new()
        .define("TN_CLI", None)
        .file(policy)
        .compile("tn_get_policy");
    println!("cargo:rustc-link-lib=seccomp");
}
