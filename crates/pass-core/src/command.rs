//! The one place a child process is started.
//!
//! Spec 0001: no `Command` is constructed anywhere else in the workspace,
//! including in `pass-gui`. Everything the app does to a store eventually
//! becomes a call through here, so the promises about output, exit codes, and
//! plaintext never reaching disk have a single owner.
//!
//! This is the scaffold's version of that layer: it can find a bundled
//! executable, start it, feed it bytes, read both its output streams, honour a
//! deadline, and stop when the app is closing. Feature 4 fills in the rest (the
//! passphrase prompt, the tool specific error mapping); feature 2 replaces the
//! probe payload with the real runtime.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::error::CoreError;
use crate::secret::SecretBytes;

/// Where the bundled runtime lives, and how a tool name becomes a path to an
/// executable inside it.
///
/// Feature 2 decides the layout's contents. All this scaffold fixes is the
/// anchor: the runtime sits beside the application executable, and an advanced
/// user can point somewhere else with `PASS_GUI_RUNTIME`.
#[derive(Debug, Clone)]
pub struct RuntimeLayout {
    root: PathBuf,
}

/// The environment variable that moves the runtime somewhere else.
pub const RUNTIME_ROOT_ENV: &str = "PASS_GUI_RUNTIME";

impl RuntimeLayout {
    /// Find the runtime: the `PASS_GUI_RUNTIME` override if set, otherwise the
    /// directory holding this application's own executable.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::RuntimeUnlocatable`] when the operating system will
    /// not say where this executable is, which leaves nothing to anchor to.
    pub fn discover() -> Result<Self, CoreError> {
        if let Some(root) = std::env::var_os(RUNTIME_ROOT_ENV).filter(|value| !value.is_empty()) {
            return Ok(Self {
                root: PathBuf::from(root),
            });
        }
        let exe = std::env::current_exe().map_err(CoreError::RuntimeUnlocatable)?;
        let root = exe
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Ok(Self { root })
    }

    /// Point at a specific directory. Used by tests against throwaway layouts.
    #[must_use]
    pub fn rooted_at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The directory the runtime is resolved against.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path a tool name resolves to, with the platform's executable
    /// extension applied.
    #[must_use]
    pub fn tool_path(&self, tool: &str) -> PathBuf {
        let mut name = OsString::from(tool);
        if cfg!(windows) {
            name.push(".exe");
        }
        self.root.join(name)
    }
}

/// One invocation of one bundled tool.
#[derive(Debug)]
pub struct ToolRun {
    tool: String,
    args: Vec<OsString>,
    stdin: Option<SecretBytes>,
    timeout: Duration,
}

/// How long a tool gets before it is stopped, unless the caller says otherwise.
pub const DEFAULT_TOOL_TIMEOUT: Duration = Duration::from_secs(30);

impl ToolRun {
    /// Start describing a call to `tool`, resolved inside the runtime layout.
    #[must_use]
    pub fn new(tool: impl Into<String>) -> Self {
        Self {
            tool: tool.into(),
            args: Vec::new(),
            stdin: None,
            timeout: DEFAULT_TOOL_TIMEOUT,
        }
    }

    /// Add one argument.
    #[must_use]
    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> Self {
        self.args.push(arg.as_ref().to_os_string());
        self
    }

    /// Bytes to feed the tool on standard input. Secret by type, because a
    /// passphrase and an entry body both arrive this way.
    #[must_use]
    pub fn stdin(mut self, payload: SecretBytes) -> Self {
        self.stdin = Some(payload);
        self
    }

    /// Override the deadline for this call.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The tool being called.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }
}

/// What a tool produced.
///
/// `stdout` is secret by default because that is where a decrypted entry comes
/// out. `stderr` is not: it carries diagnostics the app has to show a person,
/// and the tools are driven so that plaintext never goes there.
#[derive(Debug)]
pub struct ToolOutput {
    /// Exit code, or -1 when a signal ended the process.
    pub code: i32,
    /// Everything the tool wrote to standard output, as bytes.
    pub stdout: SecretBytes,
    /// Everything the tool wrote to standard error, as bytes.
    pub stderr: Vec<u8>,
}

impl ToolOutput {
    /// Whether the tool reported success.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.code == 0
    }
}

/// Starts bundled tools and collects what they say.
#[derive(Debug, Clone)]
pub struct CommandLayer {
    layout: RuntimeLayout,
    cancel: CancellationToken,
}

impl CommandLayer {
    /// Build a layer over a runtime layout, cancelled by `cancel` when the app
    /// closes.
    #[must_use]
    pub fn new(layout: RuntimeLayout, cancel: CancellationToken) -> Self {
        Self { layout, cancel }
    }

    /// The layout tools are resolved against.
    #[must_use]
    pub fn layout(&self) -> &RuntimeLayout {
        &self.layout
    }

    /// Run a tool to completion and return its output.
    ///
    /// Bytes in and bytes out: nothing here decodes text. Deciding what an
    /// entry body's bytes mean belongs to feature 5, and it cannot keep its byte
    /// for byte promise if this layer has already been through a `String` on a
    /// machine whose console code page is not UTF-8.
    ///
    /// # Errors
    ///
    /// - [`CoreError::RuntimeMissing`] when the tool is not in the layout.
    /// - [`CoreError::ToolStartFailed`] when the operating system refuses to
    ///   start it.
    /// - [`CoreError::ToolIoFailed`] when a pipe breaks mid run.
    /// - [`CoreError::ToolTimedOut`] when it overruns its deadline; the child is
    ///   killed rather than left behind.
    /// - [`CoreError::CoreStopped`] when the app closed while it was running.
    pub async fn run(&self, run: ToolRun) -> Result<ToolOutput, CoreError> {
        let executable = self.layout.tool_path(&run.tool);
        if !executable.is_file() {
            return Err(CoreError::RuntimeMissing { path: executable });
        }

        let mut command = tokio::process::Command::new(&executable);
        command
            .args(&run.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // So a child is never left running behind a timeout or a closing
            // window: dropping the future kills the process.
            .kill_on_drop(true);
        self.apply_environment(&mut command);

        tracing::debug!(tool = %run.tool, path = %executable.display(), "starting bundled tool");

        let mut child = command
            .spawn()
            .map_err(|source| CoreError::ToolStartFailed {
                tool: run.tool.clone(),
                source,
            })?;

        let stdin_pipe = child.stdin.take();
        let payload = run.stdin;
        let feed = async move {
            let Some(mut pipe) = stdin_pipe else {
                return Ok(());
            };
            if let Some(payload) = payload {
                pipe.write_all(payload.expose()).await?;
            }
            // Closing the pipe is what tells the tool the input ended; without
            // it a tool that reads to end of file waits until the deadline.
            pipe.shutdown().await
        };

        let both = async move {
            let (_, output) = tokio::try_join!(feed, child.wait_with_output())?;
            Ok::<_, std::io::Error>(output)
        };

        let output = tokio::select! {
            biased;
            () = self.cancel.cancelled() => return Err(CoreError::CoreStopped),
            finished = tokio::time::timeout(run.timeout, both) => match finished {
                Ok(Ok(output)) => output,
                Ok(Err(source)) => {
                    return Err(CoreError::ToolIoFailed { tool: run.tool.clone(), source });
                }
                Err(_elapsed) => {
                    return Err(CoreError::ToolTimedOut { tool: run.tool.clone(), timeout: run.timeout });
                }
            },
        };

        let code = output.status.code().unwrap_or(-1);
        tracing::debug!(
            tool = %run.tool,
            code,
            stdout_bytes = output.stdout.len(),
            stderr_bytes = output.stderr.len(),
            "bundled tool finished"
        );

        Ok(ToolOutput {
            code,
            stdout: SecretBytes::new(output.stdout),
            stderr: output.stderr,
        })
    }

    /// Give every tool the same, deliberately small environment.
    ///
    /// Cleared rather than inherited, so a store operation behaves the same on a
    /// machine with a customised shell as on a clean one, and so nothing the
    /// user exported reaches a bundled tool by accident. A UTF-8 locale is
    /// forced because a Windows console code page otherwise decides what an
    /// entry's bytes look like.
    fn apply_environment(&self, command: &mut tokio::process::Command) {
        command.env_clear();
        command.env("LC_ALL", "C.UTF-8");
        command.env("LANG", "C.UTF-8");
        // Pointed at the bundle and nowhere else, so the bundled tools find
        // each other rather than something that happened to be installed on the
        // machine. Left empty of system directories on purpose: with no PATH at
        // all, a child would fall back to the platform default, which is the
        // system path this app promises not to use.
        command.env("PATH", self.layout.root());

        // Windows loads system libraries relative to SystemRoot; without it
        // even a plain executable can fail to start.
        #[cfg(windows)]
        if let Some(system_root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", system_root);
        }
    }
}
