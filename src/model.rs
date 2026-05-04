use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TestStatus {
    Passed,
    Failed,
    Broken,
    Skipped,
    Unknown,
}

impl TestStatus {
    pub fn needs_attention(self) -> bool {
        matches!(self, Self::Failed | Self::Broken)
    }
}

impl fmt::Display for TestStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Broken => "broken",
            Self::Skipped => "skipped",
            Self::Unknown => "unknown",
        };
        f.write_str(status)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportView {
    Failures,
    Overview,
    Auto,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    Auto,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct StatusDetails {
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub trace: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Label {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Parameter {
    pub name: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TestStep {
    pub name: String,
    pub status: TestStatus,
    #[serde(default)]
    pub status_details: Option<StatusDetails>,
    pub start: Option<i64>,
    pub stop: Option<i64>,
    pub duration_ms: u64,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub steps: Vec<TestStep>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Fixture {
    pub name: String,
    pub status: TestStatus,
    #[serde(default)]
    pub status_details: Option<StatusDetails>,
    pub start: Option<i64>,
    pub stop: Option<i64>,
    pub duration_ms: u64,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TestCase {
    pub uuid: String,
    pub name: String,
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub nodeid: Option<String>,
    pub status: TestStatus,
    #[serde(default)]
    pub status_details: Option<StatusDetails>,
    pub start: Option<i64>,
    pub stop: Option<i64>,
    pub duration_ms: u64,
    #[serde(default)]
    pub suite: Option<String>,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    #[serde(default)]
    pub steps: Vec<TestStep>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub before_fixtures: Vec<Fixture>,
    #[serde(default)]
    pub after_fixtures: Vec<Fixture>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub broken: usize,
    pub skipped: usize,
    pub unknown: usize,
    pub duration_ms: u64,
    pub pass_rate: f64,
    pub suites: usize,
    pub attachments: usize,
    pub default_view: ReportView,
}

#[derive(Clone, Debug, Serialize)]
pub struct Suite {
    pub name: String,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub broken: usize,
    pub skipped: usize,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FailureGroup {
    pub id: String,
    pub title: String,
    pub status: TestStatus,
    pub count: usize,
    pub affected_suites: Vec<String>,
    pub example_trace: Option<String>,
    pub test_uuids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportData {
    pub title: String,
    pub theme: Theme,
    pub summary: RunSummary,
    pub tests: Vec<TestCase>,
    pub suites: Vec<Suite>,
    pub failures: Vec<FailureGroup>,
    pub attachments: Vec<Attachment>,
}

pub fn summarize(tests: &[TestCase], requested_view: ReportView) -> RunSummary {
    let mut summary = RunSummary {
        total: tests.len(),
        passed: 0,
        failed: 0,
        broken: 0,
        skipped: 0,
        unknown: 0,
        duration_ms: tests.iter().map(|test| test.duration_ms).sum(),
        pass_rate: 0.0,
        suites: 0,
        attachments: 0,
        default_view: ReportView::Overview,
    };

    let mut suite_names = BTreeSet::new();
    for test in tests {
        match test.status {
            TestStatus::Passed => summary.passed += 1,
            TestStatus::Failed => summary.failed += 1,
            TestStatus::Broken => summary.broken += 1,
            TestStatus::Skipped => summary.skipped += 1,
            TestStatus::Unknown => summary.unknown += 1,
        }
        if let Some(suite) = &test.suite {
            suite_names.insert(suite);
        }
        summary.attachments += test.attachments.len();
    }

    summary.suites = suite_names.len();
    if summary.total > 0 {
        summary.pass_rate = summary.passed as f64 / summary.total as f64;
    }
    summary.default_view = match requested_view {
        ReportView::Failures => ReportView::Failures,
        ReportView::Overview => ReportView::Overview,
        ReportView::Auto if summary.failed + summary.broken > 0 => ReportView::Failures,
        ReportView::Auto => ReportView::Overview,
    };
    summary
}

pub fn build_suites(tests: &[TestCase]) -> Vec<Suite> {
    let mut suites = BTreeMap::<String, Suite>::new();
    for test in tests {
        let name = test
            .suite
            .clone()
            .unwrap_or_else(|| "Unassigned".to_string());
        let suite = suites.entry(name.clone()).or_insert(Suite {
            name,
            total: 0,
            passed: 0,
            failed: 0,
            broken: 0,
            skipped: 0,
            duration_ms: 0,
        });
        suite.total += 1;
        suite.duration_ms += test.duration_ms;
        match test.status {
            TestStatus::Passed => suite.passed += 1,
            TestStatus::Failed => suite.failed += 1,
            TestStatus::Broken => suite.broken += 1,
            TestStatus::Skipped => suite.skipped += 1,
            TestStatus::Unknown => {}
        }
    }
    suites.into_values().collect()
}
