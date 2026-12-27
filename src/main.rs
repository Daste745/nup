use misstep::Result;
use pound::Parse;
use std::{fs::File, path::PathBuf, sync::mpsc, thread};
use time::{
    OffsetDateTime, format_description::StaticFormatDescription, macros::format_description,
};
use yansi::Paint;

use crate::{
    flake_meta::flake_meta,
    lock_file::{LockFile, Node, NodeInput, NodeLocked, NodeOriginal},
};
use nup::GitRev;

mod flake_meta;
mod lock_file;

const DATE_FORMAT: StaticFormatDescription =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second] UTC");

#[derive(Parse)]
struct Cli {
    /// Directory containing the flake.lock file (cwd by default)
    dir: Option<PathBuf>,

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

    let dir = cli.dir.unwrap_or_else(|| ".".into());
    let file_path = dir.join("flake.lock").canonicalize()?;

    let lock_file = File::open(&file_path)?;
    let lock: LockFile = serde_json::from_reader(lock_file)?;

    let root_nodes: Vec<(&String, &Node)> = lock
        .root()
        .inputs
        .iter()
        .filter_map(|(name, input)| match input {
            // NOTE: name=as declared in `flake.nix`, id=`nodes.<id>`
            NodeInput::Id(id) => Some((name, id)),
            // NOTE: `follows` inputs have no updateable lock of their own
            NodeInput::Follows(_) => None,
        })
        .filter_map(|(name, id)| lock.node(id).map(|node| (name, node)))
        .collect();

    println!("Checking for input updates in {}...", file_path.display());

    let (tx, rx) = mpsc::channel();
    thread::scope(|s| -> Result<()> {
        // Spawn a thread for each root node
        for (name, node) in root_nodes {
            let Some(locked) = &node.locked else {
                continue;
            };
            let Some(original) = &node.original else {
                continue;
            };
            let tx = tx.clone();
            s.spawn(move || {
                let update = check_for_update(locked, original);
                let _ = tx.send((name.clone(), locked, original, update));
            });
        }
        drop(tx);

        // Go through results as they come in
        let mut failed = Vec::new();
        for (name, locked, original, update) in rx {
            let flake_ref = original.flake_ref();

            let update = match update {
                Ok(update) => update,
                Err(err) => {
                    failed.push((name, flake_ref, err));
                    continue;
                }
            };

            if !cli.all && matches!(update, InputUpdate::Unchanged { .. }) {
                continue;
            }

            if let Some(repo_url) = locked.repo_url() {
                println!("\n{} ({flake_ref})", name.bold().link(&repo_url));
            } else {
                println!("\n{} ({flake_ref})", name.bold());
            }

            print_update(&update)?;
        }

        // Print any failed updates at the end
        for (name, flake_ref, err) in failed {
            println!("\n{} ({flake_ref})\n{}", name.bold(), err);
        }

        Ok(())
    })?;

    Ok(())
}

#[derive(Debug)]
enum InputUpdate {
    Updated {
        current_rev: GitRev,
        latest_rev: GitRev,
        current_date: OffsetDateTime,
        latest_date: OffsetDateTime,
        diff_url: Option<String>,
    },
    Unchanged {
        rev: GitRev,
        date: OffsetDateTime,
    },
}

fn check_for_update(locked: &NodeLocked, original: &NodeOriginal) -> Result<InputUpdate> {
    let meta = flake_meta(&original.flake_ref())?;

    if locked.rev() == meta.revision {
        return Ok(InputUpdate::Unchanged {
            rev: locked.rev().into(),
            date: locked.last_modified(),
        });
    }

    let current_rev: GitRev = locked.rev().into();
    let latest_rev: GitRev = meta.revision.as_str().into();
    let diff_url = match locked {
        NodeLocked::Github { owner, repo, .. } => Some(format!(
            "https://github.com/{owner}/{repo}/compare/{}...{}",
            current_rev.short(),
            latest_rev.short(),
        )),
        // NOTE: Special case for nixpkgs tarballs
        NodeLocked::Tarball { rev, url, .. }
            if url.starts_with("https://releases.nixos.org/nixpkgs") =>
        {
            Some(format!(
                "https://github.com/nixos/nixpkgs/compare/{}...{}",
                current_rev.short(),
                latest_rev.short(),
            ))
        }
        _ => None,
    };

    Ok(InputUpdate::Updated {
        current_rev,
        latest_rev,
        current_date: locked.last_modified(),
        latest_date: meta.last_modified,
        diff_url,
    })
}

fn print_update(update: &InputUpdate) -> Result<()> {
    match update {
        InputUpdate::Updated {
            current_rev,
            latest_rev,
            current_date,
            latest_date,
            diff_url,
        } => {
            println!(
                " Current: {} ({})",
                current_rev.short(),
                current_date.format(DATE_FORMAT)?.dim(),
            );
            println!(
                " Latest:  {} ({})",
                latest_rev.short(),
                latest_date.format(DATE_FORMAT)?.dim(),
            );
            if let Some(diff_url) = diff_url {
                println!(" Diff:    {diff_url}");
            }
        }
        InputUpdate::Unchanged { rev, date } => {
            println!(
                " Current: {} ({})",
                rev.short(),
                date.format(DATE_FORMAT)?.dim(),
            );
        }
    }
    Ok(())
}
