use crate::{FRAME, Result, require};
#[cfg(feature = "compare")]
use rav1d_safe::{Decoder, Planes, Settings};

unsafe extern "C" {
    fn prepare() -> i32;
    fn sound(packet: *const u8, len: i32, pcm: *mut i16) -> i32;
    #[cfg(not(feature = "compare"))]
    fn picture(packet: *const u8, len: usize, pixels: *mut u8) -> i32;
}

pub struct Codecs {
    #[cfg(feature = "compare")]
    video: Decoder,
}

impl Codecs {
    pub fn new() -> Result<Self> {
        // SAFETY: called once in a single-threaded process after confinement.
        require(unsafe { prepare() } == 0)?;
        Ok(Self {
            #[cfg(feature = "compare")]
            video: {
                let mut settings = Settings::default();
                settings.threads = 1;
                settings.frame_size_limit = 320 * 180;
                settings.max_picture_bytes = Some(16 << 20);
                Decoder::with_settings(settings)
            }
            .map_err(|_| std::io::ErrorKind::InvalidData)?,
        })
    }

    pub fn audio(&mut self, packet: &[u8]) -> Result<[i16; 960]> {
        let mut output = [0; 960];
        require((1..=1275).contains(&packet.len()))?;
        // SAFETY: sound reads exactly the supplied bytes and writes up to 960 samples.
        require(unsafe { sound(packet.as_ptr(), packet.len() as i32, output.as_mut_ptr()) } == 0)?;
        Ok(output)
    }

    #[cfg(not(feature = "compare"))]
    pub fn video(&mut self, packet: &[u8]) -> Result<Vec<u8>> {
        let mut pixels = vec![0; FRAME];
        // SAFETY: picture reads the supplied bytes synchronously and only copies
        // a checked 320 x 180 I420 frame into the fixed-sized destination.
        require(unsafe { picture(packet.as_ptr(), packet.len(), pixels.as_mut_ptr()) } == 0)?;
        Ok(pixels)
    }

    #[cfg(feature = "compare")]
    pub fn video(&mut self, packet: &[u8]) -> Result<Vec<u8>> {
        let frame = self
            .video
            .decode(packet)
            .ok()
            .flatten()
            .ok_or(std::io::ErrorKind::InvalidData)?;
        let Planes::Depth8(planes) = frame.planes() else {
            return Err(std::io::ErrorKind::InvalidData.into());
        };
        let mut pixels = Vec::with_capacity(FRAME);
        for (plane, w, h) in [
            (Some(planes.y()), 320, 180),
            (planes.u(), 160, 90),
            (planes.v(), 160, 90),
        ] {
            let plane = plane.ok_or(std::io::ErrorKind::InvalidData)?;
            require((plane.width(), plane.height()) == (w, h))?;
            for row in plane.rows() {
                pixels.extend_from_slice(row);
            }
        }
        Ok(pixels)
    }
}
