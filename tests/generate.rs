use std::fs;
use std::process::Command;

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

    let output = Command::new(env!("CARGO_BIN_EXE_testlens"))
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
