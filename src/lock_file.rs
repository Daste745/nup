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

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id)
    }
}

/// `nodes.<id>`
#[derive(Deserialize, Debug)]
pub struct Node {
    #[serde(default)]
    pub inputs: HashMap<String, NodeInput>,
    pub locked: Option<NodeLocked>,
    pub original: Option<NodeOriginal>,
    #[allow(dead_code)]
    #[serde(default = "default_true")]
    pub flake: bool,
}

fn default_true() -> bool {
    true
}

/// `nodes.<id>.inputs.<name>`
#[derive(Deserialize, Debug)]
#[serde(untagged)]
pub enum NodeInput {
    /// ID of the locked node - `nodes.<id>`
    Id(String),

    /// Path of input names to follow, starting from `nodes.root.inputs`
    ///
    /// Input with `follows` on its inputs
    /// ----------------------------------
    /// `flake.nix`:  `inputs.nib.inputs.nixpkgs.follows = "nixpkgs"`
    /// `flake.lock`: `nodes.nib.inputs.nixpkgs` = `["nixpkgs"]` in the lockfile.
    ///
    /// The `nixpkgs` input of `nib` needs to be resolved from `nodes.root.inputs.nixpkgs`.
    ///
    /// `follows` input, without url
    /// ----------------------------
    /// `flake.nix`:
    /// ```nix
    /// inputs.flake-utils.url = "github:numtide/flake-utils";
    /// inputs.systems.follows = "flake-utils/systems";
    /// ```
    /// `flake.lock`: `nodes.root.inputs.systems` = `["flake-utils", "systems"]`
    ///
    /// `systems` needs to be resolved by walking its `follows` path.
    #[allow(dead_code)]
    Follows(Vec<String>),
}

/// `nodes.<id>.locked`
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

    pub fn repo_url(&self) -> Option<String> {
        match self {
            Self::Github { owner, repo, .. } => Some(format!("https://github.com/{owner}/{repo}")),
            Self::Tarball { url, .. } => {
                // NOTE: Special case for nixpkgs tarballs
                if url.starts_with("https://releases.nixos.org/nixpkgs") {
                    return Some("https://github.com/nixos/nixpkgs".into());
                }
                None
            }
        }
    }
}

/// `nodes.<id>.original`
///
/// https://nix.dev/manual/nix/2.35/command-ref/new-cli/nix3-flake.html#types
#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum NodeOriginal {
    #[serde(rename = "indirect")]
    Indirect {
        /// Flake registry entry ID
        id: String,
        /// Branch or tag
        #[serde(rename = "ref")]
        ref_: Option<String>,
        /// Commit hash
        rev: Option<String>,
        /// Directory within the repository
        dir: Option<String>,
    },

    #[serde(rename = "tarball")]
    Tarball { url: String },

    #[serde(rename = "github")]
    Github {
        owner: String,
        repo: String,
        /// Branch or tag
        #[serde(rename = "ref")]
        ref_: Option<String>,
        /// Commit hash
        rev: Option<String>,
        /// Directory within the repository
        dir: Option<String>,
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
                dir,
                host,
            } => {
                let url = match (ref_, rev) {
                    (Some(ref_), None) => format!("{owner}/{repo}/{ref_}"),
                    // NOTE: Github inputs don't support ref+rev at once - rev is more specific
                    (_, Some(rev)) => format!("{owner}/{repo}/{rev}"),
                    (None, None) => format!("{owner}/{repo}"),
                };

                let mut params: Vec<String> = Vec::new();
                if let Some(dir) = dir {
                    params.push(format!("dir={dir}"))
                }
                if let Some(host) = host {
                    params.push(format!("host={host}"))
                }

                if !params.is_empty() {
                    format!("github:{}?{}", url, params.join("&"))
                } else {
                    format!("github:{}", url)
                }
            }
            Self::Indirect { id, ref_, rev, dir } => {
                let url = match (ref_, rev) {
                    (Some(ref_), Some(rev)) => format!("{id}/{ref_}/{rev}"),
                    (Some(ref_), None) => format!("{id}/{ref_}"),
                    (None, Some(rev)) => format!("{id}/{rev}"),
                    (None, None) => id.to_owned(),
                };

                if let Some(dir) = dir {
                    format!("flake:{}?dir={dir}", url)
                } else {
                    format!("flake:{url}")
                }
            }
            Self::Tarball { url } => url.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flake_ref_github() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: None,
            rev: None,
            dir: None,
            host: None,
        };
        assert_eq!(node.flake_ref(), "github:nix-community/disko");
    }

    #[test]
    fn flake_ref_github_with_ref() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: Some("v1.12.0".into()),
            rev: None,
            dir: None,
            host: None,
        };
        assert_eq!(node.flake_ref(), "github:nix-community/disko/v1.12.0");
    }

    #[test]
    fn flake_ref_github_with_rev() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: None,
            rev: Some("f363468964b434f2d65cecc7d3f72562231947a6".into()),
            dir: None,
            host: None,
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko/f363468964b434f2d65cecc7d3f72562231947a6",
        );
    }

    #[test]
    fn flake_ref_github_with_ref_and_rev() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: Some("v1.12.0".into()),
            rev: Some("f363468964b434f2d65cecc7d3f72562231947a6".into()),
            dir: None,
            host: None,
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko/f363468964b434f2d65cecc7d3f72562231947a6",
            "Should ignore ref when rev is provided",
        );
    }

    #[test]
    fn flake_ref_github_with_dir() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: None,
            rev: None,
            dir: Some("contrib".into()),
            host: None,
        };
        assert_eq!(node.flake_ref(), "github:nix-community/disko?dir=contrib");
    }

    #[test]
    fn flake_ref_github_with_host() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: None,
            rev: None,
            dir: None,
            host: Some("github.enterprise.com".into()),
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko?host=github.enterprise.com",
        );
    }

    #[test]
    fn flake_ref_github_with_dir_and_host() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: None,
            rev: None,
            dir: Some("contrib".into()),
            host: Some("github.enterprise.com".into()),
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko?dir=contrib&host=github.enterprise.com"
        );
    }

    #[test]
    fn flake_ref_github_with_ref_and_host() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: Some("v1.12.0".into()),
            rev: None,
            dir: None,
            host: Some("github.enterprise.com".into()),
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko/v1.12.0?host=github.enterprise.com",
        );
    }

    #[test]
    fn flake_ref_github_with_ref_and_dir() {
        let node = NodeOriginal::Github {
            owner: "nix-community".into(),
            repo: "disko".into(),
            ref_: Some("v1.12.0".into()),
            rev: None,
            dir: Some("contrib".into()),
            host: None,
        };
        assert_eq!(
            node.flake_ref(),
            "github:nix-community/disko/v1.12.0?dir=contrib",
        );
    }

    #[test]
    fn flake_ref_indirect() {
        let node = NodeOriginal::Indirect {
            id: "nix-darwin".into(),
            ref_: None,
            rev: None,
            dir: None,
        };
        assert_eq!(node.flake_ref(), "flake:nix-darwin");
    }

    #[test]
    fn flake_ref_indirect_with_ref() {
        let node = NodeOriginal::Indirect {
            id: "nix-darwin".into(),
            ref_: Some("nix-darwin-26.05".into()),
            rev: None,
            dir: None,
        };
        assert_eq!(node.flake_ref(), "flake:nix-darwin/nix-darwin-26.05");
    }

    #[test]
    fn flake_ref_indirect_with_rev() {
        let node = NodeOriginal::Indirect {
            id: "nix-darwin".into(),
            ref_: None,
            rev: Some("aaa4e28e7cb148f657c0d96430eca40c2c1f3688".into()),
            dir: None,
        };
        assert_eq!(
            node.flake_ref(),
            "flake:nix-darwin/aaa4e28e7cb148f657c0d96430eca40c2c1f3688",
        );
    }

    #[test]
    fn flake_ref_indirect_with_ref_and_rev() {
        let node = NodeOriginal::Indirect {
            id: "nix-darwin".into(),
            ref_: Some("nix-darwin-26.05".into()),
            rev: Some("aaa4e28e7cb148f657c0d96430eca40c2c1f3688".into()),
            dir: None,
        };
        assert_eq!(
            node.flake_ref(),
            "flake:nix-darwin/nix-darwin-26.05/aaa4e28e7cb148f657c0d96430eca40c2c1f3688",
        );
    }

    #[test]
    fn flake_ref_indirect_with_dir() {
        let node = NodeOriginal::Indirect {
            id: "templates".into(),
            ref_: None,
            rev: None,
            dir: Some("trivial".into()),
        };
        assert_eq!(node.flake_ref(), "flake:templates?dir=trivial");
    }

    #[test]
    fn flake_ref_indirect_with_ref_and_dir() {
        let node = NodeOriginal::Indirect {
            id: "templates".into(),
            ref_: Some("master".into()),
            rev: None,
            dir: Some("trivial".into()),
        };
        assert_eq!(node.flake_ref(), "flake:templates/master?dir=trivial");
    }

    #[test]
    fn flake_ref_indirect_with_rev_and_dir() {
        let node = NodeOriginal::Indirect {
            id: "templates".into(),
            ref_: None,
            rev: Some("3348e5b68b7a53c1ef9d20605c3cad169f65899a".into()),
            dir: Some("trivial".into()),
        };
        assert_eq!(
            node.flake_ref(),
            "flake:templates/3348e5b68b7a53c1ef9d20605c3cad169f65899a?dir=trivial"
        );
    }

    #[test]
    fn flake_ref_tarball() {
        let node = NodeOriginal::Tarball {
            url: "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst".into(),
        };
        assert_eq!(
            node.flake_ref(),
            "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst",
        );
    }
}
