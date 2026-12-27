#[derive(Debug)]
pub struct GitRev(String);

impl GitRev {
    pub fn short(&self) -> &str {
        &self.0.get(0..7).unwrap_or(&self.0)
    }
}

impl From<&str> for GitRev {
    fn from(rev: &str) -> Self {
        GitRev(rev.to_string())
    }
}
