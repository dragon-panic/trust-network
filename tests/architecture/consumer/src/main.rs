//! An independent consumer using only an attachment, its wallet and a transport command.
use std::{env, fs};
use trust_network::{Attachment, Pattern, Result, Wallet, with_channel};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let pins = Attachment::from_json(&fs::read(args.next().expect("public attachment"))?)?;
    let actor = Wallet::from_json(&fs::read(args.next().expect("client wallet"))?)?;
    let peer: Vec<_> = args.collect();
    let answer: i64 = with_channel(
        &peer,
        pins.role("network")?.id,
        &actor,
        pins.role("calculator")?,
        |channel| channel.call(Pattern::Query, &(19_i64, 23_i64)),
    )?;
    assert_eq!(answer, 42);
    println!("{answer}");
    Ok(())
}
