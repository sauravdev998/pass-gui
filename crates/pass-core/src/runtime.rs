//! The bridge between the window and the work.
//!
//! Spec 0001 names this shape once so that twenty features do not each invent
//! their own glue: one typed request enum over a tokio `mpsc` channel, replies
//! on a `oneshot`, and the tokio runtime living on its own thread. Nothing here
//! knows Slint exists. The caller's reply handler is the only place that
//! touches the UI, which is what keeps this crate testable with no display.

use std::sync::mpsc as std_mpsc;
use std::thread;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::command::{CommandLayer, RuntimeLayout};
use crate::error::CoreError;
use crate::probe::{self, ProbeReport};

/// How many requests can be waiting before the sender has to wait.
const REQUEST_QUEUE: usize = 32;

/// Once the queue has drained, this long for work already running to finish
/// before it is cancelled.
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// After cancelling, this long for the cancelled work to unwind.
const SHUTDOWN_HARD_STOP: Duration = Duration::from_secs(2);

/// Something the UI asks the core to do.
///
/// Exhaustive on purpose: adding a variant should stop the UI compiling until
/// it handles the new answer.
#[derive(Debug)]
pub enum Request {
    /// Start the bundled helper and confirm the whole pipe works.
    CheckRuntime,
}

/// What came back.
///
/// Exhaustive on purpose, for the same reason as [`Request`].
#[derive(Debug)]
pub enum Response {
    /// The answer to [`Request::CheckRuntime`].
    CheckRuntime(Result<ProbeReport, CoreError>),
}

/// How shutdown went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownOutcome {
    /// Everything in flight finished and the thread stopped.
    Clean,
    /// Work was still running at the deadline and was cancelled. Bundled tools
    /// are killed rather than orphaned, so nothing is left behind, but an
    /// operation was cut short.
    TimedOut,
}

/// One request and the channel its answer goes back on.
struct Envelope {
    request: Request,
    reply: oneshot::Sender<Response>,
}

/// A running core: a tokio runtime on its own thread, and the way in.
///
/// Dropping this without calling [`Core::shutdown`] closes the request channel
/// and detaches the thread. Prefer `shutdown`, which waits.
#[derive(Debug)]
pub struct Core {
    /// `None` once shutdown has closed the queue.
    requests: Option<mpsc::Sender<Envelope>>,
    handle: tokio::runtime::Handle,
    cancel: CancellationToken,
    outcome: std_mpsc::Receiver<ShutdownOutcome>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Core {
    /// Start the core against the bundled runtime beside this executable.
    ///
    /// # Errors
    ///
    /// [`CoreError::RuntimeUnlocatable`] when this executable's own location
    /// cannot be resolved, or [`CoreError::WorkerStartFailed`] when the tokio
    /// runtime will not start.
    pub fn start() -> Result<Self, CoreError> {
        Self::start_with(RuntimeLayout::discover()?)
    }

    /// Start the core against a specific runtime layout. Tests use this to
    /// point at a throwaway directory.
    ///
    /// # Errors
    ///
    /// [`CoreError::WorkerStartFailed`] when the tokio runtime will not start.
    pub fn start_with(layout: RuntimeLayout) -> Result<Self, CoreError> {
        let (requests, receiver) = mpsc::channel(REQUEST_QUEUE);
        let (ready, started) = std_mpsc::channel();
        let (report_outcome, outcome) = std_mpsc::channel();
        let cancel = CancellationToken::new();
        let worker_cancel = cancel.clone();

        let thread = thread::Builder::new()
            .name("pass-core".to_owned())
            .spawn(move || {
                // Current thread on purpose: this runtime owns exactly one
                // thread (spec 0001). Store operations are child processes, so
                // the concurrency that matters is waiting on pipes, not CPU.
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                if ready.send(Ok(runtime.handle().clone())).is_err() {
                    return;
                }
                let commands = CommandLayer::new(layout, worker_cancel.clone());
                let tracker = TaskTracker::new();
                runtime.block_on(serve(
                    receiver,
                    commands,
                    worker_cancel,
                    tracker,
                    &report_outcome,
                ));
            })
            .map_err(CoreError::WorkerStartFailed)?;

        let handle = match started.recv() {
            Ok(Ok(handle)) => handle,
            Ok(Err(error)) => return Err(CoreError::WorkerStartFailed(error)),
            Err(_) => {
                return Err(CoreError::WorkerStartFailed(std::io::Error::other(
                    "the core thread stopped before it started",
                )));
            }
        };

        Ok(Self {
            requests: Some(requests),
            handle,
            cancel,
            outcome,
            thread: Some(thread),
        })
    }

    /// Send a request and get the channel its answer will arrive on.
    ///
    /// Never blocks the caller: a full queue is reported rather than waited on,
    /// because the caller is usually the UI thread.
    ///
    /// # Errors
    ///
    /// [`CoreError::CoreStopped`] when the core is shutting down or its queue is
    /// full.
    pub fn send(&self, request: Request) -> Result<oneshot::Receiver<Response>, CoreError> {
        let requests = self.requests.as_ref().ok_or(CoreError::CoreStopped)?;
        let (reply, answer) = oneshot::channel();
        requests
            .try_send(Envelope { request, reply })
            .map_err(|_| CoreError::CoreStopped)?;
        Ok(answer)
    }

    /// Send a request and hand the answer to `on_reply` when it arrives.
    ///
    /// `on_reply` runs on the core's thread, never on the caller's. It is the
    /// reply handler spec 0001 talks about: in the UI crate it is the one place
    /// that calls `slint::invoke_from_event_loop`, and it is the only place that
    /// needs to know a window exists.
    ///
    /// # Errors
    ///
    /// [`CoreError::CoreStopped`] when the core is shutting down or its queue is
    /// full.
    pub fn dispatch<F>(&self, request: Request, on_reply: F) -> Result<(), CoreError>
    where
        F: FnOnce(Response) + Send + 'static,
    {
        let answer = self.send(request)?;
        self.handle.spawn(async move {
            match answer.await {
                Ok(response) => on_reply(response),
                // The core stopped before answering. Shutdown already told the
                // user what is happening; a second message would be noise.
                Err(_) => tracing::debug!("a request was dropped during shutdown"),
            }
        });
        Ok(())
    }

    /// Stop taking work, wait for what is running, then stop the thread.
    ///
    /// Closing the window calls this. Work already in flight gets
    /// [`SHUTDOWN_GRACE`] to reach a safe point; past that it is cancelled, and
    /// any bundled tool still running is killed rather than orphaned.
    #[must_use]
    pub fn shutdown(mut self) -> ShutdownOutcome {
        // Closing the queue is what ends the worker loop. Cancellation is the
        // harder stop the worker falls back on when the grace period runs out.
        self.requests = None;

        // A little slack over the worker's own deadline, so the outcome comes
        // from the worker rather than being guessed at from this side.
        let waited = SHUTDOWN_GRACE + SHUTDOWN_HARD_STOP + Duration::from_secs(1);
        let outcome = self.outcome.recv_timeout(waited);
        if outcome.is_err() {
            self.cancel.cancel();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        outcome.unwrap_or(ShutdownOutcome::TimedOut)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // Reached only when shutdown was skipped. Cancel so no bundled tool
        // outlives the process, and do not block a drop on joining.
        self.cancel.cancel();
    }
}

/// The worker loop: take requests until the channel closes, run each one, then
/// wind down.
async fn serve(
    mut requests: mpsc::Receiver<Envelope>,
    commands: CommandLayer,
    cancel: CancellationToken,
    tracker: TaskTracker,
    outcome: &std_mpsc::Sender<ShutdownOutcome>,
) {
    loop {
        tokio::select! {
            () = cancel.cancelled() => break,
            envelope = requests.recv() => {
                let Some(envelope) = envelope else { break };
                let commands = commands.clone();
                // One task per request, so a slow store operation does not hold
                // up the next one.
                tracker.spawn(async move {
                    let response = handle(envelope.request, &commands).await;
                    // A closed reply channel means the UI stopped caring, which
                    // is normal when a window closes mid request.
                    let _ = envelope.reply.send(response);
                });
            }
        }
    }

    tracker.close();
    let settled = tokio::time::timeout(SHUTDOWN_GRACE, tracker.wait())
        .await
        .is_ok();
    if !settled {
        // Past the deadline: cancel, which makes the command layer stop waiting
        // and drop its children (they are killed on drop, never orphaned).
        cancel.cancel();
        let _ = tokio::time::timeout(SHUTDOWN_HARD_STOP, tracker.wait()).await;
    }

    let _ = outcome.send(if settled {
        ShutdownOutcome::Clean
    } else {
        ShutdownOutcome::TimedOut
    });
}

/// Route one request to the code that answers it.
async fn handle(request: Request, commands: &CommandLayer) -> Response {
    match request {
        Request::CheckRuntime => Response::CheckRuntime(probe::check_runtime(commands).await),
    }
}
