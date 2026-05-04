use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use crate::model::{FailureGroup, ReportData, ReportView, TestCase};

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
            payload.unwrap_or("{}"),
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

    format!(
        r#"<!doctype html>
<html lang="en" data-view="{default_view}" data-theme={theme}>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{}</title>
  {style}
</head>
<body>
  <header class="topbar">
    <div>
      <h1>{}</h1>
      <p id="runMeta"></p>
    </div>
    <nav>
      <button data-view-button="failures">Failures</button>
      <button data-view-button="overview">Overview</button>
    </nav>
  </header>
  <main>
    <section class="summary" id="summary"></section>
    <section class="controls">
      <input id="search" type="search" placeholder="Search tests, errors, labels, parameters">
      <select id="statusFilter"><option value="">All statuses</option></select>
      <select id="suiteFilter"><option value="">All suites</option></select>
      <select id="groupFilter"><option value="">All failure groups</option></select>
      <select id="sortBy">
        <option value="status">Status</option>
        <option value="duration">Duration</option>
        <option value="name">Name</option>
        <option value="suite">Suite</option>
        <option value="start">Start time</option>
      </select>
    </section>
    <section id="failureView">
      <h2>Needs Attention</h2>
      <div id="needsAttention"></div>
      <h2>Grouped Failures</h2>
      <div id="failureGroups"></div>
      <h2>Failed Tests</h2>
      <div id="failedTests"></div>
      <h2>Broken Tests</h2>
      <div id="brokenTests"></div>
      <h2>Fixture Failures</h2>
      <div id="fixtureFailures"></div>
      <h2>Slow Failed Tests</h2>
      <div id="slowFailedTests"></div>
    </section>
    <section id="overviewView">
      <h2>Suites</h2>
      <div id="suites"></div>
      <h2>Tests</h2>
      <div id="allTests"></div>
      <h2>Attachments</h2>
      <div id="attachments"></div>
      <h2>Environment</h2>
      <div class="empty">Environment metadata is not present in this MVP report.</div>
    </section>
  </main>
  {payload_script}
</body>
</html>"#,
        escape_html(&data.title),
        escape_html(&data.title)
    )
}

pub fn render_style_css() -> &'static str {
    r#":root{color-scheme:light dark;--bg:#f7f8fa;--panel:#fff;--text:#1d2430;--muted:#697386;--line:#d8dde6;--failed:#c6262e;--broken:#9a4d00;--passed:#16784b;--skipped:#697386;--accent:#315c9f}
html[data-theme="dark"],@media(prefers-color-scheme:dark){:root{--bg:#111418;--panel:#181d23;--text:#eef2f7;--muted:#a8b0bd;--line:#303844;--accent:#80a8e8}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:14px/1.45 ui-sans-serif,system-ui,-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}.topbar{position:sticky;top:0;z-index:5;display:flex;justify-content:space-between;gap:24px;align-items:center;padding:18px 28px;border-bottom:1px solid var(--line);background:color-mix(in srgb,var(--panel) 92%,transparent)}h1{margin:0;font-size:22px;letter-spacing:0}h2{margin:28px 0 12px;font-size:16px}p{margin:4px 0 0;color:var(--muted)}main{max-width:1280px;margin:0 auto;padding:24px 28px 48px}.topbar nav,.controls{display:flex;gap:8px;flex-wrap:wrap}button,select,input{height:36px;border:1px solid var(--line);border-radius:6px;background:var(--panel);color:var(--text);padding:0 10px;font:inherit}button{cursor:pointer}button.active{border-color:var(--accent);color:var(--accent);font-weight:650}.summary{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:10px}.metric,.test,.group,.suite,.attachment,.empty{background:var(--panel);border:1px solid var(--line);border-radius:8px;padding:12px}.metric strong{display:block;font-size:22px}.metric span,.meta{color:var(--muted)}.controls{margin:18px 0}.controls input{min-width:min(420px,100%);flex:1}.list{display:grid;gap:8px}.test header,.group header,.suite{display:flex;justify-content:space-between;gap:12px;align-items:flex-start}.status{font-weight:750}.status.failed{color:var(--failed)}.status.broken{color:var(--broken)}.status.passed{color:var(--passed)}.status.skipped{color:var(--skipped)}.name{font-weight:650}.trace{white-space:pre-wrap;max-height:260px;overflow:auto;background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:10px;margin-top:10px}.actions{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px}.attachments{display:flex;gap:6px;flex-wrap:wrap;margin-top:8px}.attachments a,.pill{display:inline-flex;align-items:center;min-height:26px;border:1px solid var(--line);border-radius:999px;padding:2px 8px;color:var(--text);text-decoration:none;background:var(--bg)}details summary{cursor:pointer;color:var(--accent);margin-top:8px}@media(max-width:760px){.topbar{position:static;display:block;padding:16px}main{padding:16px}.summary{grid-template-columns:repeat(2,minmax(0,1fr))}.test header,.group header,.suite{display:block}.controls>*{width:100%}}"#
}

pub fn render_script_js() -> &'static str {
    r#"const state={data:null,view:document.documentElement.dataset.view||"overview",query:"",status:"",suite:"",group:"",sort:"status"};
const $=id=>document.getElementById(id);
const fmtMs=ms=>ms>=60000?`${(ms/60000).toFixed(1)} min`:ms>=1000?`${(ms/1000).toFixed(1)} s`:`${ms} ms`;
const esc=s=>String(s??"").replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
async function load(){state.data=window.__TESTLENS_DATA__||{};if(!state.data.tests){const [summary,tests,failures,suites,attachments]=await Promise.all(["summary","tests","failures","suites","attachments"].map(n=>fetch(`data/${n}.json`).then(r=>r.json())));state.data={title:document.title,summary,tests,failures,suites,attachments};state.view=summary.default_view||state.view}initControls();render()}
function initControls(){document.querySelectorAll("[data-view-button]").forEach(b=>{b.onclick=()=>{state.view=b.dataset.viewButton;render()}});$("search").oninput=e=>{state.query=e.target.value.toLowerCase();renderLists()};$("statusFilter").onchange=e=>{state.status=e.target.value;renderLists()};$("suiteFilter").onchange=e=>{state.suite=e.target.value;renderLists()};$("groupFilter").onchange=e=>{state.group=e.target.value;renderLists()};$("sortBy").onchange=e=>{state.sort=e.target.value;renderLists()};for(const status of ["failed","broken","passed","skipped","unknown"])$("statusFilter").insertAdjacentHTML("beforeend",`<option value="${status}">${status}</option>`);[...new Set(state.data.tests.map(t=>t.suite||"Unassigned"))].sort().forEach(s=>$("suiteFilter").insertAdjacentHTML("beforeend",`<option value="${esc(s)}">${esc(s)}</option>`));state.data.failures.forEach(g=>$("groupFilter").insertAdjacentHTML("beforeend",`<option value="${g.id}">${esc(g.title)} (${g.count})</option>`))}
function render(){document.querySelectorAll("[data-view-button]").forEach(b=>b.classList.toggle("active",b.dataset.viewButton===state.view));$("failureView").hidden=state.view!=="failures";$("overviewView").hidden=state.view!=="overview";renderSummary();renderLists()}
function renderSummary(){const s=state.data.summary;$("runMeta").textContent=`${s.total} tests, ${fmtMs(s.duration_ms)}, ${(s.pass_rate*100).toFixed(1)}% pass rate`;$("summary").innerHTML=[["Total",s.total],["Passed",s.passed],["Failed",s.failed],["Broken",s.broken],["Skipped",s.skipped],["Duration",fmtMs(s.duration_ms)]].map(([k,v])=>`<div class="metric"><span>${k}</span><strong>${v}</strong></div>`).join("")}
function renderLists(){const tests=filteredTests();$("needsAttention").innerHTML=list(tests.filter(t=>["failed","broken"].includes(t.status)).slice(0,12));$("failedTests").innerHTML=list(tests.filter(t=>t.status==="failed"));$("brokenTests").innerHTML=list(tests.filter(t=>t.status==="broken"));$("slowFailedTests").innerHTML=list(tests.filter(t=>["failed","broken"].includes(t.status)).sort((a,b)=>b.duration_ms-a.duration_ms).slice(0,20));$("fixtureFailures").innerHTML=list(tests.filter(hasFixtureFailure));$("allTests").innerHTML=list(tests);renderGroups();renderSuites();renderAttachments()}
function filteredTests(){let out=[...state.data.tests];if(state.status)out=out.filter(t=>t.status===state.status);if(state.suite)out=out.filter(t=>(t.suite||"Unassigned")===state.suite);if(state.group){const g=state.data.failures.find(g=>g.id===state.group);out=out.filter(t=>g?.test_uuids.includes(t.uuid))}if(state.query)out=out.filter(t=>JSON.stringify([t.name,t.full_name,t.nodeid,t.status_details,t.labels,t.parameters]).toLowerCase().includes(state.query));const rank={failed:0,broken:1,skipped:2,unknown:3,passed:4};out.sort((a,b)=>state.sort==="duration"?b.duration_ms-a.duration_ms:state.sort==="name"?a.name.localeCompare(b.name):state.sort==="suite"?(a.suite||"").localeCompare(b.suite||""):state.sort==="start"?(a.start||0)-(b.start||0):rank[a.status]-rank[b.status]);return out}
function list(tests){return tests.length?`<div class="list">${tests.map(testCard).join("")}</div>`:`<div class="empty">No tests match.</div>`}
function testCard(t){const id=t.nodeid||t.full_name||t.name;const msg=t.status_details?.message||"";const trace=t.status_details?.trace||"";return `<article class="test"><header><div><div class="name">${esc(t.name)}</div><div class="meta">${esc(t.suite||"Unassigned")} · ${esc(id)} · ${fmtMs(t.duration_ms)}</div></div><span class="status ${t.status}">${t.status}</span></header>${msg?`<p>${esc(msg)}</p>`:""}<div class="actions"><button onclick="copyText('${escAttr(t.name)}')">copy test</button><button onclick="copyText('${escAttr(id)}')">copy nodeid</button>${msg?`<button onclick="copyText('${escAttr(msg)}')">copy error</button>`:""}</div>${attachments(t.attachments)}${trace?`<details><summary>Traceback</summary><pre class="trace">${esc(trace)}</pre></details>`:""}</article>`}
function renderGroups(){const groups=state.data.failures.filter(g=>!state.group||g.id===state.group);$("failureGroups").innerHTML=groups.length?`<div class="list">${groups.map(g=>`<article class="group"><header><div><div class="name">${esc(g.title)}</div><div class="meta">${g.count} tests · ${esc(g.affected_suites.join(", ")||"Unassigned")}</div></div><span class="status ${g.status}">${g.status}</span></header>${g.example_trace?`<details><summary>Example traceback</summary><pre class="trace">${esc(g.example_trace)}</pre></details>`:""}</article>`).join("")}</div>`:`<div class="empty">No failure groups.</div>`}
function renderSuites(){$("suites").innerHTML=`<div class="list">${state.data.suites.map(s=>`<div class="suite"><strong>${esc(s.name)}</strong><span class="meta">${s.total} tests · ${s.failed} failed · ${s.broken} broken · ${fmtMs(s.duration_ms)}</span></div>`).join("")}</div>`}
function renderAttachments(){$("attachments").innerHTML=state.data.attachments.length?`<div class="list">${state.data.attachments.map(a=>`<div class="attachment"><a href="${esc(a.path||a.source)}" target="_blank">${esc(a.name)}</a><span class="meta">${esc(a.mime_type||"")}</span></div>`).join("")}</div>`:`<div class="empty">No attachments.</div>`}
function attachments(items){return items?.length?`<div class="attachments">${items.map(a=>`<a href="${esc(a.path||a.source)}" target="_blank">${esc(a.name)}</a>`).join("")}</div>`:""}
function hasFixtureFailure(t){return [...(t.before_fixtures||[]),...(t.after_fixtures||[])].some(f=>["failed","broken"].includes(f.status))}
function copyText(text){navigator.clipboard?.writeText(text)}
function escAttr(s){return esc(s).replaceAll("\n"," ").replaceAll("`","")}
load().catch(err=>{document.body.innerHTML=`<main><h1>Failed to load report</h1><pre>${esc(err.stack||err)}</pre></main>`})"#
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
