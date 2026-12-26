use misstep::Result;
use pound::Parse;
use std::{fs::File, path::PathBuf};
use time::{format_description::StaticFormatDescription, macros::format_description};
use yansi::Paint;

use crate::{
    flake_meta::flake_meta,
    lock_file::{LockFile, Node, NodeInputs, NodeLocked},
};

mod flake_meta;
mod lock_file;

const DATE_FORMAT: StaticFormatDescription =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second] UTC");

#[derive(Parse)]
struct Cli {
    /// Directory containing the flake.lock file (cwd by default)
    dir: Option<String>,

    /// Show all entries, even without updates
    #[pound(short, long)]
    all: bool,
}

fn main() -> Result<()> {
    caress::handle(Cli::SPEC);
    let cli = Cli::parse();
    // TODO)) `check` and `update` commands

    yansi::whenever(yansi::Condition::from(|| {
        yansi::Condition::stdout_is_tty()
            && yansi::Condition::clicolor()
            && yansi::Condition::no_color()
    }));

    let dir: PathBuf = cli.dir.unwrap_or(".".to_owned()).into();
    let file_path = dir.join("flake.lock").canonicalize()?;

    let lock_file = File::open(&file_path)?;
    let lock: LockFile = serde_json::from_reader(lock_file)?;

    let root_node_names = lock
        .root()
        .inputs
        .values()
        .map(|name| match name {
            NodeInputs::One(name) => Some(name),
            // TODO)) Don't let this happen at parse-time, or raise some warning
            _ => None,
        })
        .flatten();
    let root_nodes: Vec<(&String, &Node)> = root_node_names
        .filter_map(|name| lock.node(name).map(|node| (name, node)))
        .collect();

    println!("Checking for input updates in {}...", &file_path.display());

    for (name, node) in root_nodes {
        let Some(locked) = &node.locked else { continue };
        let Some(flake_ref) = node.original.as_ref().map(|orig| orig.flake_ref()) else {
            continue;
        };

        let meta = flake_meta(&flake_ref)?;
        if !cli.all && locked.rev() == meta.revision {
            continue;
        }

        let repo_url = match locked {
            NodeLocked::Github { owner, repo, .. } => Some(github_repo_url(owner, repo)),
            _ => None,
        };
        if let Some(url) = repo_url {
            println!("\n{} ({flake_ref})", name.bold().link(&url));
        } else {
            println!("\n{} ({flake_ref})", name.bold());
        };

        let current_short = short_rev(locked.rev());
        println!(
            " Current: {} ({})",
            current_short,
            locked.last_modified().format(DATE_FORMAT)?.dim(),
        );
        let latest_short = short_rev(&meta.revision);
        println!(
            " Latest:  {} ({})",
            latest_short,
            meta.last_modified.format(DATE_FORMAT)?.dim(),
        );

        if locked.rev() != meta.revision {
            if let Some(diff) = match locked {
                NodeLocked::Github { owner, repo, .. } => Some(format!(
                    "https://github.com/{owner}/{repo}/compare/{current_short}...{latest_short}",
                )),
                _ => None,
            } {
                println!(" Diff:    {diff}");
            }
        }
    }

    Ok(())
}

fn github_repo_url(owner: &str, repo: &str) -> String {
    format!("https://github.com/{owner}/{repo}")
}

fn short_rev(rev: &str) -> &str {
    rev.get(0..7).unwrap_or("")
}
