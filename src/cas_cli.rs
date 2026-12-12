//! Local indexed-object commands, shared with the participant workflow.
use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use std::{fs::File, io, path::PathBuf};
use trust_internet::{
    cas::{self, Blocks, Child, Mode},
    reader::load,
    store::atomic_write,
};

#[derive(Subcommand)]
pub enum Command {
    /// Write Kerux v1 ciphertext blocks and export a private root share after all writes succeed.
    Pack {
        file: PathBuf,
        blocks: PathBuf,
        share: PathBuf,
        #[arg(long, value_enum, default_value = "large")]
        mode: Mode,
    },
    /// Build a private composite from child shares and their declared lengths.
    Compose {
        blocks: PathBuf,
        share: PathBuf,
        #[arg(required = true)]
        children: Vec<PathBuf>,
        #[arg(long, value_enum, default_value = "large")]
        mode: Mode,
    },
    /// Verify a full file or a byte range to stdout. Print transfer counts on stderr.
    Read {
        blocks: PathBuf,
        share: PathBuf,
        #[arg(long, default_value_t = 0)]
        start: u64,
        #[arg(long)]
        length: Option<u64>,
    },
}
impl Command {
    pub fn run(self) -> Result<()> {
        match self {
            Self::Pack {
                file,
                blocks,
                share,
                mode,
            } => {
                ensure!(!share.try_exists()?, "share output already exists");
                let input = File::open(file)?;
                let logical_bytes = input.metadata()?.len();
                let store = Blocks::at(&blocks);
                let (root, stats) =
                    cas::pack(input, logical_bytes, &[], mode, |a, b| store.put(a, b))?;
                atomic_write(
                    &share,
                    &serde_json::to_vec(&Child {
                        share: root,
                        logical_bytes,
                    })?,
                )?;
                println!("{}", serde_json::to_string(&stats)?);
            }
            Self::Compose {
                blocks,
                share,
                children,
                mode,
            } => {
                ensure!(!share.try_exists()?, "share output already exists");
                let children: Vec<Child> =
                    children.iter().map(|p| load(p)).collect::<Result<_>>()?;
                let logical_bytes = children.iter().try_fold(0u64, |a, c| {
                    a.checked_add(c.logical_bytes)
                        .context("composite length overflow")
                })?;
                let store = Blocks::at(&blocks);
                let (root, stats) = cas::compose(&children, &[], mode, |a, b| store.put(a, b))?;
                atomic_write(
                    &share,
                    &serde_json::to_vec(&Child {
                        share: root,
                        logical_bytes,
                    })?,
                )?;
                println!("{}", serde_json::to_string(&stats)?);
            }
            Self::Read {
                blocks,
                share,
                start,
                length,
            } => {
                let child: Child = load(&share)?;
                let end = match length {
                    Some(n) => start.checked_add(n).context("range overflow")?,
                    None => child.logical_bytes,
                };
                let store = Blocks::at(&blocks);
                let stats =
                    cas::read_child(&child, start..end, |a| store.get(a), io::stdout().lock())?;
                eprintln!("{}", serde_json::to_string(&stats)?);
            }
        }
        Ok(())
    }
}
