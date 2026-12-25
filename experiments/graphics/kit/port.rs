//! Render one selectable tile using the two guest interfaces.
#![no_std]
#[allow(dead_code)]
mod draw;
#[cfg(sdl)]
mod sdl;
const PAPER: u32 = 0xfff3d6ff;
const INK: u32 = 0x214748ff;

#[unsafe(no_mangle)]
pub extern "C" fn restore(len: u32) {
    assert_eq!(draw::restored::<1>(len), [1]);
}

#[unsafe(no_mangle)]
pub extern "C" fn step(k: u32, a: i32, b: i32, id: u32) -> *mut u8 {
    #[cfg(sdl)]
    let selected = match sdl::event(k, a, b) {
        sdl::Event::MouseButtonDown(x, y) => hit(x, y),
        sdl::Event::Activate(n) => n == 1,
        _ => false,
    };
    #[cfg(not(sdl))]
    let selected = (k == 3 && hit(a, b)) || (k == 4 && a == 1);
    let color = if selected { INK } else { PAPER };
    let tile = [100, 100, 48, 48];
    let edge = [96, 96, 56, 56];
    #[cfg(sdl)]
    {
        let mut renderer = sdl::Renderer::clear(&[1], PAPER);
        renderer.set_draw_color(color);
        renderer.fill_rect(edge);
        renderer.render_texture(id, tile);
        renderer.present()
    }
    #[cfg(not(sdl))]
    {
        let mut canvas = draw::Canvas::begin(&[1], PAPER);
        canvas.rect(edge, color);
        canvas.sprite(id, tile, false);
        canvas.finish()
    }
}
fn hit(x: i32, y: i32) -> bool {
    (100..148).contains(&x) && (100..148).contains(&y)
}
