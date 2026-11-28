fn main() {
    println!("cargo:rustc-link-arg-cdylib=/DELAYLOAD:sixmoon-probe-delayed.dll");
    println!("cargo:rustc-link-lib=delayimp");
}
