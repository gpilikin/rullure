const state = {
  data: null,
  view: document.documentElement.dataset.view || "overview",
  query: "",
  status: "",
  suite: "",
  group: "",
  sort: "status",
};

const $ = id => document.getElementById(id);
const attentionStatuses = new Set(["failed", "broken"]);

const fmtMs = ms => {
  if (ms >= 60000) return `${(ms / 60000).toFixed(1)} min`;
  if (ms >= 1000) return `${(ms / 1000).toFixed(1)} s`;
  return `${ms} ms`;
};

const esc = value => String(value ?? "").replace(/[&<>"']/g, char => ({
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  "\"": "&quot;",
  "'": "&#39;",
}[char]));

const escAttr = value => esc(value).replaceAll("\n", " ");

async function load() {
  state.data = window.__TESTLENS_DATA__ || {};
  if (!state.data.tests) {
    const [summary, tests, failures, suites, attachments] = await Promise.all(
      ["summary", "tests", "failures", "suites", "attachments"]
        .map(name => fetch(`data/${name}.json`).then(response => response.json())),
    );
    state.data = { title: document.title, summary, tests, failures, suites, attachments };
    state.view = summary.default_view || state.view;
  }
  initControls();
  render();
}

function initControls() {
  document.querySelectorAll("[data-view-button]").forEach(button => {
    button.onclick = () => {
      state.view = button.dataset.viewButton;
      render();
    };
  });

  document.body.addEventListener("click", event => {
    const button = event.target.closest("[data-copy]");
    if (button) navigator.clipboard?.writeText(button.dataset.copy);
  });

  $("search").oninput = event => {
    state.query = event.target.value.toLowerCase();
    renderLists();
  };
  $("statusFilter").onchange = event => {
    state.status = event.target.value;
    renderLists();
  };
  $("suiteFilter").onchange = event => {
    state.suite = event.target.value;
    renderLists();
  };
  $("groupFilter").onchange = event => {
    state.group = event.target.value;
    renderLists();
  };
  $("sortBy").onchange = event => {
    state.sort = event.target.value;
    renderLists();
  };

  for (const status of ["failed", "broken", "passed", "skipped", "unknown"]) {
    $("statusFilter").insertAdjacentHTML("beforeend", `<option value="${status}">${status}</option>`);
  }

  [...new Set(state.data.tests.map(test => test.suite || "Unassigned"))].sort()
    .forEach(suite => $("suiteFilter").insertAdjacentHTML("beforeend", `<option value="${escAttr(suite)}">${esc(suite)}</option>`));

  state.data.failures.forEach(group => {
    $("groupFilter").insertAdjacentHTML("beforeend", `<option value="${escAttr(group.id)}">${esc(group.title)} (${group.count})</option>`);
  });
}

function render() {
  document.querySelectorAll("[data-view-button]").forEach(button => {
    button.classList.toggle("active", button.dataset.viewButton === state.view);
  });
  $("failureView").hidden = state.view !== "failures";
  $("overviewView").hidden = state.view !== "overview";
  renderSummary();
  renderLists();
}

function renderSummary() {
  const s = state.data.summary;
  const passRate = s.pass_rate * 100;
  const total = s.total || 1;

  $("runMeta").textContent = `${s.total} tests · ${fmtMs(s.duration_ms)} · ${passRate.toFixed(1)}% passing`;

  const segments = [
    { cls: "passed",  n: s.passed },
    { cls: "failed",  n: s.failed },
    { cls: "broken",  n: s.broken },
    { cls: "skipped", n: (s.skipped || 0) + (s.unknown || 0) },
  ].filter(seg => seg.n > 0);

  $("health").innerHTML = segments
    .map(seg => `<div class="hb-seg ${seg.cls}" style="width:${(seg.n / total * 100).toFixed(2)}%"></div>`)
    .join("");

  $("summary").innerHTML = [
    ["Total",    s.total,              ""],
    ["Passed",   s.passed,             s.passed  > 0 ? "passed"  : ""],
    ["Failed",   s.failed,             s.failed  > 0 ? "failed"  : ""],
    ["Broken",   s.broken,             s.broken  > 0 ? "broken"  : ""],
    ["Skipped",  s.skipped,            ""],
    ["Duration", fmtMs(s.duration_ms), ""],
  ].map(([label, value, status]) => `<div class="metric ${status}"><span>${label}</span><strong>${value}</strong></div>`).join("");
}

function renderLists() {
  const tests = filteredTests();
  const attention = tests.filter(test => attentionStatuses.has(test.status));
  $("attentionCount").textContent = `${attention.length} shown`;
  $("groupCount").textContent = `${state.data.failures.length} groups`;
  $("needsAttention").innerHTML = list(attention.slice(0, 12));
  $("failedTests").innerHTML = list(tests.filter(test => test.status === "failed"));
  $("brokenTests").innerHTML = list(tests.filter(test => test.status === "broken"));
  $("slowFailedTests").innerHTML = list([...attention].sort((a, b) => b.duration_ms - a.duration_ms).slice(0, 20));
  $("fixtureFailures").innerHTML = list(tests.filter(hasFixtureFailure));
  $("allTests").innerHTML = list(tests);
  renderGroups();
  renderSuites();
  renderAttachments();
}

function filteredTests() {
  let output = [...state.data.tests];
  if (state.status) output = output.filter(test => test.status === state.status);
  if (state.suite) output = output.filter(test => (test.suite || "Unassigned") === state.suite);
  if (state.group) {
    const group = state.data.failures.find(item => item.id === state.group);
    output = output.filter(test => group?.test_uuids.includes(test.uuid));
  }
  if (state.query) {
    output = output.filter(test => JSON.stringify([
      test.name,
      test.full_name,
      test.nodeid,
      test.status_details,
      test.labels,
      test.parameters,
    ]).toLowerCase().includes(state.query));
  }

  const rank = { failed: 0, broken: 1, skipped: 2, unknown: 3, passed: 4 };
  output.sort((a, b) => {
    if (state.sort === "duration") return b.duration_ms - a.duration_ms;
    if (state.sort === "name") return a.name.localeCompare(b.name);
    if (state.sort === "suite") return (a.suite || "").localeCompare(b.suite || "");
    if (state.sort === "start") return (a.start || 0) - (b.start || 0);
    return rank[a.status] - rank[b.status];
  });
  return output;
}

function list(tests) {
  if (!tests.length) return `<div class="empty">No tests match.</div>`;
  return `<div class="list">${tests.map(testCard).join("")}</div>`;
}

function testCard(test) {
  const id = test.nodeid || test.full_name || test.name;
  const message = test.status_details?.message || "";
  const trace = test.status_details?.trace || "";
  return `<article class="test ${test.status}">
    <header>
      <div>
        <div class="name">${esc(test.name)}</div>
        <div class="meta">${esc(test.suite || "Unassigned")} · ${esc(id)} · ${fmtMs(test.duration_ms)}</div>
      </div>
      <span class="status ${test.status}">${test.status}</span>
    </header>
    ${message ? `<p>${esc(message)}</p>` : ""}
    <div class="actions">
      <button type="button" data-copy="${escAttr(test.name)}">copy test</button>
      <button type="button" data-copy="${escAttr(id)}">copy nodeid</button>
      ${message ? `<button type="button" data-copy="${escAttr(message)}">copy error</button>` : ""}
    </div>
    ${attachments(test.attachments)}
    ${trace ? `<details><summary>Traceback</summary><pre class="trace">${esc(trace)}</pre></details>` : ""}
  </article>`;
}

function renderGroups() {
  const groups = state.data.failures.filter(group => !state.group || group.id === state.group);
  $("failureGroups").innerHTML = groups.length
    ? `<div class="list">${groups.map(groupCard).join("")}</div>`
    : `<div class="empty">No failure groups.</div>`;
}

function groupCard(group) {
  return `<article class="group ${group.status}">
    <header>
      <div>
        <div class="name">${esc(group.title)}</div>
        <div class="meta">${group.count} test${group.count !== 1 ? "s" : ""} · ${esc(group.affected_suites.join(", ") || "Unassigned")}</div>
      </div>
      <span class="status ${group.status}">${group.status}</span>
    </header>
    ${group.example_trace ? `<details><summary>Example traceback</summary><pre class="trace">${esc(group.example_trace)}</pre></details>` : ""}
  </article>`;
}

function renderSuites() {
  $("suites").innerHTML = state.data.suites.length
    ? `<div class="list">${state.data.suites.map(suite => `<div class="suite"><strong class="name">${esc(suite.name)}</strong><span class="meta">${suite.total} tests · ${suite.failed} failed · ${suite.broken} broken · ${fmtMs(suite.duration_ms)}</span></div>`).join("")}</div>`
    : `<div class="empty">No suites.</div>`;
}

function renderAttachments() {
  $("attachments").innerHTML = state.data.attachments.length
    ? `<div class="list">${state.data.attachments.map(attachment => `<div class="attachment"><a href="${escAttr(attachment.path || attachment.source)}" target="_blank">${esc(attachment.name)}</a><span class="meta">${esc(attachment.mime_type || "")}</span></div>`).join("")}</div>`
    : `<div class="empty">No attachments.</div>`;
}

function attachments(items) {
  if (!items?.length) return "";
  return `<div class="attachments">${items.map(attachment => `<a href="${escAttr(attachment.path || attachment.source)}" target="_blank">${esc(attachment.name)}</a>`).join("")}</div>`;
}

function hasFixtureFailure(test) {
  return [...(test.before_fixtures || []), ...(test.after_fixtures || [])]
    .some(fixture => attentionStatuses.has(fixture.status));
}

load().catch(error => {
  document.body.innerHTML = `<main><h1>Failed to load report</h1><pre>${esc(error.stack || error)}</pre></main>`;
});
