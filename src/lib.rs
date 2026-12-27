#[derive(Debug)]
pub struct GitRev(String);

impl GitRev {
    pub fn short(&self) -> &str {
        self.0.get(0..7).unwrap_or(&self.0)
    }
}

impl From<&str> for GitRev {
    fn from(rev: &str) -> Self {
        GitRev(rev.to_string())
    }
}

pub const NIXPKGS_GITHUB_REPO_URL: &str = "https://github.com/nixos/nixpkgs";

pub fn is_nixpkgs_tarball_url(url: &str) -> bool {
    url.starts_with("https://releases.nixos.org/nixpkgs")
        || url.starts_with("https://releases.nixos.org/nixos")
}
