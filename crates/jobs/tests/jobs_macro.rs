//! `#[jobs]` code generation, proven through `upwell_jobs` alone.
//!
//! The generated job code roots every path at `::upwell_jobs` (no facade). This test compiles a
//! `#[jobs]` impl and drives it through the scheduler's own API (`list_jobs`, `run_now`,
//! `metrics`) on tokio's paused clock: an interval job, a cron job, each run-context parameter
//! form, an injected dependency, progress reporting, and a failing job.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::task::JoinHandle;
use upwell::{App, component};
use upwell_jobs::{
    JobInfo, JobProgress, JobRunContext, JobRunId, JobRunOutcome, JobScheduler, JobState,
    JobsPlugin, ScheduleInfo, jobs,
};

/// Shared state the jobs write to and the tests read back. Every field is owned state
/// (`#[default]`), not an injected dependency.
#[component]
struct Recorder {
    #[default]
    ticks: AtomicU64,
    #[default]
    seen_runs: Mutex<Vec<(String, JobRunId)>>,
    #[default]
    gate: Notify,
}

impl Recorder {
    fn record(&self, cx: &JobRunContext) {
        self.seen_runs
            .lock()
            .expect("recorder lock is not poisoned")
            .push((cx.job_name().to_string(), cx.run_id));
    }

    fn seen(&self) -> Vec<(String, JobRunId)> {
        self.seen_runs
            .lock()
            .expect("recorder lock is not poisoned")
            .clone()
    }
}

/// The job host: its `Recorder` is injected as a component field.
#[component]
struct Workers {
    recorder: Arc<Recorder>,
}

#[jobs]
impl Workers {
    /// A scheduled interval job reaching its state through `&self`.
    #[job(every = "10s")]
    async fn tick(&self) {
        self.recorder.ticks.fetch_add(1, Ordering::SeqCst);
    }

    /// A cron job; the `@hourly` nickname is reported as its expanded pattern.
    #[job(cron = "@hourly")]
    async fn hourly(&self) {}

    /// The bare `JobRunContext` parameter form.
    #[job(every = "1h")]
    async fn with_context(&self, cx: JobRunContext) {
        self.recorder.record(&cx);
    }

    /// The path-qualified `upwell_jobs::JobRunContext` parameter form.
    #[job(every = "1h")]
    async fn with_qualified_context(&self, cx: upwell_jobs::JobRunContext) {
        self.recorder.record(&cx);
    }

    /// An injected dependency resolved per run, alongside the run context.
    #[job(every = "1h")]
    async fn with_injection(&self, recorder: Arc<Recorder>, cx: JobRunContext) {
        recorder.record(&cx);
    }

    /// Reports progress, then holds the run open until the test opens the gate.
    #[job(every = "1h")]
    async fn reports_progress(&self, cx: JobRunContext) {
        cx.progress(JobProgress::phase("indexing").counted(1, 2))
            .await;

        self.recorder.gate.notified().await;
    }

    /// A `Result`-returning job whose error is funnelled into the run outcome.
    #[job(every = "1h")]
    async fn fails(&self) -> Result<(), std::io::Error> {
        Err(std::io::Error::other("boom"))
    }
}

/// A running application plus the handles a test needs.
struct Running {
    app: JoinHandle<Result<(), upwell::AppError>>,
    shutdown: upwell::ShutdownHandle,
    scheduler: Arc<JobScheduler>,
    recorder: Arc<Recorder>,
}

impl Running {
    async fn start() -> Self {
        let app = App::<()>::builder("jobs-macro-test")
            .register_plugin::<JobsPlugin>()
            .auto_discover()
            .build()
            .await
            .expect("app builds");
        let scheduler = app
            .container()
            .get::<JobScheduler>()
            .expect("jobs plugin seeds the scheduler");
        let recorder = app
            .container()
            .get::<Recorder>()
            .expect("recorder is constructed");
        let shutdown = app.shutdown_handle();
        let app = tokio::spawn(app.run());
        let running = Self {
            app,
            shutdown,
            scheduler,
            recorder,
        };

        // Startup spawns one loop per `#[job]`.
        settle(|| running.scheduler.metrics().jobs_scheduled == 7).await;

        running
    }

    fn job(&self, suffix: &str) -> JobInfo {
        self.scheduler
            .list_jobs()
            .into_iter()
            .find(|job| job.name.ends_with(suffix))
            .unwrap_or_else(|| panic!("no job named `*{suffix}`"))
    }

    async fn stop(self) {
        self.shutdown.shutdown();
        self.app
            .await
            .expect("app task joins")
            .expect("app shuts down cleanly");
    }
}

/// Yields to the runtime until `condition` holds, failing loudly rather than hanging.
async fn settle(mut condition: impl FnMut() -> bool) {
    for _ in 0..10_000 {
        if condition() {
            return;
        }

        tokio::task::yield_now().await;
    }

    panic!("condition did not settle");
}

#[tokio::test(start_paused = true)]
async fn startup_registers_every_job_with_its_schedule() {
    let running = Running::start().await;

    assert_eq!(
        running.job("Workers::tick").schedule,
        ScheduleInfo::Every(Duration::from_secs(10))
    );
    assert_eq!(
        running.job("Workers::hourly").schedule,
        ScheduleInfo::Cron("0 * * * *".to_string())
    );

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn interval_job_fires_on_each_period() {
    let running = Running::start().await;

    for expected in 1..=2 {
        tokio::time::advance(Duration::from_secs(10)).await;
        settle(|| running.recorder.ticks.load(Ordering::SeqCst) == expected).await;
    }

    assert_eq!(running.job("Workers::tick").run_count, 2);

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn run_now_threads_the_run_context_into_a_bare_context_parameter() {
    let running = Running::start().await;
    let info = running.job("Workers::with_context");
    let run_id = running
        .scheduler
        .run_now(info.id)
        .await
        .expect("job exists");

    settle(|| running.recorder.seen().len() == 1).await;

    assert_eq!(
        running.recorder.seen(),
        vec![("Workers::with_context".to_string(), run_id)]
    );

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn run_now_threads_the_run_context_into_a_path_qualified_parameter() {
    let running = Running::start().await;
    let info = running.job("Workers::with_qualified_context");
    let run_id = running
        .scheduler
        .run_now(info.id)
        .await
        .expect("job exists");

    settle(|| running.recorder.seen().len() == 1).await;

    assert_eq!(
        running.recorder.seen(),
        vec![("Workers::with_qualified_context".to_string(), run_id)]
    );

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn injected_dependency_is_resolved_beside_the_run_context() {
    let running = Running::start().await;
    let run_id = running
        .scheduler
        .run_named("Workers::with_injection")
        .await
        .expect("job exists");

    settle(|| running.recorder.seen().len() == 1).await;

    assert_eq!(
        running.recorder.seen(),
        vec![("Workers::with_injection".to_string(), run_id)]
    );

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn progress_is_visible_while_a_run_is_active_and_it_completes() {
    let running = Running::start().await;
    let id = running.job("Workers::reports_progress").id;

    running.scheduler.run_now(id).await.expect("job exists");
    settle(|| {
        running
            .scheduler
            .job(id)
            .is_some_and(|info| info.progress.is_some())
    })
    .await;

    let active = running.scheduler.job(id).expect("job is registered");

    assert!(matches!(active.state, JobState::Running { .. }));
    assert_eq!(
        active.progress,
        Some(JobProgress::phase("indexing").counted(1, 2))
    );

    running.recorder.gate.notify_one();
    settle(|| {
        running
            .scheduler
            .job(id)
            .is_some_and(|info| info.run_count == 1)
    })
    .await;

    assert_eq!(
        running
            .scheduler
            .job(id)
            .and_then(|info| info.last_run)
            .map(|run| run.outcome),
        Some(JobRunOutcome::Success)
    );

    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn failing_job_reports_its_error_and_counts_in_metrics() {
    let running = Running::start().await;
    let id = running.job("Workers::fails").id;

    running.scheduler.run_now(id).await.expect("job exists");
    settle(|| running.scheduler.metrics().failed_runs == 1).await;

    let info = running.scheduler.job(id).expect("job is registered");

    assert_eq!(info.failure_count, 1);
    assert_eq!(
        info.last_run.map(|run| run.outcome),
        Some(JobRunOutcome::Failed("boom".to_string()))
    );
    assert_eq!(running.scheduler.metrics().completed_runs, 1);

    running.stop().await;
}
