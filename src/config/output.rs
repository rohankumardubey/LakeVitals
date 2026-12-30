use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{ConfigError, TableInput, TableSource, encode_path, paths, wire::present};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputPreferences {
    json: Option<PathBuf>,
    html: Option<PathBuf>,
}

impl OutputPreferences {
    pub fn json_path(&self) -> Option<&Path> {
        self.json.as_deref()
    }

    pub fn html_path(&self) -> Option<&Path> {
        self.html.as_deref()
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OutputFile {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    json: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    html: Option<String>,
}

impl OutputFile {
    pub(super) fn is_empty(&self) -> bool {
        self.json.is_none() && self.html.is_none()
    }

    pub(super) fn validate(
        self,
        base: &Path,
        tables: &[TableInput],
    ) -> Result<OutputPreferences, ConfigError> {
        let json = paths::output_path(self.json, base, "output.json")?;
        let html = paths::output_path(self.html, base, "output.html")?;
        if json
            .as_deref()
            .zip(html.as_deref())
            .is_some_and(|(json, html)| paths_overlap(json, html))
        {
            return Err(ConfigError::field(
                "output",
                "Choose distinct destinations with neither one inside the other",
            ));
        }
        for (field, destination) in [("output.json", &json), ("output.html", &html)] {
            if let Some(destination) = destination {
                for table in tables {
                    let TableSource::LocalDelta { path } = table.source();
                    if paths_overlap(destination, path) {
                        return Err(ConfigError::field(
                            field,
                            "Choose a report destination outside the selected source paths",
                        ));
                    }
                }
            }
        }
        Ok(OutputPreferences { json, html })
    }
}

impl TryFrom<&OutputPreferences> for OutputFile {
    type Error = ConfigError;

    fn try_from(output: &OutputPreferences) -> Result<Self, Self::Error> {
        Ok(Self {
            json: output.json_path().map(encode_path).transpose()?,
            html: output.html_path().map(encode_path).transpose()?,
        })
    }
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left.starts_with(right) || right.starts_with(left)
}
