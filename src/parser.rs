use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::Deserialize;
use walkdir::WalkDir;

use crate::model::{
    Attachment, Fixture, Label, Parameter, StatusDetails, TestCase, TestStatus, TestStep,
};

type FixtureMap = HashMap<String, (Vec<Fixture>, Vec<Fixture>)>;

#[derive(Debug, Deserialize)]
struct AllureResult {
    uuid: String,
    name: String,
    #[serde(default, rename = "fullName")]
    full_name: Option<String>,
    #[serde(default)]
    status: Option<TestStatus>,
    #[serde(default, rename = "statusDetails")]
    status_details: Option<StatusDetails>,
    #[serde(default)]
    start: Option<i64>,
    #[serde(default)]
    stop: Option<i64>,
    #[serde(default)]
    labels: Vec<Label>,
    #[serde(default)]
    parameters: Vec<Parameter>,
    #[serde(default)]
    steps: Vec<AllureStep>,
    #[serde(default)]
    attachments: Vec<AllureAttachment>,
}

#[derive(Debug, Deserialize)]
struct AllureContainer {
    #[serde(default)]
    children: Vec<String>,
    #[serde(default)]
    befores: Vec<AllureFixture>,
    #[serde(default)]
    afters: Vec<AllureFixture>,
}

#[derive(Debug, Deserialize)]
struct AllureFixture {
    name: String,
    #[serde(default)]
    status: Option<TestStatus>,
    #[serde(default, rename = "statusDetails")]
    status_details: Option<StatusDetails>,
    #[serde(default)]
    start: Option<i64>,
    #[serde(default)]
    stop: Option<i64>,
    #[serde(default)]
    attachments: Vec<AllureAttachment>,
}

#[derive(Debug, Deserialize)]
struct AllureStep {
    name: String,
    #[serde(default)]
    status: Option<TestStatus>,
    #[serde(default, rename = "statusDetails")]
    status_details: Option<StatusDetails>,
    #[serde(default)]
    start: Option<i64>,
    #[serde(default)]
    stop: Option<i64>,
    #[serde(default)]
    attachments: Vec<AllureAttachment>,
    #[serde(default)]
    steps: Vec<AllureStep>,
}

#[derive(Clone, Debug, Deserialize)]
struct AllureAttachment {
    name: String,
    source: String,
    #[serde(default, rename = "type")]
    mime_type: Option<String>,
}

#[derive(Debug)]
pub struct ParseResult {
    pub tests: Vec<TestCase>,
    pub attachment_sources: Vec<String>,
}

pub fn parse_results(
    results_dir: &Path,
    no_passed_attachments: bool,
    only_failures: bool,
) -> Result<ParseResult> {
    let result_files = collect_matching_files(results_dir, "-result.json")?;
    let container_files = collect_matching_files(results_dir, "-container.json")?;

    let containers = parse_containers(&container_files)?;
    let mut tests: Vec<TestCase> = result_files
        .par_iter()
        .map(|path| parse_result_file(path))
        .collect::<Result<Vec<_>>>()?
        .into_par_iter()
        .map(|result| normalize_result(result, &containers, no_passed_attachments))
        .filter(|test| !only_failures || test.status.needs_attention())
        .collect();

    tests.par_sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| a.suite.cmp(&b.suite))
            .then_with(|| a.name.cmp(&b.name))
    });

    let attachment_sources = tests
        .iter()
        .flat_map(|test| {
            test.attachments
                .iter()
                .chain(
                    test.before_fixtures
                        .iter()
                        .flat_map(|fixture| fixture.attachments.iter()),
                )
                .chain(
                    test.after_fixtures
                        .iter()
                        .flat_map(|fixture| fixture.attachments.iter()),
                )
                .map(|attachment| attachment.source.clone())
        })
        .collect();

    Ok(ParseResult {
        tests,
        attachment_sources,
    })
}

fn collect_matching_files(dir: &Path, suffix: &str) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in WalkDir::new(dir).min_depth(1).max_depth(2) {
        let entry = entry.with_context(|| format!("failed to read {}", dir.display()))?;
        if entry.file_type().is_file() && entry.file_name().to_string_lossy().ends_with(suffix) {
            paths.push(entry.into_path());
        }
    }
    Ok(paths)
}

fn parse_result_file(path: &Path) -> Result<AllureResult> {
    let contents =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&contents).with_context(|| format!("failed to parse {}", path.display()))
}

fn parse_containers(paths: &[PathBuf]) -> Result<FixtureMap> {
    let parsed = paths
        .par_iter()
        .map(|path| {
            let contents = fs::read_to_string(path)
                .with_context(|| format!("failed to read {}", path.display()))?;
            serde_json::from_str::<AllureContainer>(&contents)
                .with_context(|| format!("failed to parse {}", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut by_child = HashMap::<String, (Vec<Fixture>, Vec<Fixture>)>::new();
    for container in parsed {
        let befores: Vec<Fixture> = container
            .befores
            .into_iter()
            .map(normalize_fixture)
            .collect();
        let afters: Vec<Fixture> = container
            .afters
            .into_iter()
            .map(normalize_fixture)
            .collect();
        for child in container.children {
            let entry = by_child.entry(child).or_default();
            entry.0.extend(befores.clone());
            entry.1.extend(afters.clone());
        }
    }
    Ok(by_child)
}

fn normalize_result(
    result: AllureResult,
    containers: &HashMap<String, (Vec<Fixture>, Vec<Fixture>)>,
    no_passed_attachments: bool,
) -> TestCase {
    let status = result.status.unwrap_or(TestStatus::Unknown);
    let labels = result.labels;
    let suite = first_label_value(&labels, &["suite", "parentSuite", "subSuite"]);
    let package = first_label_value(&labels, &["package"]);
    let nodeid = extract_nodeid(&labels, result.full_name.as_deref());
    let attachments = if no_passed_attachments && status == TestStatus::Passed {
        Vec::new()
    } else {
        result
            .attachments
            .into_iter()
            .map(normalize_attachment)
            .collect()
    };
    let (before_fixtures, after_fixtures) =
        containers.get(&result.uuid).cloned().unwrap_or_default();
    TestCase {
        uuid: result.uuid,
        name: result.name,
        full_name: result.full_name,
        nodeid,
        status,
        status_details: result.status_details,
        start: result.start,
        stop: result.stop,
        duration_ms: duration_ms(result.start, result.stop),
        suite,
        package,
        labels,
        parameters: result.parameters,
        steps: result.steps.into_iter().map(normalize_step).collect(),
        attachments,
        before_fixtures,
        after_fixtures,
    }
}

fn normalize_step(step: AllureStep) -> TestStep {
    TestStep {
        name: step.name,
        status: step.status.unwrap_or(TestStatus::Unknown),
        status_details: step.status_details,
        start: step.start,
        stop: step.stop,
        duration_ms: duration_ms(step.start, step.stop),
        attachments: step
            .attachments
            .into_iter()
            .map(normalize_attachment)
            .collect(),
        steps: step.steps.into_iter().map(normalize_step).collect(),
    }
}

fn normalize_fixture(fixture: AllureFixture) -> Fixture {
    Fixture {
        name: fixture.name,
        status: fixture.status.unwrap_or(TestStatus::Unknown),
        status_details: fixture.status_details,
        start: fixture.start,
        stop: fixture.stop,
        duration_ms: duration_ms(fixture.start, fixture.stop),
        attachments: fixture
            .attachments
            .into_iter()
            .map(normalize_attachment)
            .collect(),
    }
}

fn normalize_attachment(attachment: AllureAttachment) -> Attachment {
    Attachment {
        name: attachment.name,
        source: attachment.source.clone(),
        mime_type: attachment.mime_type,
        path: Some(format!("attachments/{}", attachment.source)),
    }
}

fn first_label_value(labels: &[Label], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        labels
            .iter()
            .find(|label| label.name == *name)
            .map(|label| label.value.clone())
    })
}

fn extract_nodeid(labels: &[Label], full_name: Option<&str>) -> Option<String> {
    labels
        .iter()
        .find(|label| {
            matches!(
                label.name.as_str(),
                "testCaseId" | "pytest_nodeid" | "nodeid"
            )
        })
        .map(|label| label.value.clone())
        .or_else(|| {
            full_name
                .filter(|value| value.contains("::"))
                .map(ToOwned::to_owned)
        })
}

fn duration_ms(start: Option<i64>, stop: Option<i64>) -> u64 {
    match (start, stop) {
        (Some(start), Some(stop)) if stop > start => (stop - start) as u64,
        _ => 0,
    }
}

fn status_rank(status: TestStatus) -> u8 {
    match status {
        TestStatus::Failed => 0,
        TestStatus::Broken => 1,
        TestStatus::Skipped => 2,
        TestStatus::Unknown => 3,
        TestStatus::Passed => 4,
    }
}
