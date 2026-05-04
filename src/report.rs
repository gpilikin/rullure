use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use crate::model::{FailureGroup, ReportData, ReportView, TestCase};

const INDEX_TEMPLATE: &str = include_str!("../templates/report/index.html");
const STYLE_CSS: &str = include_str!("../templates/report/style.css");
const SCRIPT_JS: &str = include_str!("../templates/report/app.js");

pub fn build_failure_groups(tests: &[TestCase]) -> Vec<FailureGroup> {
    let mut groups = BTreeMap::<String, FailureGroup>::new();
    for test in tests.iter().filter(|test| test.status.needs_attention()) {
        let details = test.status_details.as_ref();
        let message = details
            .and_then(|details| details.message.as_deref())
            .unwrap_or("");
        let trace = details.and_then(|details| details.trace.as_deref());
        let title = first_meaningful_line(message)
            .or_else(|| trace.and_then(first_meaningful_line))
            .unwrap_or("Failure");
        let frame = trace.and_then(top_useful_frame).unwrap_or("");
        let key = format!(
            "{}|{}|{}|{}",
            test.status,
            exception_type(title),
            title,
            frame
        );
        let id = stable_id(&key);
        let group = groups.entry(key).or_insert_with(|| FailureGroup {
            id,
            title: title.to_string(),
            status: test.status,
            count: 0,
            affected_suites: Vec::new(),
            example_trace: trace.map(ToOwned::to_owned),
            test_uuids: Vec::new(),
        });
        group.count += 1;
        group.test_uuids.push(test.uuid.clone());
        if let Some(suite) = &test.suite {
            group.affected_suites.push(suite.clone());
        }
    }

    let mut groups: Vec<FailureGroup> = groups
        .into_values()
        .map(|mut group| {
            let suites = group.affected_suites.into_iter().collect::<BTreeSet<_>>();
            group.affected_suites = suites.into_iter().collect();
            group
        })
        .collect();
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.title.cmp(&b.title)));
    groups
}

pub fn render_index_html(data: &ReportData, single_file: bool, payload: Option<&str>) -> String {
    let default_view = match data.summary.default_view {
        ReportView::Failures => "failures",
        ReportView::Overview | ReportView::Auto => "overview",
    };
    let theme = serde_json::to_string(&data.theme).unwrap_or_else(|_| "\"auto\"".to_string());
    let payload_script = if single_file {
        format!(
            "<script>window.__TESTLENS_DATA__ = {};</script><script>{}</script>",
            escape_script_json(payload.unwrap_or("{}")),
            render_script_js()
        )
    } else {
        "<script src=\"assets/app.js\"></script>".to_string()
    };
    let style = if single_file {
        format!("<style>{}</style>", render_style_css())
    } else {
        "<link rel=\"stylesheet\" href=\"assets/style.css\">".to_string()
    };

    INDEX_TEMPLATE
        .replace("{{default_view}}", default_view)
        .replace("{{theme}}", &theme)
        .replace("{{title}}", &escape_html(&data.title))
        .replace("{{style}}", &style)
        .replace("{{payload_script}}", &payload_script)
}

pub fn render_style_css() -> &'static str {
    STYLE_CSS
}

pub fn render_script_js() -> &'static str {
    SCRIPT_JS
}

fn first_meaningful_line(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Traceback"))
}

fn top_useful_frame(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| line.starts_with("File ") && !line.contains("site-packages"))
}

fn exception_type(text: &str) -> &str {
    text.split_once(':').map_or(text, |(name, _)| name).trim()
}

fn stable_id(value: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_script_json(value: &str) -> String {
    value
        .replace("</", "<\\/")
        .replace("<!--", "<\\!--")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_script_json_keeps_payload_inside_script_tag() {
        let escaped = escape_script_json(r#"{"message":"</script><!--"}"#);

        assert!(!escaped.contains("</script>"));
        assert!(escaped.contains(r#"<\/script>"#));
        assert!(escaped.contains(r#"<\!--"#));
    }
}
