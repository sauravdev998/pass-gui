//! Compiles the `.slint` markup into Rust, which is why this build has a code
//! generation step from the first commit (spec 0001).

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Debug info is what lets the tests find an element by its screen reader
    // label instead of by its position on screen. Kept out of release builds:
    // it is only useful to a test, and a password manager should ship the
    // smallest binary it honestly can.
    let debug_build = std::env::var("DEBUG").is_ok_and(|value| value != "false" && value != "0");

    let config = slint_build::CompilerConfiguration::new().with_debug_info(debug_build);
    slint_build::compile_with_config("ui/main.slint", config)?;
    Ok(())
}
