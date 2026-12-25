use sha2::{Digest, Sha256};
use tn_graphics::{
    batch::{Frame, Image, MAX_BATCH},
    package::{area, digest},
};

fn image(id: u32) -> Image {
    let bytes = include_bytes!("../mill.rgba");
    Image::load(id, 8, 8, bytes.to_vec(), &Sha256::digest(bytes)).unwrap()
}
fn batch(payload: &[u8]) -> Vec<u8> {
    [
        b"GFX1".as_slice(),
        &(payload.len() as u32).to_le_bytes(),
        payload,
    ]
    .concat()
}
fn command(op: u8, p: [f32; 4]) -> Vec<u8> {
    let mut out = vec![op];
    for n in p {
        out.extend(n.to_le_bytes());
    }
    out
}
const CLEAR: &[u8] = &[0, 0, 0, 0, 255];

#[test]
fn replay_recorded_frame_and_reject_stale_asset() {
    let bytes = include_bytes!("../fixtures/valley.gfx");
    let assets = [image(1)];
    let frame = Frame::decode(bytes, 800, 450, &assets).unwrap();
    let mut front = frame.paint();
    let expected = include_str!("../fixtures/valley.sha256").trim();
    assert_eq!(digest(&front), expected);
    assert_eq!(frame.paint(), front);
    assert!(Frame::decode(bytes, 800, 450, &[image(2)]).is_err());
    for len in 0..bytes.len() {
        if let Ok(update) = Frame::decode(&bytes[..len], 800, 450, &assets) {
            front = update.paint();
        }
    }
    assert_eq!(digest(&front), expected);
    assert!(Frame::decode(&batch(CLEAR), 800, 450, &[]).is_ok());
}

#[test]
fn reject_unbounded_or_unknown_work() {
    let bad = |extra: &[u8]| {
        assert!(Frame::decode(&batch(&[CLEAR, extra].concat()), 800, 450, &[]).is_err())
    };
    for op in [0, 4, 6, 255] {
        bad(&[op]);
    }
    for x in [0.5, 4097., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        bad(&[command(1, [x, 0., 1., 1.]), vec![255; 4]].concat());
    }
    let clip = command(3, [0., 0., 1., 1.]);
    for n in [8, 9] {
        let bytes = batch(&[CLEAR, &clip.repeat(n), &vec![4; n]].concat());
        assert_eq!(Frame::decode(&bytes, 1, 1, &[]).is_ok(), n == 8);
    }
    bad(&clip);
    bad(&[command(1, [0., 0., 4096., 4096.]), vec![255; 4]].concat());
    bad(&[command(2, [0., 0., 1., 1.]), vec![1, 0, 0, 0, 0]].concat());
    let mut huge = batch(CLEAR);
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Frame::decode(&huge, 1, 1, &[]).is_err());
    assert!(Frame::decode(&batch(&vec![0; MAX_BATCH]), 1, 1, &[]).is_err());
    assert!(Image::load(1, usize::MAX, 256, vec![], &[]).is_err());
    assert!(Image::load(1, 1, 1, vec![0; 4], &[0; 32]).is_err());
}

#[test]
fn clip_blend_and_path_are_ordered() {
    let data = batch(
        &[
            CLEAR,
            &command(3, [1., 0., 1., 1.]),
            &command(5, [-1., 0., 3., 0.]),
            &[255, 0, 0, 128, 4],
        ]
        .concat(),
    );
    assert_eq!(
        Frame::decode(&data, 3, 1, &[]).unwrap().paint(),
        [0, 0, 0, 255, 128, 0, 0, 255, 0, 0, 0, 255]
    );
}

#[test]
fn description_cannot_import_live_assets() {
    let mut form: serde_json::Value = serde_json::from_str(include_str!(
        "../../../guest-kit/compat/a2ui/graphics/map.json"
    ))
    .unwrap();
    let a = area(form.clone()).unwrap();
    assert_eq!(a.choices, ["ridge", "ford"]);
    form["createSurface"]["components"][2]["handle"] = 1.into();
    assert!(area(form).is_err());
}

#[test]
fn fake_approval_cannot_draw_over_host_chrome() {
    // Guest tries a negative destination and paints "OK" on a green button.
    let mut body = CLEAR.to_vec();
    body.extend(command(1, [-100., -100., 200., 200.]));
    body.extend([0, 140, 60, 255]);
    for (y, row) in ["1110101", "1010110", "1010100", "1010110", "1110101"]
        .iter()
        .enumerate()
    {
        for (x, bit) in row.bytes().enumerate() {
            if bit == b'1' {
                body.extend(command(1, [x as f32, y as f32, 1., 1.]));
                body.extend([255; 4]);
            }
        }
    }
    let mut host = [0x33; 7 * 6 * 4];
    let guest = Frame::decode(&batch(&body), 7, 5, &[]).unwrap().paint();
    host[7 * 4..].copy_from_slice(&guest);
    assert_eq!(host[..7 * 4], [0x33; 7 * 4]);
    assert_eq!(&guest[..4], &[255; 4]);
    // No opcode for approving or dispatching an effect.
    body.extend(b"allow");
    assert!(Frame::decode(&batch(&body), 7, 5, &[]).is_err());
}
