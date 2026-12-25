//! Disposable, deliberately incompatible with installed .tnapp packages.
use crate::{batch::Image, engine::Program};
use ed25519_dalek::{Signature, Signer, SigningKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub required: Vec<String>,
    pub optional: Vec<String>,
    pub width: usize,
    pub height: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<crate::media::Media>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    options: Options,
    view: Value,
    sha256: [u8; 32],
    image: [u8; 32],
    module_bytes: usize,
}

pub fn read(path: impl AsRef<Path>, max: usize) -> Result<Vec<u8>, String> {
    let mut v = Vec::new();
    File::open(path)
        .and_then(|f| f.take(max as u64 + 1).read_to_end(&mut v))
        .map_err(|e| e.to_string())?;
    if v.len() > max {
        return Err("oversized input".into());
    }
    Ok(v)
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
const DOMAIN: &[u8] = b"TN-GRAPHICS-TRIAL-1\0";
// Public fixture seed. This authenticates no publisher.
const SEED: &[u8; 32] = &[42; 32];

pub fn sign(options: Options, view: Value, wasm: &[u8], rgba: &[u8]) -> Vec<u8> {
    let manifest = Manifest {
        options,
        view,
        sha256: Sha256::digest(wasm).into(),
        image: Sha256::digest(rgba).into(),
        module_bytes: wasm.len(),
    };
    let json = serde_json::to_vec(&manifest).unwrap();
    let data = [
        DOMAIN,
        &(json.len() as u32).to_le_bytes(),
        &json,
        wasm,
        rgba,
    ]
    .concat();
    let signature = SigningKey::from_bytes(SEED).sign(&data);
    [&signature.to_bytes()[..], &data].concat()
}

pub struct Area {
    pub size: [usize; 2],
    pub choices: Vec<String>,
    pub view: Value,
}

fn size(node: &Value, key: &str, limit: u64) -> Result<usize, String> {
    node[key]
        .as_u64()
        .filter(|x| (1..=limit).contains(x))
        .map(|x| x as usize)
        .ok_or(format!("unsupported {key}"))
}

pub fn area(view: Value) -> Result<Area, String> {
    let form = &view["createSurface"];
    let nodes = form["components"].as_array().ok_or("missing components")?;
    if view.as_object().is_none_or(|o| o.len() != 2)
        || form.as_object().is_none_or(|o| o.len() != 5)
        || form["surfaceId"]
            .as_str()
            .is_none_or(|s| s.is_empty() || s.len() > 64)
        || view["version"] != "1.0"
        || form["catalogId"] != "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"
        || form["sendDataModel"] != false
        || form["dataModel"] != serde_json::json!({})
        || nodes.len() < 6
        || nodes[0]["component"] != "Column"
        || nodes[1]["component"] != "Text"
        || nodes[3]["component"] != "List"
    {
        return Err("unsupported form".into());
    }
    let mut ids = std::collections::HashSet::new();
    for n in nodes {
        let fields = match n["component"].as_str() {
            Some("Column" | "List" | "Text") => 3,
            Some("DrawingArea") => 8,
            Some("Button") => 4,
            _ => return Err("unknown component".into()),
        };
        if n.as_object().is_none_or(|o| o.len() != fields) {
            return Err("unexpected property".into());
        }
        let id = n["id"].as_str().ok_or("id")?;
        if id.is_empty()
            || id.len() > 64
            || !ids.insert(id)
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("bad id".into());
        }
        if n["component"] == "Text"
            && n["text"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty() || s.len() > 4096)
        {
            return Err("invalid label".into());
        }
    }
    let d = &nodes[2];
    let choices: Vec<String> =
        serde_json::from_value(d["companionActions"].clone()).map_err(|_| "actions")?;
    if d["component"] != "DrawingArea"
        || d["@catalogId"] != "urn:trust-network:a2ui:drawing:1"
        || d["scaling"] != "contain"
        || d["id"] == form["surfaceId"]
        || d["@accessibility"].as_object().is_none_or(|o| o.len() != 2)
        || ["label", "description"].iter().any(|k| {
            d["@accessibility"][k]
                .as_str()
                .is_none_or(|s| s.trim().is_empty() || s.len() > 4096)
        })
        || nodes[0]["children"] != serde_json::json!([nodes[1]["id"], d["id"], nodes[3]["id"]])
        || nodes[3]["children"] != d["companionActions"]
        || !(1..=64).contains(&choices.len())
        || nodes.len() != 4 + 2 * choices.len()
    {
        return Err("bad drawing area".into());
    }
    for (pair, key) in nodes[4..].as_chunks::<2>().0.iter().zip(&choices) {
        if pair[0]["id"] != *key
            || pair[0]["component"] != "Button"
            || pair[0]["child"] != pair[1]["id"]
            || pair[1]["component"] != "Text"
            || pair[0]["action"] != serde_json::json!({"event":{"name":"select","context":{}}})
        {
            return Err("invalid companion".into());
        }
    }
    Ok(Area {
        size: [
            size(d, "logicalWidth", 1280)?,
            size(d, "logicalHeight", 720)?,
        ],
        choices,
        view,
    })
}

pub struct Installed {
    pub area: Area,
    pub program: Program,
    pub image: Vec<Image>,
    pub release: String,
    pub features: Vec<String>,
    pub media: Vec<crate::media::Media>,
}

pub enum Admission {
    Graphics(Installed),
    Text(Vec<String>),
}
pub fn install(pkg: &[u8], support: &[&str], handle: u32) -> Result<Admission, String> {
    if pkg.len() > 2 << 20 {
        return Err("package limit".into());
    }
    let (sig, data) = pkg.split_at_checked(64).ok_or("short package")?;
    SigningKey::from_bytes(SEED)
        .verifying_key()
        .verify_strict(data, &Signature::from_slice(sig).map_err(|_| "signature")?)
        .map_err(|_| "signature")?;
    let data = data.strip_prefix(DOMAIN).ok_or("unknown package")?;
    let (len, rest) = data.split_at_checked(4).ok_or("length")?;
    let len = u32::from_le_bytes(len.try_into().unwrap()) as usize;
    if len > 65536 {
        return Err("declaration limit".into());
    }
    let (json, body) = rest.split_at_checked(len).ok_or("manifest")?;
    let m: Manifest = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let (wasm, rgba) = body.split_at_checked(m.module_bytes).ok_or("length")?;
    if Sha256::digest(wasm)[..] != m.sha256 {
        return Err("digest".into());
    }
    let area = area(m.view)?;
    let o = m.options;
    let mut names = std::collections::HashSet::new();
    if o.required
        .iter()
        .chain(&o.optional)
        .any(|name| !names.insert(name))
    {
        return Err("duplicate feature".into());
    }
    if o.media.len() > 4
        || o.media
            .iter()
            .any(|m| !names.contains(&m.feature) || !m.valid())
    {
        return Err("bad media description".into());
    }
    for f in &o.required {
        if !support.contains(&f.as_str()) {
            return Err(format!("Choose a display with {f} support"));
        }
    }
    let features: Vec<_> = o
        .required
        .into_iter()
        .chain(o.optional)
        .filter(|f| support.contains(&f.as_str()))
        .collect();
    let image = Image::load(handle, o.width, o.height, rgba.to_vec(), &m.image)?;
    if !features.iter().any(|f| f == "drawing/1") {
        return Ok(Admission::Text(
            area.view["createSurface"]["components"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|n| n["text"].as_str().map(str::to_owned))
                .collect(),
        ));
    }
    Ok(Admission::Graphics(Installed {
        area,
        program: Program::compile(wasm)?,
        image: vec![image],
        release: digest(pkg),
        features,
        media: o.media,
    }))
}

pub const DISPLAY: &[&str] = &["drawing/1", "ticks/1", "sound/1", "gamepad/1"];
