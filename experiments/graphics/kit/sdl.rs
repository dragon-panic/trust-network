//! Source-level translation of a small SDL-like subset. No SDL ABI or devices.
use crate::draw::Canvas;

pub enum Event {
    MouseButtonDown(i32, i32),
    Activate(i32),
    Other,
}

pub fn event(kind: u32, a: i32, b: i32) -> Event {
    match kind {
        3 => Event::MouseButtonDown(a, b),
        4 => Event::Activate(a),
        _ => Event::Other,
    }
}

pub struct Renderer {
    frame: Canvas,
    color: u32,
}
impl Renderer {
    pub fn clear(state: &[u8], color: u32) -> Self {
        Self {
            frame: Canvas::begin(state, color),
            color,
        }
    }
    pub fn set_draw_color(&mut self, color: u32) {
        self.color = color;
    }
    pub fn fill_rect(&mut self, rect: [i32; 4]) {
        self.frame.rect(rect, self.color);
    }
    pub fn render_texture(&mut self, id: u32, destination: [i32; 4]) {
        self.frame.sprite(id, destination, false);
    }
    pub fn present(self) -> *mut u8 {
        self.frame.finish()
    }
}
