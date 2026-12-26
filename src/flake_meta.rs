use misstep::Result;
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
        .arg(flake_ref);

    let out = cmd.output()?;
    Ok(serde_json::from_slice(&out.stdout)?)
}
