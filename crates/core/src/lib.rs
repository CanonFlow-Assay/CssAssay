mod catalog;
mod policy;
mod rules;
mod syntax;

use serde::Serialize;
use sha2::{Digest, Sha256};

pub use catalog::{Rule, catalog};
pub use policy::{Policy, Profile};

pub const VERSION: &str = "0.1.0";
pub const MAX_SOURCE_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub path: &'a str,
    pub css: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Location {
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub path: String,
    pub location: Location,
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct MissingEvidence {
    pub path: String,
    pub location: Option<Location>,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Verdict {
    Pass,
    Fail,
    Inconclusive,
    ToolFailure,
}

impl Verdict {
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Inconclusive => 2,
            Self::ToolFailure => 3,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceEvidence {
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
    pub declarations: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt<'a> {
    pub schema_version: &'static str,
    pub producer: &'static str,
    pub producer_version: &'static str,
    pub ruleset: &'static str,
    pub compatibility_data: &'static str,
    pub compatibility_sha256: String,
    pub policy: &'a Policy,
    pub verdict: Verdict,
    pub sources: Vec<SourceEvidence>,
    pub findings: Vec<Finding>,
    pub missing_evidence: Vec<MissingEvidence>,
    pub tool_error: Option<String>,
}

/// Evaluate the supplied bytes and retain scope gaps reported by the caller.
pub fn check<'a>(
    sources: Vec<Source<'_>>,
    policy: &'a Policy,
    missing_evidence: Vec<MissingEvidence>,
) -> Receipt<'a> {
    let mut receipt = Receipt {
        schema_version: "cssassay-receipt/1",
        producer: "CssAssay",
        producer_version: VERSION,
        ruleset: "modern-css/1",
        compatibility_data: policy::DATA_ID,
        compatibility_sha256: digest(policy::DATA.as_bytes()),
        policy,
        verdict: Verdict::Inconclusive,
        sources: Vec::new(),
        findings: Vec::new(),
        missing_evidence,
        tool_error: None,
    };
    let data = match policy::load_features(&receipt.compatibility_sha256) {
        Ok(data) => data,
        Err(error) => {
            receipt.tool_error = Some(error);
            return receipt.finish();
        }
    };

    for source in sources {
        if source.css.len() > MAX_SOURCE_BYTES {
            receipt.missing_evidence.push(MissingEvidence {
                path: source.path.into(),
                location: None,
                reason: format!("The stylesheet exceeds {MAX_SOURCE_BYTES} bytes."),
            });
            continue;
        }
        let result = rules::check_source(source, policy, &data);
        receipt.sources.push(SourceEvidence {
            path: source.path.into(),
            bytes: source.css.len(),
            sha256: digest(source.css.as_bytes()),
            declarations: result.declarations,
        });
        receipt.findings.extend(result.findings);
        receipt.missing_evidence.extend(result.gaps);
    }
    if receipt.sources.is_empty() && receipt.missing_evidence.is_empty() {
        receipt.missing_evidence.push(MissingEvidence {
            path: ".".into(),
            location: None,
            reason: "Specify at least one readable stylesheet.".into(),
        });
    }
    receipt.finish()
}

impl Receipt<'_> {
    fn finish(mut self) -> Self {
        self.sources
            .sort_unstable_by(|a, b| (&a.path, &a.sha256).cmp(&(&b.path, &b.sha256)));
        self.findings.sort_by(|a, b| {
            (&a.path, a.location, a.rule, &a.message)
                .cmp(&(&b.path, b.location, b.rule, &b.message))
        });
        self.missing_evidence.sort_unstable();
        self.missing_evidence.dedup();
        self.verdict = if self.tool_error.is_some() {
            Verdict::ToolFailure
        } else if self.findings.iter().any(|f| f.severity == Severity::Error) {
            Verdict::Fail
        } else if self.missing_evidence.is_empty() {
            Verdict::Pass
        } else {
            Verdict::Inconclusive
        };
        self
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
