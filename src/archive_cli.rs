//! Archive commands run without claiming terminal modes or changing the current world.
use crate::{app::App, named_archives};
use anyhow::{anyhow, bail, Result};
use std::{ffi::OsString, path::Path};

const DIR: &str = "memory/chronicle/archives";
const USAGE: &str = "Usage: symbiote [--benchmark SEED POPULATION STEPS | --benchmark-reference SEED POPULATION STEPS | --seed U64 | archive list | archive history [NAME] | archive save NAME | archive open NAME | archive import NAME SOURCE | archive export NAME DESTINATION]\nSeeded and named-archive sessions are read-only; the default world is never replaced.";

pub enum Launch {
    Default,
    Seed(u64),
    Named(Box<App>),
}

fn text(arg: &OsString) -> Result<&str> {
    arg.to_str()
        .ok_or_else(|| anyhow!("archive commands and names must be valid UTF-8"))
}

pub fn dispatch(args: &[OsString]) -> Result<Option<Launch>> {
    match args {
        [] => return Ok(Some(Launch::Default)),
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return Ok(None);
        }
        [flag, seed, population, steps]
            if flag == "--benchmark" || flag == "--benchmark-reference" =>
        {
            crate::velocity_profile::run(
                text(seed)?.parse()?,
                text(population)?.parse()?,
                text(steps)?.parse()?,
                flag == "--benchmark-reference",
            )?;
            return Ok(None);
        }
        [flag, value] if flag == "--seed" => {
            let seed = text(value)?.parse::<u64>()?;
            return Ok(Some(Launch::Seed(seed)));
        }
        [head, sub, rest @ ..] if head == "archive" => {
            let root = Path::new(DIR);
            match (text(sub)?, rest) {
                ("list", []) => {
                    for label in named_archives::list(root)? {
                        println!("{label}");
                    }
                }
                ("history", []) => App::print_current_history()?,
                ("history", [label]) => {
                    let label = text(label)?;
                    let loaded = named_archives::load(root, label, App::open_archive_bytes)?
                        .ok_or_else(|| anyhow!("archive {label:?} was not found"))?;
                    for warning in loaded.warnings {
                        eprintln!("{warning}");
                    }
                    loaded.value.print_history()?;
                }
                ("save", [label]) => {
                    let bytes = App::current_archive_bytes()?;
                    let path =
                        named_archives::create(root, text(label)?, &bytes, App::verify_archive)?;
                    println!("Archived current save as {}.", path.display());
                }
                ("open", [label]) => {
                    let label = text(label)?;
                    let loaded = named_archives::load(root, label, App::open_archive_bytes)?
                        .ok_or_else(|| anyhow!("archive {label:?} was not found"))?;
                    for warning in loaded.warnings {
                        eprintln!("{warning}");
                    }
                    return Ok(Some(Launch::Named(Box::new(loaded.value))));
                }
                ("import", [label, source]) => {
                    let path = named_archives::import(
                        root,
                        text(label)?,
                        Path::new(source),
                        App::verify_archive,
                    )?;
                    println!("Imported archive {}.", path.display());
                }
                ("export", [label, destination]) => {
                    named_archives::export(
                        root,
                        text(label)?,
                        Path::new(destination),
                        App::verify_archive,
                    )?;
                    println!("Exported archive.");
                }
                _ => bail!("{USAGE}"),
            }
        }
        _ => bail!("{USAGE}"),
    }
    Ok(None)
}
