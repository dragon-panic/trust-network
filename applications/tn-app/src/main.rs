#[path = "../../activity_review.rs"]
mod activity_review;
mod desktop;
mod media;
mod release;
mod retained;
#[cfg(any(test, feature = "test-interrupt"))]
mod subscription_trial;
mod terminal;
use local_storage as storage;
use std::io::{self, IsTerminal};

fn main() -> io::Result<()> {
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(feature = "test-interrupt")]
    if args.next_if(|arg| arg == "test-subscription").is_some() {
        let sessions = serde_json::from_reader(io::stdin())?;
        println!(
            "{}",
            subscription_trial::run(sessions).map_err(io::Error::other)?
        );
        return Ok(());
    }
    if args.next_if(|arg| arg == "catalog").is_some() {
        let args = args
            .map(|arg| {
                arg.into_string()
                    .map_err(|_| io::Error::other("invalid catalog argument"))
            })
            .collect::<io::Result<Vec<_>>>()?;
        return desktop::language::run(&args).map_err(io::Error::other);
    }
    if args.next_if(|arg| arg == "rules").is_some() {
        return desktop::manage(&args.collect::<Vec<_>>()).map_err(io::Error::other);
    }
    if args.next_if(|arg| arg == "review").is_some() {
        return activity_review::run(&args.collect::<Vec<_>>()).map_err(io::Error::other);
    }
    if args.next_if(|arg| arg == "retained").is_some() {
        return retained::run(&args.collect::<Vec<_>>()).map_err(io::Error::other);
    }
    if args.next_if(|arg| arg == "releases").is_some() {
        return desktop::releases::run(args);
    }
    if args.next_if(|arg| arg == "--help" || arg == "-h").is_some() {
        println!("{}", desktop::language::USAGE);
        println!(
            "{}\n{}\ntn-app {}\n{}\ntn-app rules PROFILE [block-provider RULE | ask RULE | until RULE SECONDS | preview RULE REPORT]",
            desktop::USAGE,
            desktop::releases::USAGE,
            activity_review::USAGE,
            retained::USAGE
        );
        return Ok(());
    }
    desktop::run(args, tty)
}
