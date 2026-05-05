use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::model::{ReportData, ReportView, TestStatus, Theme, build_suites, summarize};
use crate::parser::parse_results;
use crate::report::{build_failure_groups, render_index_html, render_script_js, render_style_css};

#[derive(Clone, Debug)]
pub struct GenerateOptions {
    pub results_dir: PathBuf,
    pub output: PathBuf,
    pub view: ReportView,
    pub single_file: bool,
    pub title: String,
    pub theme: Theme,
    pub no_passed_attachments: bool,
    pub only_failures: bool,
    pub history: Option<PathBuf>,
    pub summary_json: Option<PathBuf>,
    pub summary_md: Option<PathBuf>,
}

pub fn generate_report(options: GenerateOptions) -> Result<()> {
    let parsed = parse_results(
        &options.results_dir,
        options.no_passed_attachments,
        options.only_failures,
    )?;
    let summary = summarize(&parsed.tests, options.view);
    let suites = build_suites(&parsed.tests);
    let failures = build_failure_groups(&parsed.tests);
    let attachments = parsed
        .tests
        .iter()
        .flat_map(|test| test.attachments.iter().cloned())
        .collect();
    let data = ReportData {
        title: options.title,
        theme: options.theme,
        summary,
        tests: parsed.tests,
        suites,
        failures,
        attachments,
    };

    if options.single_file {
        write_single_file(&options.output, &data)?;
    } else {
        write_report_dir(
            &options.output,
            &options.results_dir,
            &parsed.attachment_sources,
            &data,
        )?;
    }

    if let Some(path) = &options.summary_json {
        write_json(path, &data.summary)?;
    }
    if let Some(path) = &options.summary_md {
        write_summary_md(path, &data)?;
    }
    if let Some(history) = &options.history {
        let _ = history;
    }
    Ok(())
}

fn write_report_dir(
    output: &Path,
    results_dir: &Path,
    attachment_sources: &[String],
    data: &ReportData,
) -> Result<()> {
    fs::create_dir_all(output.join("assets"))
        .with_context(|| format!("failed to create {}", output.display()))?;
    fs::create_dir_all(output.join("data"))
        .with_context(|| format!("failed to create {}", output.display()))?;
    fs::create_dir_all(output.join("attachments"))
        .with_context(|| format!("failed to create {}", output.display()))?;

    fs::write(
        output.join("index.html"),
        render_index_html(data, false, None),
    )
    .with_context(|| "failed to write index.html")?;
    fs::write(output.join("assets/style.css"), render_style_css())
        .with_context(|| "failed to write style.css")?;
    fs::write(output.join("assets/app.js"), render_script_js())
        .with_context(|| "failed to write app.js")?;

    write_json(&output.join("data/summary.json"), &data.summary)?;
    write_json(&output.join("data/tests.json"), &data.tests)?;
    write_json(&output.join("data/failures.json"), &data.failures)?;
    write_json(&output.join("data/suites.json"), &data.suites)?;
    write_json(&output.join("data/attachments.json"), &data.attachments)?;
    write_json(
        &output.join("data/history.json"),
        &serde_json::json!({ "current": data.summary }),
    )?;

    copy_attachments(results_dir, &output.join("attachments"), attachment_sources)?;
    Ok(())
}

fn write_single_file(output: &Path, data: &ReportData) -> Result<()> {
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let payload = serde_json::to_string(data)?;
    fs::write(output, render_index_html(data, true, Some(&payload)))
        .with_context(|| format!("failed to write {}", output.display()))
}

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(value)?;
    fs::write(path, json).with_context(|| format!("failed to write {}", path.display()))
}

fn write_summary_md(path: &Path, data: &ReportData) -> Result<()> {
    let summary = &data.summary;
    let md = format!(
        "# {}\n\n| Metric | Value |\n| --- | ---: |\n| Total | {} |\n| Passed | {} |\n| Failed | {} |\n| Broken | {} |\n| Skipped | {} |\n| Pass rate | {:.1}% |\n| Duration | {} |\n\n## Needs Attention\n\n{}\n",
        data.title,
        summary.total,
        summary.passed,
        summary.failed,
        summary.broken,
        summary.skipped,
        summary.pass_rate * 100.0,
        format_duration(summary.duration_ms),
        needs_attention_markdown(data),
    );
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(path, md).with_context(|| format!("failed to write {}", path.display()))
}

fn needs_attention_markdown(data: &ReportData) -> String {
    let rows: Vec<String> = data
        .tests
        .iter()
        .filter(|test| matches!(test.status, TestStatus::Failed | TestStatus::Broken))
        .take(20)
        .map(|test| {
            format!(
                "- `{}` `{}` - {}",
                test.status,
                test.suite.as_deref().unwrap_or("Unassigned"),
                test.nodeid
                    .as_deref()
                    .or(test.full_name.as_deref())
                    .unwrap_or(&test.name)
            )
        })
        .collect();
    if rows.is_empty() {
        "No failed or broken tests.".to_string()
    } else {
        rows.join("\n")
    }
}

fn copy_attachments(results_dir: &Path, target_dir: &Path, sources: &[String]) -> Result<()> {
    for source in sources {
        let source_path = results_dir.join(source);
        let source_path = if source_path.exists() {
            source_path
        } else {
            results_dir.join("attachments").join(source)
        };
        if !source_path.exists() {
            continue;
        }
        let target_path = target_dir.join(source);
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        fs::copy(&source_path, &target_path)
            .with_context(|| format!("failed to copy attachment {}", source_path.display()))?;
    }
    Ok(())
}

fn format_duration(ms: u64) -> String {
    if ms >= 60_000 {
        format!("{:.1} min", ms as f64 / 60_000.0)
    } else if ms >= 1_000 {
        format!("{:.1} s", ms as f64 / 1_000.0)
    } else {
        format!("{ms} ms")
    }
}
