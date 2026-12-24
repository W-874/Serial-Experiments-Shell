fn main() {
    println!("cargo:rerun-if-changed=src/pam.c");
    let mut build = cc::Build::new();
    if let Ok(lib) = pkg_config::Config::new().cargo_metadata(false).probe("pam") {
        build.includes(lib.include_paths);
        for dir in lib.link_paths {
            println!("cargo:rustc-link-search=native={}", dir.display());
        }
    }
    build.file("src/pam.c").warnings(true).compile("ses_pam");
    println!("cargo:rustc-link-lib=pam");
}
