use std::fs;
use std::io;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::tempdir;

#[test]
fn generate_writes_static_report_from_allure_results() {
    let temp = tempdir().expect("tempdir");
    let results = temp.path().join("allure-results");
    let report = temp.path().join("report");
    fs::create_dir_all(&results).expect("results dir");
    fs::write(results.join("log.txt"), "request failed").expect("attachment");
    fs::write(
        results.join("one-result.json"),
        r#"{
          "uuid": "test-1",
          "name": "test_checkout",
          "fullName": "tests/test_checkout.py::test_checkout",
          "status": "failed",
          "statusDetails": {
            "message": "AssertionError: expected 200",
            "trace": "Traceback (most recent call last):\n  File \"tests/test_checkout.py\", line 12, in test_checkout\nAssertionError: expected 200"
          },
          "start": 1000,
          "stop": 2500,
          "labels": [
            {"name": "suite", "value": "checkout"},
            {"name": "package", "value": "tests"}
          ],
          "parameters": [{"name": "browser", "value": "chromium"}],
          "attachments": [{"name": "log", "source": "log.txt", "type": "text/plain"}]
        }"#,
    )
    .expect("result");
    fs::write(
        results.join("one-container.json"),
        r#"{
          "children": ["test-1"],
          "befores": [{
            "name": "setup_db",
            "status": "broken",
            "statusDetails": {"message": "RuntimeError: db unavailable"},
            "start": 900,
            "stop": 999
          }]
        }"#,
    )
    .expect("container");

    let output = Command::new(env!("CARGO_BIN_EXE_rullure"))
        .args([
            "generate",
            results.to_str().expect("results path"),
            "-o",
            report.to_str().expect("report path"),
            "--summary-md",
            temp.path()
                .join("summary.md")
                .to_str()
                .expect("summary path"),
        ])
        .output()
        .expect("run command");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(report.join("index.html").exists());
    assert!(report.join("assets/app.js").exists());
    assert!(report.join("data/summary.json").exists());
    assert!(report.join("data/tests.json").exists());
    assert!(report.join("data/failures.json").exists());
    assert!(report.join("attachments/log.txt").exists());

    let summary = fs::read_to_string(report.join("data/summary.json")).expect("summary");
    assert!(summary.contains("\"failed\": 1"));
    assert!(summary.contains("\"default_view\": \"failures\""));

    let failures = fs::read_to_string(report.join("data/failures.json")).expect("failures");
    assert!(failures.contains("AssertionError"));

    let tests = fs::read_to_string(report.join("data/tests.json")).expect("tests");
    assert!(tests.contains("setup_db"));
}

#[test]
fn watch_generates_report_when_new_results_arrive() {
    let temp = tempdir().expect("tempdir");
    let results = temp.path().join("allure-results");
    let report = temp.path().join("report");
    fs::create_dir_all(&results).expect("results dir");

    let mut child = Command::new(env!("CARGO_BIN_EXE_rullure"))
        .args([
            "watch",
            results.to_str().expect("results path"),
            "-o",
            report.to_str().expect("report path"),
            "--skip-initial",
            "--debounce-ms",
            "100",
            "--max-wait-ms",
            "400",
        ])
        .spawn()
        .expect("spawn watch");

    thread::sleep(Duration::from_millis(700));
    write_result_fixture(&results, "one-result.json", 1).expect("write result");

    wait_until(Duration::from_secs(5), || {
        report.join("data/summary.json").exists()
    })
    .expect("summary generated");

    let summary = fs::read_to_string(report.join("data/summary.json")).expect("summary");
    assert!(summary.contains("\"failed\": 1"));

    child.kill().expect("kill watch");
    child.wait().expect("wait for watch");
}

#[test]
fn watch_forces_rebuild_with_continuous_changes_after_max_wait() {
    let temp = tempdir().expect("tempdir");
    let results = temp.path().join("allure-results");
    let report = temp.path().join("report");
    fs::create_dir_all(&results).expect("results dir");

    let mut child = Command::new(env!("CARGO_BIN_EXE_rullure"))
        .args([
            "watch",
            results.to_str().expect("results path"),
            "-o",
            report.to_str().expect("report path"),
            "--skip-initial",
            "--debounce-ms",
            "250",
            "--max-wait-ms",
            "500",
        ])
        .spawn()
        .expect("spawn watch");

    thread::sleep(Duration::from_millis(700));

    let deadline = Instant::now() + Duration::from_millis(900);
    let mut iteration = 0_u64;
    while Instant::now() < deadline {
        iteration += 1;
        write_result_fixture(&results, "stream-result.json", iteration).expect("write result");
        thread::sleep(Duration::from_millis(100));
    }

    wait_until(Duration::from_secs(5), || {
        report.join("data/summary.json").exists()
    })
    .expect("summary generated despite continuous changes");

    let summary = fs::read_to_string(report.join("data/summary.json")).expect("summary");
    assert!(summary.contains("\"failed\": 1"));

    child.kill().expect("kill watch");
    child.wait().expect("wait for watch");
}

fn write_result_fixture(results: &std::path::Path, filename: &str, seed: u64) -> io::Result<()> {
    fs::write(
        results.join(filename),
        format!(
            r#"{{
  "uuid": "test-{seed}",
  "name": "test_checkout",
  "fullName": "tests/test_checkout.py::test_checkout",
  "status": "failed",
  "statusDetails": {{
    "message": "AssertionError: expected 200",
    "trace": "Traceback {seed}"
  }},
  "start": 1000,
  "stop": 2500,
  "labels": [
    {{"name": "suite", "value": "checkout"}},
    {{"name": "package", "value": "tests"}}
  ],
  "parameters": [{{"name": "browser", "value": "chromium"}}],
  "attachments": []
}}"#
        ),
    )
}

fn wait_until(timeout: Duration, mut predicate: impl FnMut() -> bool) -> Result<(), &'static str> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if predicate() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err("condition not met before timeout")
}
