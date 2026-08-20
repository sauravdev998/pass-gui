//! A stand in for the bundled runtime.
//!
//! The scaffold has to show that the app can start a process it ships, feed it
//! bytes, and read back everything it says, on all three platforms. Feature 2
//! ships the real runtime (a shell, the core tools, git, GPG, and the `pass`
//! script); until it does, this helper plays that part. It has no dependencies
//! and does one thing.
//!
//! It lives in `pass-core` rather than in a crate of its own so that the tests
//! that drive it are guaranteed to have it built, and so the workspace stays
//! the two crates spec 0001 drew.
//!
//! It reads standard input as bytes, prints a short report to standard output
//! followed by a marker and then the exact bytes it was given, and writes one
//! line to standard error so the caller can prove it captured that stream too.

use std::io::{Read, Write};

/// The first line of the report. The caller checks for it, so changing it is a
/// protocol change.
const PROTOCOL: &str = "pass-gui-probe 1";

/// Separates the report from the echoed bytes.
const ECHO_MARKER: &str = "\n--echo--\n";

fn main() -> std::io::Result<()> {
    let mut received = Vec::new();
    std::io::stdin().read_to_end(&mut received)?;

    let mut report = String::new();
    report.push_str(PROTOCOL);
    report.push('\n');
    report.push_str(&format!(
        "platform={}-{}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    report.push_str(&format!("received={}\n", received.len()));
    report.push_str(&format!("args={}", std::env::args().skip(1).count()));
    report.push_str(ECHO_MARKER);

    // Bytes out, exactly as they came in: the caller compares them to what it
    // sent, which is how the byte for byte promise is checked on a platform
    // whose console has its own opinion about encodings.
    let stdout = std::io::stdout();
    let mut stdout = stdout.lock();
    stdout.write_all(report.as_bytes())?;
    stdout.write_all(&received)?;
    stdout.flush()?;

    let mut stderr = std::io::stderr();
    stderr.write_all(b"pass-probe: ready\n")?;
    stderr.flush()?;

    Ok(())
}
