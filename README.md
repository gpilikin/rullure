# rullure

Fast, lightweight Rust report generator for `allure-results`. Built for the workflow that matters first — see what failed, understand why, move on.

![rullure Report](docs/screenshot.png)

---

## Features

- **Failure-first view** — failed and broken tests surface immediately, grouped by error signature
- **Overview view** — suite health, full test list, attachments
- **Single-file mode** — one self-contained HTML file, no server required
- **Tiny footprint** — no JS framework, no external dependencies in the output
- **CI-friendly** — optional Markdown and JSON summaries for PR comments and pipelines

## Requirements

- Rust + Cargo
- `allure-results` directory from `allure-pytest`

## Installation

```bash
git clone https://github.com/gpilikin/testlens
cd testlens
cargo build --release
```

This is a Rust project built with Cargo. The binary will be at `target/release/rullure`.

## Quick Start

```bash
rullure generate ./allure-results -o ./report
open ./report/index.html
```

For CI — single file with no server needed:

```bash
rullure generate ./allure-results -o ./report.html --single-file
```

## Usage

```
rullure generate [OPTIONS] <RESULTS_DIR> -o <OUTPUT>
```

| Option                            | Description                                        |
| --------------------------------- | -------------------------------------------------- |
| `--view failures\|overview\|auto` | Initial view. `auto` picks failures when any exist |
| `--single-file`                   | Output one standalone HTML file                    |
| `--title "My Report"`             | Report title                                       |
| `--theme light\|dark\|auto`       | Color theme                                        |
| `--no-passed-attachments`         | Skip attachments from passing tests                |
| `--only-failures`                 | Include only failed/broken tests in data           |
| `--summary-json ./summary.json`   | Export run summary as JSON                         |
| `--summary-md ./summary.md`       | Export Markdown summary for CI logs or PR comments |

### Examples

CI report with Markdown summary:

```bash
rullure generate ./allure-results \
  -o ./report \
  --view failures \
  --title "CI · $(git rev-parse --short HEAD)" \
  --summary-md ./summary.md
```

Compact report without passed-test attachments:

```bash
rullure generate ./allure-results -o ./report --no-passed-attachments
```

## Output Structure

```
report/
├── index.html
├── assets/
│   ├── app.js
│   └── style.css
├── data/
│   ├── summary.json
│   ├── tests.json
│   ├── failures.json
│   ├── suites.json
│   └── attachments.json
└── attachments/
```

## Development

```bash
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Contact

Gleb Pilikin — [github.com/gpilikin](https://github.com/gpilikin)

---

MIT License
