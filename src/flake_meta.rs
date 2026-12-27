use misstep::{Result, ResultExt, bail};
use nix_command::NixCommand;
use serde::Deserialize;
use time::OffsetDateTime;

/// Metadata returned by `nix flake metadata`
#[derive(Deserialize, Debug)]
pub struct FlakeMeta {
    #[serde(rename = "lastModified")]
    #[serde(with = "time::serde::timestamp")]
    pub last_modified: OffsetDateTime,
    pub revision: String,
}

pub fn flake_meta(flake_ref: &str) -> Result<FlakeMeta> {
    let cmd = NixCommand::new(nix_command::CommandKind::Flake)
        .arg("metadata")
        .arg("--json")
        .arg("--no-write-lock-file")
        .arg(flake_ref);

    let out = cmd.output().context("failed to get flake metadata")?;
    if !out.status.success() {
        // TODO)) Nicer formatting for the error message
        let stderr = String::from_utf8_lossy(&out.stderr);
        bail!("{}", stderr.trim());
    }

    Ok(serde_json::from_slice(&out.stdout).context("failed to parse flake metadata")?)
}
