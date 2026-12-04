// build.rs serves to generate Rust code from components like .slint.
fn main() {
    slint_build::compile("src/ui/main.slint").unwrap();
}