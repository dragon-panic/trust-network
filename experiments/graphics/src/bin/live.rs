//! Private synchronous link to the local display, one outstanding frame.
//! A generation must accompany each input including host actions.
use serde_json::json;
use std::io::{self, BufRead, Read, Write};
use tn_graphics::{
    package::read,
    session::{Focus, Session},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pkg = read(std::env::args().nth(1).ok_or("live PACKAGE")?, 2 << 20)?;
    let mut session = Session::new(&pkg, 1, "Mira", "trial")?;
    session.activate()?;
    session.initialize(100, 42)?;
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut slot = None;
    let mut ticket = 0u64;
    writeln!(out, "{}", session.view())?;
    loop {
        ticket += 1;
        let bytes = session.present().unwrap_or_default();
        writeln!(
            out,
            "{}",
            json!({"ticket":ticket,"length":bytes.len(),"ticks":session.scheduled(),
            "review":session.focus()==Focus::Review,"background":session.focus()==Focus::Background,
            "paused":session.paused(),"saved":slot.is_some()})
        )?;
        out.write_all(&bytes)?;
        out.flush()?;
        let mut line = String::new();
        if input.by_ref().take(256).read_line(&mut line)? == 0 {
            break;
        }
        if !line.ends_with('\n') {
            return Err("overlong event".into());
        }
        let (reply, event, a, b, w, h): (u64, String, i32, i32, i32, i32) =
            serde_json::from_str(&line)?;
        if reply != ticket {
            continue;
        }
        let t = session.ticket();
        match (session.focus(), event.as_str()) {
            (_, "exit") => break,
            (Focus::Active, "tick") => session.elapsed(a.clamp(0, 66) as u32)?,
            (Focus::Active, "pan") => session.key(t, Some(a))?,
            (Focus::Active, "pointer-up") => session.pointer_up(t)?,
            (Focus::Active, "release") => session.key(t, None)?,
            (Focus::Active, "pointer") => {
                if let Err(e) = session.pointer(t, [a, b], [w, h])
                    && e != "outside area"
                {
                    return Err(e.into());
                }
            }
            (Focus::Active, "choose") => session.choice(t, a as usize)?,
            (Focus::Active, "pause") => session.pause(t)?,
            (Focus::Active, "save") => session.suspend(Focus::Review),
            (Focus::Active, "blur") => session.suspend(Focus::Background),
            (Focus::Background, "focus") => {
                session.activate()?;
            }
            (Focus::Review, "allow" | "deny") => {
                session.decide(t, event == "allow", &mut slot)?;
                session.activate()?;
            }
            _ => {}
        }
    }
    Ok(())
}
