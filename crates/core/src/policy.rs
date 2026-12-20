use std::{collections::BTreeMap, fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::Severity;

pub(super) const DATA: &str = include_str!("../data/browser-support.json");
pub(super) const DATA_ID: &str = "web-features@3.49.0/cssassay-1";
pub(super) const DATA_SHA256: &str =
    "803bb61d6468418bcc1622f0783bad7c5fc9b3d5adfe560815edbc4709e65aed";
const BASELINE_DATE: &str = "2026-11-14";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Modern,
    Audit,
}

impl FromStr for Profile {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "modern" => Ok(Self::Modern),
            "audit" => Ok(Self::Audit),
            _ => Err("Choose the modern or audit profile.".into()),
        }
    }
}

impl Profile {
    pub(super) const fn policy_severity(self) -> Severity {
        match self {
            Self::Modern => Severity::Error,
            Self::Audit => Severity::Warning,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub profile: Profile,
    target: Target,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Target {
    BaselineWidelyAvailable {
        as_of: &'static str,
    },
    BrowserVersions {
        versions: BTreeMap<Browser, Version>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Browser {
    Chrome,
    ChromeAndroid,
    Edge,
    Firefox,
    FirefoxAndroid,
    Safari,
    SafariIos,
}

impl FromStr for Browser {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "chrome" => Ok(Self::Chrome),
            "chrome_android" => Ok(Self::ChromeAndroid),
            "edge" => Ok(Self::Edge),
            "firefox" => Ok(Self::Firefox),
            "firefox_android" => Ok(Self::FirefoxAndroid),
            "safari" => Ok(Self::Safari),
            "safari_ios" => Ok(Self::SafariIos),
            _ => Err(format!("Unknown browser {name}.")),
        }
    }
}

impl fmt::Display for Browser {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Chrome => "Chrome",
            Self::ChromeAndroid => "Chrome for Android",
            Self::Edge => "Edge",
            Self::Firefox => "Firefox",
            Self::FirefoxAndroid => "Firefox for Android",
            Self::Safari => "Safari",
            Self::SafariIos => "Safari for iOS",
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Version(u16, u16, u16);

impl FromStr for Version {
    type Err = String;

    fn from_str(version: &str) -> Result<Self, Self::Err> {
        let error = || format!("Invalid browser version {version}.");
        let mut parts = version.split('.');
        let mut segment = || match parts.next() {
            Some(part) if !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) => {
                part.parse().map_err(|_| error())
            }
            Some(_) => Err(error()),
            None => Ok(0),
        };
        let result = Self(segment()?, segment()?, segment()?);
        if result.0 == 0 || parts.next().is_some() {
            return Err(error());
        }
        Ok(result)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self(major, 0, 0) => write!(output, "{major}"),
            Self(major, minor, 0) => write!(output, "{major}.{minor}"),
            Self(major, minor, patch) => write!(output, "{major}.{minor}.{patch}"),
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Feature {
    pub name: String,
    widely_available_since: Option<String>,
    support: BTreeMap<Browser, Version>,
}

pub(super) type Features = BTreeMap<String, Feature>;

pub(super) fn load_features(observed_sha256: &str) -> Result<Features, String> {
    let features = serde_json::from_str(DATA)
        .map_err(|error| format!("Invalid embedded compatibility data: {error}"))?;
    if observed_sha256 != DATA_SHA256 {
        return Err(format!(
            "Embedded compatibility data does not match {DATA_ID}."
        ));
    }
    Ok(features)
}

pub(super) enum Support {
    Supported,
    BelowTarget(String),
    Unknown(String),
}

impl Policy {
    /// Each explicit target has the form `browser=minimum.version`.
    pub fn new(profile: Profile, targets: &[&str]) -> Result<Self, String> {
        let mut versions = BTreeMap::new();
        for target in targets {
            let (browser, version) = target
                .split_once('=')
                .ok_or_else(|| format!("Use browser=version for {target}."))?;
            if versions
                .insert(browser.parse()?, version.parse()?)
                .is_some()
            {
                return Err(format!("Specify {browser} only once."));
            }
        }
        let target = if versions.is_empty() {
            Target::BaselineWidelyAvailable {
                as_of: BASELINE_DATE,
            }
        } else {
            Target::BrowserVersions { versions }
        };
        Ok(Self { profile, target })
    }

    pub(super) fn support(&self, feature: &Feature) -> Support {
        match &self.target {
            Target::BaselineWidelyAvailable { as_of } => {
                if feature
                    .widely_available_since
                    .as_deref()
                    .is_some_and(|date| date <= *as_of)
                {
                    Support::Supported
                } else {
                    Support::BelowTarget(format!("outside Baseline Widely Available as of {as_of}"))
                }
            }
            Target::BrowserVersions { versions } => {
                let mut unknown = None;
                for (browser, minimum) in versions {
                    match feature.support.get(browser) {
                        Some(since) if minimum < since => {
                            return Support::BelowTarget(format!(
                                "requires {browser} {since} or later in the compatibility data. The target starts at {minimum}"
                            ));
                        }
                        Some(_) => {}
                        None => {
                            unknown = Some(format!(
                                "the compatibility data has no version for {browser}"
                            ));
                        }
                    }
                }
                unknown.map_or(Support::Supported, Support::Unknown)
            }
        }
    }
}
