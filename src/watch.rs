use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use notify::{Config, Event, EventKind, PollWatcher, RecursiveMode, Watcher};
use walkdir::WalkDir;

use crate::generate::{GenerateOptions, generate_report};

const IDLE_SCAN_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone, Debug)]
pub struct WatchOptions {
    pub generate: GenerateOptions,
    pub debounce: Duration,
    pub max_wait: Duration,
    pub skip_initial: bool,
}

#[derive(Debug, Default)]
struct DirtyState {
    first_dirty_at: Option<Instant>,
    last_event_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct ResultsSignature {
    file_count: u64,
    total_bytes: u64,
    latest_modified_ms: u128,
}

impl DirtyState {
    fn mark_dirty(&mut self, now: Instant) {
        self.first_dirty_at.get_or_insert(now);
        self.last_event_at = Some(now);
    }

    fn clear(&mut self) {
        self.first_dirty_at = None;
        self.last_event_at = None;
    }
    fn next_timeout(&self, debounce: Duration, max_wait: Duration) -> Option<Duration> {
        let first_dirty_at = self.first_dirty_at?;
        let last_event_at = self.last_event_at.unwrap_or(first_dirty_at);
        let now = Instant::now();
        let debounce_deadline = last_event_at + debounce;
        let max_wait_deadline = first_dirty_at + max_wait;
        let deadline = debounce_deadline.min(max_wait_deadline);
        Some(deadline.saturating_duration_since(now))
    }

    fn should_rebuild(&self, now: Instant, debounce: Duration, max_wait: Duration) -> bool {
        let Some(first_dirty_at) = self.first_dirty_at else {
            return false;
        };
        let last_event_at = self.last_event_at.unwrap_or(first_dirty_at);
        now.duration_since(last_event_at) >= debounce
            || now.duration_since(first_dirty_at) >= max_wait
    }
}

pub fn watch_results(options: WatchOptions) -> Result<()> {
    if options.debounce.is_zero() {
        bail!("debounce must be greater than zero");
    }
    if options.max_wait < options.debounce {
        bail!("max-wait must be greater than or equal to debounce");
    }

    let mut last_signature =
        scan_results_signature(&options.generate.results_dir, &options.generate.output)?;
    let (tx, rx) = mpsc::channel();
    let mut watcher = PollWatcher::new(
        move |res| {
            let _ = tx.send(res);
        },
        Config::default().with_poll_interval(Duration::from_millis(100)),
    )
    .context("failed to initialize file watcher")?;
    watcher
        .watch(&options.generate.results_dir, RecursiveMode::Recursive)
        .with_context(|| format!("failed to watch {}", options.generate.results_dir.display()))?;

    println!(
        "watching {} and writing reports to {}",
        options.generate.results_dir.display(),
        options.generate.output.display()
    );

    if !options.skip_initial {
        run_rebuild("initial build", &options.generate);
    }

    let mut dirty = DirtyState::default();
    loop {
        let timeout = dirty
            .next_timeout(options.debounce, options.max_wait)
            .unwrap_or(IDLE_SCAN_INTERVAL);
        match rx.recv_timeout(timeout) {
            Ok(Ok(event)) => {
                if is_relevant_event(
                    &event,
                    &options.generate.results_dir,
                    &options.generate.output,
                ) {
                    let now = Instant::now();
                    dirty.mark_dirty(now);
                    println!("detected new result files, waiting for a stable snapshot");
                }
            }
            Ok(Err(error)) => eprintln!("watch error: {error}"),
            Err(RecvTimeoutError::Timeout) => {
                if !dirty.should_rebuild(Instant::now(), options.debounce, options.max_wait) {
                    let current_signature = scan_results_signature(
                        &options.generate.results_dir,
                        &options.generate.output,
                    )?;
                    if current_signature != last_signature {
                        dirty.mark_dirty(Instant::now());
                        last_signature = current_signature;
                        println!(
                            "detected new result files during scan, waiting for a stable snapshot"
                        );
                    }
                    continue;
                }

                if dirty.should_rebuild(Instant::now(), options.debounce, options.max_wait) {
                    let rebuilt = run_rebuild("rebuild after changes", &options.generate);
                    if rebuilt {
                        dirty.clear();
                        last_signature = scan_results_signature(
                            &options.generate.results_dir,
                            &options.generate.output,
                        )?;
                    } else {
                        dirty = DirtyState::default();
                        dirty.mark_dirty(Instant::now());
                    }
                    if drain_pending_events(
                        &rx,
                        &options.generate.results_dir,
                        &options.generate.output,
                        &mut dirty,
                    ) {
                        println!(
                            "queued another rebuild because new results arrived during generation"
                        );
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => bail!("watch channel disconnected"),
        }
    }
}

fn drain_pending_events(
    rx: &Receiver<notify::Result<Event>>,
    results_dir: &Path,
    output: &Path,
    dirty: &mut DirtyState,
) -> bool {
    let mut saw_relevant = false;
    loop {
        match rx.try_recv() {
            Ok(Ok(event)) => {
                if is_relevant_event(&event, results_dir, output) {
                    dirty.mark_dirty(Instant::now());
                    saw_relevant = true;
                }
            }
            Ok(Err(error)) => eprintln!("watch error: {error}"),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => return saw_relevant,
        }
    }
}

fn run_rebuild(reason: &str, options: &GenerateOptions) -> bool {
    println!("{reason}");
    match generate_report(options.clone()) {
        Ok(()) => {
            println!("report updated");
            true
        }
        Err(error) => {
            eprintln!("report update failed: {error:#}");
            false
        }
    }
}

fn is_relevant_event(event: &Event, results_dir: &Path, output: &Path) -> bool {
    if !matches!(
        event.kind,
        EventKind::Create(_)
            | EventKind::Modify(_)
            | EventKind::Remove(_)
            | EventKind::Any
            | EventKind::Other
    ) {
        return false;
    }

    event
        .paths
        .iter()
        .any(|path| is_relevant_path(path, results_dir, output))
}

fn is_relevant_path(path: &Path, results_dir: &Path, output: &Path) -> bool {
    if path == results_dir {
        return false;
    }
    if path.starts_with(output) {
        return false;
    }
    if !path.starts_with(results_dir) {
        return false;
    }
    let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    if name.ends_with("-result.json") || name.ends_with("-container.json") {
        return true;
    }
    path.ancestors()
        .any(|ancestor| ancestor == results_dir.join("attachments"))
        || !name.is_empty()
}

fn scan_results_signature(results_dir: &Path, output: &Path) -> Result<ResultsSignature> {
    let mut signature = ResultsSignature::default();
    for entry in WalkDir::new(results_dir).min_depth(1) {
        let entry = entry.with_context(|| format!("failed to scan {}", results_dir.display()))?;
        let path = entry.path();
        if path.starts_with(output) || !entry.file_type().is_file() {
            continue;
        }
        signature.file_count += 1;
        let metadata =
            fs::metadata(path).with_context(|| format!("failed to inspect {}", path.display()))?;
        signature.total_bytes += metadata.len();
        let modified = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |value| value.as_millis());
        signature.latest_modified_ms = signature.latest_modified_ms.max(modified);
    }
    Ok(signature)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn dirty_state_rebuilds_after_max_wait_without_quiet_period() {
        let mut dirty = DirtyState::default();
        let start = Instant::now();
        dirty.mark_dirty(start - Duration::from_millis(25));
        dirty.last_event_at = Some(start);

        assert!(dirty.should_rebuild(start, Duration::from_millis(50), Duration::from_millis(20)));
    }

    #[test]
    fn output_paths_are_ignored() {
        let results_dir = PathBuf::from("/tmp/results");
        let output = results_dir.join("report");

        assert!(!is_relevant_path(
            &output.join("data/summary.json"),
            &results_dir,
            &output
        ));
        assert!(is_relevant_path(
            &results_dir.join("test-result.json"),
            &results_dir,
            &output
        ));
    }
}
