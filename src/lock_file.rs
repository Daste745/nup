use std::collections::HashMap;

use serde::Deserialize;
use time::OffsetDateTime;

/// Nix flake lock file
#[derive(Deserialize, Debug)]
pub struct LockFile {
    nodes: HashMap<String, Node>,
    root: String,
    // TODO)) Validate the version and throw a warning when unsupported
    #[allow(dead_code)]
    pub version: u8,
}

impl LockFile {
    pub fn root(&self) -> &Node {
        self.nodes
            .get(&self.root)
            .expect("Node 'root' must be present")
    }

    pub fn node(&self, name: &str) -> Option<&Node> {
        self.nodes.get(name)
    }
}

/// `nodes.<name>`
#[derive(Deserialize, Debug)]
pub struct Node {
    #[serde(default)]
    pub inputs: HashMap<String, NodeInputs>,
    pub locked: Option<NodeLocked>,
    pub original: Option<NodeOriginal>,
    #[allow(dead_code)]
    #[serde(default = "default_true")]
    pub flake: bool,
}

fn default_true() -> bool {
    true
}

// TODO)) Always parse to `Vec<String>`
// https://stackoverflow.com/questions/41151080/deserialize-a-json-string-or-array-of-strings-into-a-vec#76522884
/// `nodes.<name>.inputs`
///
/// `nodes.root.inputs` always parses its values to [`Inputs::One`]
///
/// Other nodes differ depending on the amount of inputs
#[derive(Deserialize, Debug)]
#[serde(untagged)]
pub enum NodeInputs {
    One(String),
    #[allow(dead_code)]
    Many(Vec<String>),
}

/// `nodes.<name>.locked`
#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum NodeLocked {
    #[serde(rename = "github")]
    Github {
        #[serde(rename = "lastModified")]
        #[serde(with = "time::serde::timestamp")]
        last_modified: OffsetDateTime,
        #[allow(dead_code)]
        #[serde(rename = "narHash")]
        nar_hash: String,
        rev: String,
        owner: String,
        repo: String,
    },

    #[serde(rename = "tarball")]
    Tarball {
        #[serde(rename = "lastModified")]
        #[serde(with = "time::serde::timestamp")]
        last_modified: OffsetDateTime,
        #[allow(dead_code)]
        #[serde(rename = "narHash")]
        nar_hash: String,
        rev: String,
        #[allow(dead_code)]
        url: String,
    },
}

impl NodeLocked {
    pub fn rev(&self) -> &str {
        match self {
            Self::Github { rev, .. } => rev,
            Self::Tarball { rev, .. } => rev,
        }
    }

    pub fn last_modified(&self) -> OffsetDateTime {
        match self {
            Self::Github { last_modified, .. } => *last_modified,
            Self::Tarball { last_modified, .. } => *last_modified,
        }
    }
}

/// `nodes.<name>.original`
///
/// https://nix.dev/manual/nix/2.35/command-ref/new-cli/nix3-flake.html#types
#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum NodeOriginal {
    #[serde(rename = "indirect")]
    Indirect { id: String },

    #[serde(rename = "tarball")]
    Tarball { url: String },

    #[serde(rename = "github")]
    Github {
        owner: String,
        repo: String,
        /// Commit hash
        rev: Option<String>,
        /// Branch or tag
        #[serde(rename = "ref")]
        ref_: Option<String>,
        /// Custom GitHub Enterprise host
        host: Option<String>,
    },
}

impl NodeOriginal {
    pub fn flake_ref(&self) -> String {
        match self {
            Self::Github {
                owner,
                repo,
                ref_,
                rev,
                host,
            } => {
                let url = if let Some(rev) = rev {
                    format!("github:{owner}/{repo}/{rev}")
                } else {
                    format!("github:{owner}/{repo}")
                };

                let mut params: Vec<String> = Vec::new();
                if let Some(ref_) = ref_ {
                    params.push(format!("ref={ref_}"))
                }
                if let Some(host) = host {
                    params.push(format!("host={host}"))
                }

                if params.is_empty() {
                    url
                } else {
                    format!("{}?{}", url, params.join("&"))
                }
            }
            Self::Indirect { id } => id.to_owned(),
            Self::Tarball { url } => url.to_owned(),
        }
    }

    pub fn repo_url(&self) -> Option<String> {
        match self {
            Self::Github { owner, repo, .. } => Some(format!("https://github.com/{owner}/{repo}")),
            _ => None,
        }
    }
}
