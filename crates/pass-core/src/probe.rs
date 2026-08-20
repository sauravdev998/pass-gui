//! The end to end check the scaffold exists to prove.
//!
//! It starts a bundled helper, feeds it bytes that are not ASCII, reads back
//! both of its output streams and its exit code, and confirms the bytes came
//! home unchanged. That is the whole pipe every later feature runs on: the
//! command layer, the runtime layout, the byte contract, and the thread
//! boundary between the core and the window.
//!
//! Feature 2 replaces the helper with the real bundled runtime and this check
//! becomes `pass version`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::command::{CommandLayer, ToolRun};
use crate::error::CoreError;
use crate::secret::SecretBytes;

/// The helper this check starts.
pub const PROBE_TOOL: &str = "pass-probe";

/// The first line the helper is expected to print.
pub const PROBE_PROTOCOL: &str = "pass-gui-probe 1";

/// The line separating the helper's report from the bytes it echoed back.
pub const PROBE_ECHO_MARKER: &[u8] = b"\n--echo--\n";

/// Deliberately not ASCII, and deliberately not the same in every encoding:
/// accented Latin, a checkmark, CJK, and a raw byte that is not valid UTF-8.
/// If any layer between here and the child process decodes text on the way
/// through, this payload comes back different.
const PROBE_PAYLOAD: &[u8] = b"caf\xc3\xa9 \xe2\x9c\x93 \xe5\xaf\x86\xe7\xa0\x81 \xff\xfe";

/// A check has 10 seconds; it starts a small local process and returns.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// What the check found.
#[derive(Debug)]
pub struct ProbeReport {
    /// The helper that answered.
    pub executable: PathBuf,
    /// Its exit code.
    pub exit_code: i32,
    /// The protocol line it printed.
    pub protocol: String,
    /// The platform it reported running on.
    pub platform: String,
    /// Whether the bytes sent to it came back byte for byte.
    pub echo_matched: bool,
    /// Whether its diagnostics on standard error were captured.
    pub stderr_seen: bool,
    /// How long the whole round trip took.
    pub elapsed: Duration,
}

impl ProbeReport {
    /// Whether everything the check looks for held.
    #[must_use]
    pub fn is_healthy(&self) -> bool {
        self.exit_code == 0
            && self.echo_matched
            && self.stderr_seen
            && self.protocol == PROBE_PROTOCOL
    }
}

/// Run the check against the bundled helper.
///
/// # Errors
///
/// Any [`CoreError`] the command layer can produce: a missing runtime, a helper
/// that will not start, a broken pipe, a deadline, or a closing app.
pub async fn check_runtime(commands: &CommandLayer) -> Result<ProbeReport, CoreError> {
    let started = Instant::now();
    let payload = PROBE_PAYLOAD.to_vec();
    let output = commands
        .run(
            ToolRun::new(PROBE_TOOL)
                .arg("--report")
                .stdin(SecretBytes::new(payload.clone()))
                .timeout(PROBE_TIMEOUT),
        )
        .await?;

    let stdout = output.stdout.expose();
    let (report, echoed) = split_at_marker(stdout);
    let mut protocol = String::new();
    let mut platform = String::new();
    for line in String::from_utf8_lossy(report).lines() {
        match line.split_once('=') {
            Some(("platform", value)) => platform = value.to_owned(),
            Some(_) => {}
            None if protocol.is_empty() => protocol = line.to_owned(),
            None => {}
        }
    }

    Ok(ProbeReport {
        executable: commands.layout().tool_path(PROBE_TOOL),
        exit_code: output.code,
        protocol,
        platform,
        echo_matched: echoed == payload.as_slice(),
        stderr_seen: !output.stderr.is_empty(),
        elapsed: started.elapsed(),
    })
}

/// Split the helper's output into its report and the bytes it echoed back.
fn split_at_marker(stdout: &[u8]) -> (&[u8], &[u8]) {
    stdout
        .windows(PROBE_ECHO_MARKER.len())
        .position(|window| window == PROBE_ECHO_MARKER)
        .map_or((stdout, &[][..]), |at| {
            (&stdout[..at], &stdout[at + PROBE_ECHO_MARKER.len()..])
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_report_from_the_echoed_bytes() {
        let mut stdout = b"pass-gui-probe 1\nplatform=linux".to_vec();
        stdout.extend_from_slice(PROBE_ECHO_MARKER);
        stdout.extend_from_slice(&[0xff, 0x00, b'a']);

        let (report, echoed) = split_at_marker(&stdout);
        assert_eq!(report, b"pass-gui-probe 1\nplatform=linux");
        assert_eq!(echoed, &[0xff, 0x00, b'a']);
    }

    #[test]
    fn treats_output_without_a_marker_as_all_report() {
        let (report, echoed) = split_at_marker(b"nothing here");
        assert_eq!(report, b"nothing here");
        assert!(echoed.is_empty());
    }
}
