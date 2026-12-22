mod desktop;
mod media;
mod release;
mod terminal;
use local_storage as storage;
use std::io::{self, IsTerminal};

fn main() -> io::Result<()> {
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|arg| arg == "releases").is_some() {
        return desktop::releases::run(args);
    }
    if args.next_if(|arg| arg == "--help" || arg == "-h").is_some() {
        println!("{}\n{}", desktop::USAGE, desktop::releases::USAGE);
        return Ok(());
    }
    desktop::run(args, tty)
}
