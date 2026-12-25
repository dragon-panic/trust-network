//! Compare compile-once/reinstantiate with compile-once/keep-resident.
//! Both use the same reviewed core Wasm, limits and drawing transport.
//! Excludes rendering, validation, service calls and worker IPC.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Instant;
use tn_graphics::engine::Program;

const TURNS: usize = 240;
const SEED: i32 = 42;
const HANDLE: u32 = 1;

#[derive(Default)]
struct Samples {
    turns_ns: Vec<u128>,
    state_in: usize,
    state_out: usize,
    batches: usize,
}

impl Samples {
    fn report(mut self) -> Value {
        self.turns_ns.sort_unstable();
        let percentile = |p: usize| self.turns_ns[(TURNS * p).div_ceil(100) - 1];
        json!({
            "median_ns": percentile(50), "p95_ns": percentile(95),
            "input_bytes": 16 * TURNS,
            "state_in_bytes": self.state_in, "state_out_bytes": self.state_out,
            "batch_out_bytes": self.batches,
        })
    }
}

fn compare(program: &Program, figures: i32) -> Result<Value, String> {
    let start = Instant::now();
    let mut live = program.start()?;
    let (mut state, _) = live.step(0, figures, SEED, HANDLE)?;
    let initial_ns = start.elapsed().as_nanos();
    let mut fresh = Samples::default();
    let mut resident = Samples::default();

    // Interleave trials. Assert every batch and the final carried state
    // byte for byte outside the timed sections.
    for turn in 1..=TURNS {
        let start = Instant::now();
        let (next, expected) = {
            let mut guest = program.start()?;
            guest.restore(&state)?;
            guest.step(1, 1, 0, HANDLE)?
        };
        fresh.turns_ns.push(start.elapsed().as_nanos());
        fresh.state_in += state.len();
        fresh.state_out += next.len();
        fresh.batches += expected.len();
        state = next;

        let start = Instant::now();
        let (snapshot, batch) = if turn == TURNS {
            live.step(1, 1, 0, HANDLE)?
        } else {
            (Vec::new(), live.frame(1, 1, 0, HANDLE)?)
        };
        resident.turns_ns.push(start.elapsed().as_nanos());
        resident.state_out += snapshot.len();
        resident.batches += batch.len();
        if batch != expected || (turn == TURNS && state != snapshot) {
            return Err(format!("diverged at turn {turn} with {figures} figures"));
        }
    }
    Ok(json!({
        "figures": figures, "initial_ns": initial_ns, "turns": TURNS,
        "fresh": fresh.report(), "resident": resident.report(),
        "final_state_sha256": format!("{:x}", Sha256::digest(&state)),
    }))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: lifetime GAME.wasm [FIGURES ...]")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut counts = args
        .map(|s| s.parse::<i32>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    if counts.is_empty() {
        counts = vec![1, 100, 500];
    }
    let start = Instant::now();
    let app = Program::compile(&bytes)?;
    let compile_ns = start.elapsed().as_nanos();
    let cases = counts
        .into_iter()
        .map(|n| compare(&app, n))
        .collect::<Result<Vec<_>, _>>()?;
    let report = json!({
        "module_sha256": format!("{:x}", Sha256::digest(&bytes)),
        "seed": SEED, "compile_ns": compile_ns, "cases": cases,
    });
    println!("{report:#}");
    Ok(())
}
