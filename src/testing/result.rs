//! Reporting layer over finished runs: `TestReport` (statistics plus a
//! failure list, rendered as self-contained HTML with fitsh syntax
//! highlighting, or as JSON / plain-text summary), the `ResultCollector`
//! accumulator.
//!
//! Pure formatting: everything here only reads `TestResult`s; timestamps
//! are plain unix seconds (no chrono dependency). Failure records keep the
//! first failing step index and the block heights for triage; the HTML is
//! static apart from the Prism CDN assets.

use super::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestReport {
    pub title: String,

    pub generated_at: String,

    pub statistics: TestStatistics,

    pub results: Vec<TestResult>,

    pub failures: Vec<TestFailure>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TestFailure {
    pub test_id: String,

    pub test_name: String,

    pub expected: String,

    pub actual: String,

    pub error_message: String,

    pub failed_step: Option<usize>,

    pub block_heights: Vec<u64>,
}

impl TestReport {
    pub fn new(title: &str, results: Vec<TestResult>) -> Self {
        let mut statistics = TestStatistics::new();
        let mut failures = Vec::new();

        for result in &results {
            statistics.add_result(result);

            if !result.success {
                failures.push(TestFailure {
                    test_id: result.metadata.id.clone(),
                    test_name: result.metadata.name.clone(),
                    expected: result.metadata.expected.as_str().to_string(),
                    actual: result.actual_outcome.as_str().to_string(),
                    error_message: result.error_message.clone().unwrap_or_default(),
                    failed_step: result.steps.iter().position(|s| !s.success),
                    block_heights: result.block_heights.clone(),
                });
            }
        }

        Self {
            title: title.to_string(),
            generated_at: chrono_now(),
            statistics,
            results,
            failures,
        }
    }

    pub fn to_html(&self) -> String {
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
    <link href="https://cdn.jsdelivr.net/npm/bootstrap@5.3.0/dist/css/bootstrap.min.css" rel="stylesheet">
    <link href="https://cdnjs.cloudflare.com/ajax/libs/prism/1.29.0/themes/prism-tomorrow.min.css" rel="stylesheet">
    <style>
        .test-passed {{ background-color: #d4edda; }}
        .test-failed {{ background-color: #f8d7da; }}
        .stat-card {{ text-align: center; padding: 20px; }}
        .stat-number {{ font-size: 2rem; font-weight: bold; }}
        .progress {{ height: 25px; }}
        pre {{ background: #1e1e1e; padding: 10px; border-radius: 4px; overflow-x: auto; }}
        .fitsh-code {{ background: #1e1e1e; color: #d4d4d4; font-family: 'Consolas', 'Monaco', monospace; }}
        /* Fitsh syntax highlighting */
        .fitsh-code .comment {{ color: #6a9955; }}
        .fitsh-code .string {{ color: #ce9178; }}
        .fitsh-code .number {{ color: #b5cea8; }}
        .fitsh-code .keyword {{ color: #569cd6; font-weight: bold; }}
        .fitsh-code .type {{ color: #4ec9b0; }}
        .fitsh-code .builtin {{ color: #dcdcaa; }}
        .fitsh-code .slot {{ color: #9cdcfe; }}
        .fitsh-code .operator {{ color: #d4d4d4; }}
        .fitsh-code .punctuation {{ color: #d4d4d4; }}
        .fitsh-code .directive {{ color: #c586c0; }}
    </style>
</head>
<body>
<div class="container-fluid py-4">
    <h1 class="mb-4">{}</h1>
    <p class="text-muted">Generated at: {}</p>

    <!-- Statistics cards -->
    <div class="row mb-4">
        <div class="col-md-3">
            <div class="card stat-card">
                <div class="stat-number">{}</div>
                <div>Total Tests</div>
            </div>
        </div>
        <div class="col-md-3">
            <div class="card stat-card text-success">
                <div class="stat-number">{}</div>
                <div>Passed</div>
            </div>
        </div>
        <div class="col-md-3">
            <div class="card stat-card text-danger">
                <div class="stat-number">{}</div>
                <div>Failed</div>
            </div>
        </div>
        <div class="col-md-3">
            <div class="card stat-card">
                <div class="stat-number">{:.1}%</div>
                <div>Pass Rate</div>
            </div>
        </div>
    </div>

    <!-- Progress bar -->
    <div class="progress mb-4">
        <div class="progress-bar bg-success" style="width: {:.1}%">{} Passed</div>
        <div class="progress-bar bg-danger" style="width: {:.1}%">{} Failed</div>
    </div>

    <!-- Failure list -->
    {}

    <!-- Test results table -->
    <h3 class="mt-4">All Tests</h3>
    <table class="table table-striped">
        <thead>
            <tr>
                <th>ID</th>
                <th>Name</th>
                <th>Category</th>
                <th>Expected</th>
                <th>Result</th>
                <th>Time</th>
            </tr>
        </thead>
        <tbody>
            {}
        </tbody>
    </table>
</div>

<script src="https://cdn.jsdelivr.net/npm/bootstrap@5.3.0/dist/js/bootstrap.bundle.min.js"></script>
<script src="https://cdnjs.cloudflare.com/ajax/libs/prism/1.29.0/prism.min.js"></script>
<script src="https://cdnjs.cloudflare.com/ajax/libs/prism/1.29.0/components/prism-json.min.js"></script>
<script>
// Fitsh language definition for Prism (for code display)
(function() {{
if (typeof Prism !== 'undefined') {{
  Prism.languages.fitsh = {{
    'comment': /\\/\\/.*|\\/\\*[\s\S]*?\\*\\//,
    'string': {{
      pattern: /(["'])(?:\\\\(?:\r\n|[\s\S])|(?!\\1)[^\\r\n\\\\])*\\1/,
      greedy: true
    }},
    'number': /\\b0x[0-9A-Fa-f_]+\\b|\\b0b[01_]+\\b|\\b[0-9][0-9_]*\\b/,
    'keyword': /\\b(?:contract|library|inherit|abstract|function|deploy|public|private|virtual|param|lib|callcode|callview|callpure|callthis|callself|callsuper|call|bytecode|ircode|bind|const|var|let|if|else|while|return|abort|throw|assert|print|log|end|and|or|not|as|is)\\b/,
    'type': /\\b(?:nil|bool|bytes|address|list|map|struct|tuple|u8|u16|u32|u64|u128|u256|uint|true|false)\\b/,
    'builtin': /\\b(?:protocol_cost|nonce|construct_argv|storage_(?:save|load|del|rest|rent)|memory_(?:put|get|take)|intent_(?:new|use|pop|put|get|take)|intent_current|global_(?:put|get)|heap_(?:grow|write|read|read_uint|read_uint_long|write_x|write_xl|slice)|buf_(?:cut|left|right|left_drop|right_drop)|byte|size|new_list|new_map|append|insert|remove|clear|merge|length|has_key|item_get|keys|values|take_first|take_last|clone|unpack|context_address|hac_to_mei|hac_to_zhu|mei_to_hac|zhu_to_hac|u64_to_fold64|fold64_to_u64|pack_asset|address_ptr|sha2|sha3|ripemd160|transfer_hac(?:d)?(?:_single)?_?(?:to|from|from_to)|transfer_sat(?:_from_to)?|transfer_asset(?:_from_to)?|block_height|tx_main_addr|balance|check_signature)\\b/,
    'slot': /\\$[0-9]{{1,3}}/,
    'operator': /->|::|\\+\\+|\\+=|-=|\\*=|\\/=|==|!=|<=|>=|&&|\\|\\||\\*\\*|<<|>>|\\||&|\\^|[+\\-*\\/%!<>]/,
    'punctuation': /[{{}}()\\[\\]:.]/,
    'directive': /\\b(?:pragma|progma|use)\\b/
  }};
}}
}})();
</script>
</body>
</html>"#,
            self.title,
            self.title,
            self.generated_at,
            self.statistics.total,
            self.statistics.passed,
            self.statistics.failed,
            self.statistics.pass_rate(),
            self.statistics.pass_rate(),
            self.statistics.passed,
            100.0 - self.statistics.pass_rate(),
            self.statistics.failed,
            self.failures_html(),
            self.results_html(),
        )
    }

    fn failures_html(&self) -> String {
        if self.failures.is_empty() {
            return String::new();
        }

        let items: Vec<String> = self
            .failures
            .iter()
            .map(|f| {
                format!(
                    r#"
            <div class="alert alert-danger">
                <h5>{} - {}</h5>
                <p><strong>Expected:</strong> {} | <strong>Actual:</strong> {}</p>
                <p><strong>Error:</strong> {}</p>
            </div>"#,
                    f.test_id, f.test_name, f.expected, f.actual, f.error_message
                )
            })
            .collect();

        format!(
            r#"
        <h3 class="mt-4 text-danger">Failed Tests</h3>
        {}"#,
            items.join("\n")
        )
    }

    fn results_html(&self) -> String {
        self.results
            .iter()
            .map(|r| {
                let status = if r.success { "✓" } else { "✗" };
                let class = r.status_class();
                format!(
                    r#"
            <tr class="{}">
                <td>{}</td>
                <td>{}</td>
                <td>{}</td>
                <td>{}</td>
                <td>{}</td>
                <td>{}ms</td>
            </tr>"#,
                    class,
                    r.metadata.id,
                    r.metadata.name,
                    r.metadata.category.as_str(),
                    r.metadata.expected.as_str(),
                    status,
                    r.execution_time_ms
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub struct ResultCollector {
    results: Vec<TestResult>,
}

impl ResultCollector {
    pub fn new() -> Self {
        Self {
            results: Vec::new(),
        }
    }

    pub fn add_all(&mut self, results: Vec<TestResult>) {
        self.results.extend(results);
    }

    pub fn results(&self) -> &[TestResult] {
        &self.results
    }

    pub fn generate_report(&self, title: &str) -> TestReport {
        TestReport::new(title, self.results.clone())
    }
}

impl Default for ResultCollector {
    fn default() -> Self {
        Self::new()
    }
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    format!("{}", secs)
}
