//! Cleanup that survives cancellation. The daemon drops a command's future when its client hangs
//! up, which skips every statement after the `.await` it was parked on, so state a command switches
//! on (interception, `Runtime`, helper tabs) is switched off by a guard instead.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use tokio::task::JoinHandle;

type Task = Pin<Box<dyn Future<Output = ()> + Send>>;

tokio::task_local! {
    /// Collects undo tasks spawned by a running command so they finish before its session lock drops.
    static SCOPE: Mutex<Vec<JoinHandle<()>>>;
}

/// Runs `future` and waits (bounded) for any [`Undo`] tasks spawned while it ran or was dropped.
pub async fn scope<F: Future>(future: F) -> F::Output {
    SCOPE
        .scope(Mutex::new(Vec::new()), async {
            let output = future.await;
            let _ = tokio::time::timeout(Duration::from_secs(5), drain()).await;
            output
        })
        .await
}

async fn drain() {
    loop {
        let handles: Vec<JoinHandle<()>> =
            SCOPE.try_with(|list| std::mem::take(&mut *list.lock().expect("undo scope lock"))).unwrap_or_default();
        if handles.is_empty() {
            return;
        }
        let _ = futures_util::future::join_all(handles).await;
    }
}

/// Runs its undo when dropped, as a task on the current runtime, unless [`Undo::finish`] or
/// [`Undo::disarm`] consumed it first.
#[must_use = "dropping the guard runs the undo at once"]
pub struct Undo(
    // Only ever reached through `&mut self`; the mutex makes the guard `Sync`, so commands that
    // hold one across an await stay `Send`.
    Mutex<Option<Task>>,
);

impl Undo {
    /// A guard that runs `undo` unless it is finished or disarmed first.
    pub fn new(undo: impl Future<Output = ()> + Send + 'static) -> Self {
        Self(Mutex::new(Some(Box::pin(undo))))
    }

    /// Runs the undo now and waits for it. The undo is a tracked task of its own, so a command
    /// cancelled while waiting does not cut it short or release the session lock before it finishes.
    pub async fn finish(mut self) {
        if let Some(undo) = self.take() {
            let (done_tx, done_rx) = tokio::sync::oneshot::channel();
            let handle = tokio::spawn(async move {
                undo.await;
                let _ = done_tx.send(());
            });
            track(handle);
            let _ = done_rx.await;
        }
    }

    /// Drops the undo without running it: what it would restore was handed on.
    pub fn disarm(mut self) {
        self.take();
    }

    fn take(&mut self) -> Option<Task> {
        self.0.get_mut().expect("undo lock").take()
    }
}

/// Tracks a spawned cleanup task in the enclosing [`scope`], if any.
pub(crate) fn track(handle: JoinHandle<()>) {
    let _ = SCOPE.try_with(|list| list.lock().expect("undo scope lock").push(handle));
}

impl Drop for Undo {
    fn drop(&mut self) {
        if let Some(undo) = self.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            track(runtime.spawn(undo));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Undo, scope};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    fn counting(runs: &Arc<AtomicU32>) -> Undo {
        let runs = Arc::clone(runs);
        Undo::new(async move {
            runs.fetch_add(1, Ordering::SeqCst);
        })
    }

    #[tokio::test]
    async fn a_cancelled_command_still_runs_its_undo_once() {
        let runs = Arc::new(AtomicU32::new(0));
        let guard = counting(&runs);
        let command = async move {
            let _guard = guard;
            std::future::pending::<()>().await;
        };
        // Dropping the parked future is what the daemon does when the client hangs up.
        let cancelled = tokio::time::timeout(std::time::Duration::from_millis(10), command).await;
        assert!(cancelled.is_err());
        tokio::task::yield_now().await;
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        counting(&runs).finish().await;
        assert_eq!(runs.load(Ordering::SeqCst), 2);

        counting(&runs).disarm();
        tokio::task::yield_now().await;
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn scope_waits_for_cancelled_finish_before_returning() {
        let finished = Arc::new(AtomicBool::new(false));
        let finished_in_task = Arc::clone(&finished);
        scope(async move {
            let guard = Undo::new(async move {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                finished_in_task.store(true, Ordering::SeqCst);
            });
            let _ = tokio::time::timeout(std::time::Duration::from_millis(5), guard.finish()).await;
        })
        .await;
        assert!(finished.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn scope_waits_for_cancelled_undo_before_returning() {
        let done = Arc::new(AtomicBool::new(false));
        let done_undo = Arc::clone(&done);
        scope(async move {
            let _guard = Undo::new(async move {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                done_undo.store(true, Ordering::SeqCst);
            });
            let _ = tokio::time::timeout(std::time::Duration::from_millis(5), std::future::pending::<()>()).await;
        })
        .await;
        assert!(done.load(Ordering::SeqCst));
    }
}
