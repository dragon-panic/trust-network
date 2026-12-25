#[path = "../../activity_review.rs"]
mod activity_review;
mod desktop;
#[cfg(feature = "test-interrupt")]
mod form_trial;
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
    if args.next_if(|arg| arg == "test-form").is_some() {
        return form_trial::run();
    }
    #[cfg(feature = "test-interrupt")]
    if args.next_if(|arg| arg == "test-subscription").is_some() {
        let sessions = serde_json::from_reader(io::stdin())?;
        println!(
            "{}",
            subscription_trial::run(sessions).map_err(io::Error::other)?
        );
        return Ok(());
    }
    if let Some(command) = args.next_if(|arg| arg == "publisher" || arg == "dev") {
        let dev = command == "dev";
        let args = args
            .map(|s| {
                s.into_string()
                    .map_err(|_| io::Error::other("expected UTF-8 signing arguments"))
            })
            .collect::<io::Result<Vec<_>>>()?;
        if args.is_empty() || args == ["--help"] || args == ["-h"] {
            println!(
                "{}",
                if dev {
                    desktop::publisher::DEV_USAGE
                } else {
                    desktop::publisher::USAGE
                }
            );
        } else {
            let reply = if dev {
                desktop::publisher::developer(&args)
            } else {
                desktop::publisher::run(&args)
            };
            println!("{}", reply.map_err(io::Error::other)?);
        }
        return Ok(());
    }
    if args.next_if(|arg| arg == "app").is_some() {
        let mut options = vec![];
        while args
            .peek()
            .is_some_and(|a| a.to_string_lossy().starts_with('-'))
        {
            let flag = args.next().unwrap();
            match flag.to_str() {
                Some("-h" | "--help") => {
                    println!("{}", desktop::management::USAGE);
                    return Ok(());
                }
                Some("--profile" | "--network" | "--supplier" | "--quota") => {
                    options.push(flag);
                    options.push(
                        args.next()
                            .ok_or_else(|| io::Error::other(desktop::management::USAGE))?,
                    );
                }
                Some("--offline" | "--different" | "--line" | "--tui" | "--gui") => {
                    options.push(flag)
                }
                _ => return Err(io::Error::other(desktop::management::USAGE)),
            }
        }
        options.push("--app-command".into());
        return desktop::run(options.into_iter().chain(args), tty);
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
        println!("{}", desktop::A2UI_USAGE);
        println!("{}", desktop::language::USAGE);
        println!("{}", desktop::publisher::DEV_USAGE);
        println!("{}", desktop::publisher::USAGE);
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
