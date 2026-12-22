//! A payload benchmark on A. Five continuously backlogged UDP senders share
//! one netem bottleneck. Media recovery is measured separately by the player.
use super::*;
use std::{
    collections::{HashSet, VecDeque},
    net::UdpSocket,
};
use transit::{
    Share,
    capacity::{Demand, Interval, schedule},
};

const SIZE: u64 = 1000;
const COUNT: usize = 5;
const QUEUE: usize = 128;
const SECONDS: usize = 2;
const ROUNDS: [(u64, bool); 3] = [(100, false), (100, true), (40, true)];
const BASE: u16 = 44448;

#[derive(Serialize, Deserialize)]
struct Sample {
    interval: Interval,
    sent: [u64; COUNT],
    oldest_ms: [u64; COUNT],
}
#[derive(Serialize, Deserialize)]
struct Report {
    rate: u64,
    priority: bool,
    samples: Vec<Sample>,
    player_hash: Address,
}
impl crypto::Statement for Report {
    const SCHEMA: &'static str = "lab/west-departures/1";
}

fn targets(pool: Id, grants: [Id; COUNT], second: u64, rate: u64) -> Result<Interval> {
    let terms = Share {
        floor_bps: 10_000_000,
        ceiling_bps: 100_000_000,
        weight: 1,
    };
    // Leave six percent for the application header, IP, UDP and link framing.
    schedule(
        pool,
        second,
        rate * 940_000,
        grants.map(|grant| Demand {
            grant,
            terms,
            queued_bytes: 12_500_000,
            backlogged: true,
            oldest_ms: 0,
        }),
    )
}

fn sender(
    index: usize,
    round: u8,
    priority: bool,
    quota: u64,
    start: Instant,
    payload: [u8; SIZE as usize],
) -> Result<[(u64, u64); SECONDS]> {
    let socket = UdpSocket::bind(("10.77.1.2", BASE + index as u16))?;
    socket.connect(("10.77.1.1", BASE))?;
    let limit = quota / SIZE;
    let mut samples = [(0, 0); SECONDS];
    let mut queue = VecDeque::from([start; QUEUE]);
    let mut packet = [0; SIZE as usize + 8];
    packet[0] = round;
    packet[1] = index as u8;
    packet[8..].copy_from_slice(&payload);
    let mut sequence = 0u32;
    let mut balance = 0;
    let video = if priority {
        1500.min(limit)
    } else {
        limit / 10
    };
    for (second, (sent, age)) in samples.iter_mut().enumerate() {
        let begin = start + Duration::from_secs(second as u64);
        let end = begin + Duration::from_secs(1);
        for ordinal in 0..limit {
            let ready = begin + Duration::from_nanos(ordinal * 1_000_000_000 / limit);
            thread::sleep(ready.saturating_duration_since(Instant::now()));
            if Instant::now() >= end {
                break;
            }
            // Only workshop zero has a player. Its nine restore streams
            // consume the remaining opportunities in round-robin order.
            balance += video;
            packet[2] = if index == 0 && balance >= limit {
                balance -= limit;
                0
            } else {
                1 + (sequence % 9) as u8
            };
            packet[3] = second as u8;
            packet[4..8].copy_from_slice(&sequence.to_be_bytes());
            let queued = queue.pop_front().unwrap();
            ensure!(socket.send(&packet)? == packet.len());
            *age = (*age).max(queued.elapsed().as_millis() as u64);
            *sent += SIZE;
            sequence += 1;
            queue.push_back(Instant::now());
        }
    }
    Ok(samples)
}

fn relay() -> Result<()> {
    let owner = Wallet::new()?;
    let pool = Id::new()?;
    write((owner.credential(), pool))?;
    let mut grants = [Id::new()?, Id::new()?, Id::new()?, Id::new()?, Id::new()?];
    grants.sort();
    for (round, expected) in ROUNDS.into_iter().enumerate() {
        let (rate, priority): (u64, bool) = read()?;
        ensure!((rate, priority) == expected);
        let payload = crypto::random::<1000>()?;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let second = (clock + Duration::from_millis(100)).as_secs() + 1;
        let start = Instant::now() + (Duration::from_secs(second) - clock);
        let mut samples = (0..SECONDS)
            .map(|offset| {
                Ok(Sample {
                    interval: targets(pool, grants, second + offset as u64, rate)?,
                    sent: [0; COUNT],
                    oldest_ms: [0; COUNT],
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut workers = vec![];
        for (index, row) in samples[0].interval.departures.iter().enumerate() {
            let quota = row.payload_bytes;
            workers.push(thread::spawn(move || {
                sender(index, round as u8, priority, quota, start, payload)
            }));
        }
        for (index, worker) in workers.into_iter().enumerate() {
            for (sample, (sent, age)) in samples.iter_mut().zip(worker.join().unwrap()?) {
                sample.sent[index] = sent;
                sample.oldest_ms[index] = age;
            }
        }
        let report = Report {
            rate,
            priority,
            samples,
            player_hash: Address::of(&payload),
        };
        write(owner.sign(report)?)?;
    }
    Ok(())
}

struct Arrivals {
    bytes: [[u64; COUNT]; SECONDS],
    player: Vec<(Duration, Address)>,
    seen: HashSet<(u8, u32)>,
}

fn receive(socket: UdpSocket, round: u8) -> Result<Arrivals> {
    let mut result = Arrivals {
        bytes: [[0; COUNT]; SECONDS],
        player: vec![],
        seen: HashSet::new(),
    };
    socket.set_read_timeout(Some(Duration::from_secs(4)))?;
    let mut first = None;
    loop {
        let mut packet = [0; SIZE as usize + 9];
        let (n, source) = match socket.recv_from(&mut packet) {
            Ok(item) => item,
            Err(e)
                if first.is_some()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                break;
            }
            Err(e) => return Err(e.into()),
        };
        let instant = Instant::now();
        if first.is_none() {
            first = Some(instant);
            socket.set_read_timeout(Some(Duration::from_millis(150)))?;
        }
        let workshop = packet[1] as usize;
        let second = packet[3] as usize;
        ensure!(
            source.ip() == std::net::Ipv4Addr::new(10, 77, 1, 2)
                && source.port() == BASE + workshop as u16
                && n == packet.len() - 1
                && packet[0] == round
                && workshop < COUNT
                && second < SECONDS
        );
        let sequence = u32::from_be_bytes(packet[4..8].try_into()?);
        if result.seen.insert((workshop as u8, sequence)) {
            result.bytes[second][workshop] += SIZE;
            if workshop == 0 && packet[2] == 0 {
                result.player.push((
                    instant.duration_since(first.unwrap()),
                    Address::of(&packet[8..n]),
                ));
            }
        }
    }
    Ok(result)
}

fn laptop() -> Result<()> {
    let (issuer, pool): (Credential, Id) = read()?;
    for (round, expected) in ROUNDS.into_iter().enumerate() {
        let pair: (u64, bool) = read()?;
        ensure!(pair == expected);
        let socket = UdpSocket::bind(("10.77.1.1", BASE))?;
        let listener = thread::spawn(move || receive(socket, round as u8));
        write("listening")?;
        let evidence: Signed<Report> = read()?;
        evidence.verify(issuer)?;
        let arrivals = listener.join().unwrap()?;
        let report = evidence.body;
        ensure!((report.rate, report.priority) == expected && report.samples.len() == SECONDS);
        let mut sent = [0; COUNT];
        let mut received = [0; COUNT];
        let mut misses = 0;
        let mut oldest_ms = [0; COUNT];
        for (second, sample) in report.samples.iter().enumerate() {
            ensure!(sample.interval.pool == pool && sample.interval.departures.len() == COUNT);
            if second > 0 {
                ensure!(
                    report.samples[second - 1]
                        .interval
                        .gap_before(&sample.interval)?
                        == 0
                );
            }
            for (i, d) in sample.interval.departures.iter().enumerate() {
                let payload = sample.sent[i];
                ensure!(payload <= d.payload_bytes && payload > d.payload_bytes * 9 / 10);
                if payload * 8 < d.demand.terms.floor_bps {
                    misses += 1;
                }
                sent[i] += payload;
                received[i] += arrivals.bytes[second][i];
                oldest_ms[i] = oldest_ms[i].max(sample.oldest_ms[i]);
            }
        }
        ensure!((0..COUNT).all(|i| received[i] <= sent[i] && received[i] > sent[i] * 9 / 10));
        ensure!(
            arrivals
                .player
                .iter()
                .all(|(_, h)| *h == report.player_hash)
        );
        // A 12 Mbps sink consumes 150 kB per 100 ms. Keep up to one
        // tick of initial buffering. Count missed deadlines independently.
        let mut playback = arrivals.player.iter().peekable();
        let mut buffered = 0;
        let mut stalls = 0;
        for tick in 1..=SECONDS * 10 {
            while playback
                .next_if(|(time, _)| *time < Duration::from_millis(100 * tick as u64))
                .is_some()
            {
                buffered += SIZE;
            }
            if buffered < 150_000 {
                stalls += 1;
            }
            buffered = buffered.saturating_sub(150_000);
        }
        let verified = arrivals.player.len() as u64 * SIZE;
        write(
            serde_json::json!({"sent":sent,"received":received,"verified":verified,
            "player":verified*8/SECONDS as u64,"stalls":stalls,"seconds":SECONDS,
            "oldest_ms":oldest_ms,"misses":misses,"samples":SECONDS*COUNT,
            "peak_queue":QUEUE*SIZE as usize*COUNT}),
        )?;
    }
    Ok(())
}

pub fn run(role: &str) -> Result<()> {
    match role {
        "laptop" => laptop(),
        "relay" => relay(),
        _ => anyhow::bail!("unknown benchmark role"),
    }
}
