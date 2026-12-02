//! Background worker. In the MVP it runs inside the `boemi-api` process
//! (`docs/TRD.md` 9). The crate knows nothing about the API: the sweeper job
//! (S6, `docs/TRD.md` 6.6) is injected as a closure by the binary, so the
//! single submit path `finalize_attempt` stays in one place.
//!
//! Budget from `docs/TRD.md` 8: at most one heavy job at a time. Every tick
//! takes the [`HeavyJobSlot`]; later jobs (image compression and the like)
//! share the same slot.

use std::{error::Error, future::Future, pin::Pin, sync::Arc, time::Duration};

use tokio::{
    sync::{Semaphore, watch},
    task::JoinHandle,
};

pub type JobError = Box<dyn Error + Send + Sync + 'static>;
pub type JobFuture = Pin<Box<dyn Future<Output = Result<u64, JobError>> + Send + 'static>>;

/// One sweep: returns how many attempts were finalized.
pub type SweepJob = Arc<dyn Fn() -> JobFuture + Send + Sync + 'static>;

/// "Maksimal satu job berat bersamaan" (`docs/TRD.md` 8): a semaphore with a
/// single permit shared by every heavy job.
#[derive(Clone, Debug)]
pub struct HeavyJobSlot(Arc<Semaphore>);

impl Default for HeavyJobSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl HeavyJobSlot {
    pub fn new() -> Self {
        Self(Arc::new(Semaphore::new(1)))
    }

    /// Takes the slot without waiting; `None` when another heavy job runs.
    pub fn try_acquire(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        self.0.clone().try_acquire_owned().ok()
    }

    /// Waits for the slot (other heavy jobs).
    pub async fn acquire(&self) -> tokio::sync::OwnedSemaphorePermit {
        match self.0.clone().acquire_owned().await {
            Ok(permit) => permit,
            // The semaphore is never closed.
            Err(_) => std::future::pending().await,
        }
    }
}

/// Handle to a running worker; dropping it does not stop the loop, call
/// [`WorkerHandle::shutdown`].
pub struct WorkerHandle {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
    slot: HeavyJobSlot,
}

impl WorkerHandle {
    /// The shared heavy-job slot, for jobs started elsewhere.
    pub fn slot(&self) -> HeavyJobSlot {
        self.slot.clone()
    }

    /// Signals the loop to stop and waits for it to finish.
    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        let _ = self.task.await;
    }
}

/// Spawns the sweeper loop ticking every `interval` (`SWEEPER_INTERVAL_SECONDS`).
pub fn spawn(interval: Duration, sweep: SweepJob) -> WorkerHandle {
    spawn_with_slot(interval, sweep, HeavyJobSlot::new())
}

/// Same as [`spawn`] with an externally owned slot (tests, future jobs).
pub fn spawn_with_slot(interval: Duration, sweep: SweepJob, slot: HeavyJobSlot) -> WorkerHandle {
    let (stop, mut stopped) = watch::channel(false);
    let tick_slot = slot.clone();
    let task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        tracing::info!(interval_secs = interval.as_secs_f64(), "worker started");
        loop {
            tokio::select! {
                _ = ticker.tick() => tick(&tick_slot, &sweep).await,
                _ = stopped.changed() => {
                    if *stopped.borrow() {
                        tracing::info!("worker stopping");
                        break;
                    }
                }
            }
        }
    });
    WorkerHandle { stop, task, slot }
}

/// One sweep under the heavy-job slot; skipped (not queued) when the slot is
/// busy so sweeps never pile up behind a long export.
async fn tick(slot: &HeavyJobSlot, sweep: &SweepJob) {
    let Some(_permit) = slot.try_acquire() else {
        tracing::debug!("worker tick skipped: heavy job in progress");
        return;
    };
    match sweep().await {
        Ok(0) => tracing::trace!("worker tick: nothing due"),
        Ok(n) => tracing::info!(finalized = n, "sweeper auto-submitted attempts"),
        Err(error) => tracing::warn!(%error, "worker tick failed"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    #[tokio::test]
    async fn ticks_run_the_job_until_shutdown() {
        let calls = Arc::new(AtomicU32::new(0));
        let c = calls.clone();
        let job: SweepJob = Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(1) })
        });
        let handle = spawn(Duration::from_millis(10), job);
        tokio::time::sleep(Duration::from_millis(60)).await;
        handle.shutdown().await;
        let n = calls.load(Ordering::SeqCst);
        assert!(n >= 2, "job dipanggil {n} kali");
    }

    #[tokio::test]
    async fn ticks_are_skipped_while_a_heavy_job_holds_the_slot() {
        let calls = Arc::new(AtomicU32::new(0));
        let c = calls.clone();
        let job: SweepJob = Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(0) })
        });
        let slot = HeavyJobSlot::new();
        let permit = slot.acquire().await;
        let handle = spawn_with_slot(Duration::from_millis(10), job, slot);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 0, "slot sibuk: tick dilewati");
        drop(permit);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(calls.load(Ordering::SeqCst) >= 1);
        handle.shutdown().await;
    }
}
