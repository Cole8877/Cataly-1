//! The in-process gateway's capability and lifecycle.

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use super::Hub;
use super::dispatch::Authority;
use super::lead_follow::Output as _;
use super::{lead_follow, socket};
use crate::cli::exit;
use crate::sys::paths::Paths;

/// The running hub's owner-only Lead event stream and local control socket.
#[derive(Clone)]
pub struct EmbeddedHub(Arc<Hub>);

impl EmbeddedHub {
    /// The exact Unix socket bound by this hub, for requests other than direct follow.
    #[must_use]
    pub fn socket_path(&self) -> &Path {
        &self.0.paths.socket
    }

    /// Follows `lead.events.follow`, sending complete hub replies without the socket newline.
    ///
    /// The gateway must authenticate the caller as the owner before calling this method. The
    /// bounded output channel is the only queue: delivery stops on disconnect, shutdown, or
    /// when the receiver does not take a reply within the hub's write deadline.
    pub async fn follow(&self, id: u64, params: Value, out: mpsc::Sender<String>) {
        if *self.0.shutdown.borrow() {
            return;
        }
        let mut output = &out;
        let Ok(_permit) = self.0.connections.try_acquire() else {
            output.write_line(socket::busy(id).to_line()).await;
            return;
        };
        lead_follow::serve(
            &self.0,
            lead_follow::Request {
                id,
                params: &params,
                caller: &Authority::Owner,
            },
            out.closed(),
            &mut output,
        )
        .await;
    }
}

impl lead_follow::Output for &mpsc::Sender<String> {
    async fn write_line(&mut self, mut line: String) -> bool {
        // The shared serializer includes the socket's final LF. Remove it without copying, and
        // return the page buffer's growth: the line may wait in the gateway's queue.
        line.truncate(line.len() - 1);
        line.shrink_to_fit();
        self.send_timeout(line, socket::WRITE_TIMEOUT).await.is_ok()
    }
}

/// Runs the hub using its normal environment and supervises one in-process gateway.
///
/// The gateway starts after hub startup, and any gateway exit stops the hub. A hub stop cancels
/// the gateway. An in-place restart re-executes the same executable with its original arguments.
///
/// # Panics
///
/// Panics if called from inside an already entered Tokio runtime.
pub fn run_with_gateway<F, Fut>(gateway: F) -> ExitCode
where
    F: FnOnce(EmbeddedHub) -> Fut + Send + 'static,
    Fut: Future<Output = io::Result<()>> + Send + 'static,
{
    let paths = match Paths::from_env() {
        Ok(paths) => paths,
        Err(error) => {
            super::refuse(&format!("cataly hub: {error}"));
            return ExitCode::from(exit::FAILED);
        }
    };
    let start: Gateway = Box::new(move |tasks, hub| {
        tasks.spawn(async move { gateway(hub).await });
    });
    super::run_inner(&paths, Some(start))
}

pub(super) type Gateway = Box<dyn FnOnce(&mut JoinSet<io::Result<()>>, EmbeddedHub) + Send>;

pub(super) async fn wait(
    hub: &Arc<Hub>,
    gateway: Option<Gateway>,
    stop: impl Future<Output = u8>,
) -> u8 {
    let Some(start) = gateway else {
        return stop.await;
    };
    let mut tasks = JoinSet::new();
    let code = tokio::select! {
        biased;
        code = stop => code,
        outcome = async {
            start(&mut tasks, EmbeddedHub(Arc::clone(hub)));
            tasks.join_next().await
        } => {
            match outcome {
                Some(Ok(Err(error))) => {
                    super::refuse(&format!("cataly hub: embedded gateway: {error}"));
                }
                Some(Err(error)) => {
                    super::refuse(&format!("cataly hub: embedded gateway task: {error}"));
                }
                Some(Ok(Ok(()))) | None => {
                    super::refuse("cataly hub: embedded gateway stopped unexpectedly");
                }
            }
            exit::FAILED
        }
    };
    // Close the listener before hub teardown and a possible exec of the next image.
    tasks.shutdown().await;
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test(start_paused = true)]
    async fn a_full_gateway_queue_times_out_without_replacing_the_queued_reply() {
        let (out, mut receiver) = mpsc::channel(1);
        let mut output = &out;
        assert!(output.write_line("{\"id\":1}\n".into()).await);
        let started = tokio::time::Instant::now();

        let result = tokio::time::timeout(
            socket::WRITE_TIMEOUT + Duration::from_secs(1),
            output.write_line("{\"id\":2}\n".into()),
        )
        .await;
        assert!(matches!(result, Ok(false)));
        assert!(started.elapsed() >= socket::WRITE_TIMEOUT);
        assert!(matches!(receiver.try_recv().as_deref(), Ok("{\"id\":1}")));
    }
}
