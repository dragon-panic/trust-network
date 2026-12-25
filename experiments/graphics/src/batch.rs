//! Decode the whole frame before touching the displayed pixels.
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const MAX_BATCH: usize = 65536;
const MAX_WORK: usize = 8_000_000;
const MAX_COMMANDS: usize = 4096;
type Color = [u8; 4];
type Bounds = [i32; 4]; // half-open edges

#[derive(Serialize)]
pub struct Image {
    id: u32,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Image {
    pub fn load(
        id: u32,
        width: usize,
        height: usize,
        rgba: Vec<u8>,
        hash: &[u8],
    ) -> Result<Self, &'static str> {
        if id == 0
            || !(1..=256).contains(&width)
            || !(1..=256).contains(&height)
            || rgba.len() != width * height * 4
            || &Sha256::digest(&rgba)[..] != hash
        {
            return Err("bad asset");
        }
        Ok(Self {
            id,
            width,
            height,
            rgba,
        })
    }
}

// Serialize the normalized operations for comparison displays, never guest input.
#[derive(Debug, Clone, Copy)]
enum Command {
    Clear(Color),
    Rect(i32, i32, i32, i32, Color),
    Sprite(u32, i32, i32, i32, i32, bool),
    Clip(i32, i32, i32, i32),
    Pop,
    Line(i32, i32, i32, i32, Color),
}
use Command::*;

impl Serialize for Command {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Clear(c) => ("clear", c).serialize(s),
            Rect(x, y, w, h, c) => ("rect", x, y, w, h, c).serialize(s),
            Sprite(id, x, y, w, h, f) => ("sprite", id, x, y, w, h, f).serialize(s),
            Clip(x, y, w, h) => ("clip", x, y, w, h).serialize(s),
            Pop => ("pop",).serialize(s),
            Line(x, y, u, v, c) => ("line", x, y, u, v, c).serialize(s),
        }
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (head, rest) = self.0.split_at_checked(N).ok_or("truncated")?;
        self.0 = rest;
        Ok(head.try_into().unwrap())
    }
    fn point(&mut self) -> Result<i32, &'static str> {
        let x = f32::from_le_bytes(self.bytes()?);
        if x.abs() <= 4096. && x.fract() == 0. {
            Ok(x as i32)
        } else {
            Err("bad coordinate")
        }
    }
}

#[derive(Serialize)]
pub struct Frame<'a> {
    width: usize,
    height: usize,
    images: &'a [Image],
    commands: Vec<Command>,
}

impl<'a> Frame<'a> {
    pub fn decode(
        bytes: &[u8],
        width: usize,
        height: usize,
        images: &'a [Image],
    ) -> Result<Self, &'static str> {
        if bytes.len() > MAX_BATCH
            || !(1..=1280).contains(&width)
            || !(1..=720).contains(&height)
            || images.len() > 1
        {
            return Err("frame limits");
        }
        let mut r = Reader(bytes);
        if r.bytes::<4>()? != *b"GFX1" || u32::from_le_bytes(r.bytes()?) as usize != r.0.len() {
            return Err("bad header");
        }
        let mut commands = Vec::new();
        let mut depth = 0;
        let mut work = MAX_WORK;
        while !r.0.is_empty() {
            let [op] = r.bytes()?;
            if (op == 0) != commands.is_empty() {
                return Err("expected one initial clear");
            }
            let (command, cost) = match op {
                0 => {
                    let c: Color = r.bytes()?;
                    if c[3] != 255 {
                        return Err("nonopaque clear");
                    }
                    (Clear(c), width * height)
                }
                1..=3 => {
                    let (x, y, w, h) = (r.point()?, r.point()?, r.point()?, r.point()?);
                    if w <= 0 || h <= 0 {
                        return Err("empty rectangle");
                    }
                    let area = (w * h) as usize;
                    match op {
                        1 => (Rect(x, y, w, h, r.bytes()?), area),
                        2 => {
                            let id = u32::from_le_bytes(r.bytes()?);
                            let [flip] = r.bytes()?;
                            if flip > 1 || !images.iter().any(|i| i.id == id) {
                                return Err("bad sprite");
                            }
                            (Sprite(id, x, y, w, h, flip == 1), area)
                        }
                        _ => {
                            depth += 1;
                            if depth > 8 {
                                return Err("clip depth");
                            }
                            (Clip(x, y, w, h), 1)
                        }
                    }
                }
                4 if depth > 0 => {
                    depth -= 1;
                    (Pop, 1)
                }
                5 => {
                    let (x, y, u, v) = (r.point()?, r.point()?, r.point()?, r.point()?);
                    (
                        Line(x, y, u, v, r.bytes()?),
                        1 + (x - u).abs().max((y - v).abs()) as usize,
                    )
                }
                _ => return Err("unknown command or unmatched pop"),
            };
            work = work.checked_sub(cost).ok_or("work limit")?;
            if commands.len() == MAX_COMMANDS {
                return Err("command count");
            }
            commands.push(command);
        }
        if depth != 0 || commands.is_empty() {
            return Err("incomplete frame");
        }
        Ok(Self {
            width,
            height,
            images,
            commands,
        })
    }

    pub fn paint(&self) -> Vec<u8> {
        let mut pixels = vec![0; self.width * self.height * 4];
        let mut clips = vec![[0, 0, self.width as i32, self.height as i32]];
        for &cmd in &self.commands {
            let clip = *clips.last().unwrap();
            match cmd {
                Clear(c) => {
                    for p in pixels.as_chunks_mut::<4>().0 {
                        p.copy_from_slice(&c);
                    }
                }
                Clip(x, y, w, h) => clips.push(intersect(clip, x, y, w, h)),
                Pop => {
                    clips.pop();
                }
                Rect(x, y, w, h, _) | Sprite(_, x, y, w, h, _) => {
                    let [left, top, right, bottom] = intersect(clip, x, y, w, h);
                    if right <= left {
                        continue;
                    }
                    for row in top..bottom {
                        let offset = row as usize * self.width;
                        let start = (offset + left as usize) * 4;
                        let end = (offset + right as usize) * 4;
                        let span = pixels[start..end].as_chunks_mut::<4>().0;
                        if let Sprite(_, _, _, _, _, flip) = cmd {
                            let image = &self.images[0];
                            let sy = (2 * (row - y) + 1) as usize * image.height / (2 * h) as usize;
                            for (col, p) in (left..right).zip(span) {
                                let sx =
                                    (2 * (col - x) + 1) as usize * image.width / (2 * w) as usize;
                                let sx = if flip { image.width - 1 - sx } else { sx };
                                let pos = 4 * (sy * image.width + sx);
                                over(p, image.rgba[pos..pos + 4].try_into().unwrap());
                            }
                        } else if let Rect(_, _, _, _, c) = cmd {
                            if c[3] == 255 {
                                for p in span {
                                    p.copy_from_slice(&c);
                                }
                            } else {
                                for p in span {
                                    over(p, c);
                                }
                            }
                        }
                    }
                }
                Line(mut x, mut y, u, v, c) => {
                    let dx = (u - x).abs();
                    let dy = -(v - y).abs();
                    let mut err = dx + dy;
                    loop {
                        if (clip[0]..clip[2]).contains(&x) && (clip[1]..clip[3]).contains(&y) {
                            let pos = (y as usize * self.width + x as usize) * 4;
                            over(&mut pixels[pos..pos + 4], c);
                        }
                        if x == u && y == v {
                            break;
                        }
                        let e = 2 * err;
                        if e >= dy {
                            err += dy;
                            x += (u - x).signum();
                        }
                        if e <= dx {
                            err += dx;
                            y += (v - y).signum();
                        }
                    }
                }
            }
        }
        pixels
    }
}
fn intersect(c: Bounds, x: i32, y: i32, w: i32, h: i32) -> Bounds {
    [
        x.max(c[0]),
        y.max(c[1]),
        (x + w).min(c[2]),
        (y + h).min(c[3]),
    ]
}
fn over(dst: &mut [u8], src: Color) {
    let a = src[3] as u32;
    for i in 0..3 {
        dst[i] = ((src[i] as u32 * a + dst[i] as u32 * (255 - a) + 127) / 255) as u8;
    }
}
