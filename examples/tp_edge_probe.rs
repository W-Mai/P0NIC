//! Visual probe for the third-person floor left-edge dark band. Renders the
//! top-down rest pose, the settled third-person pose, a mid Q/E yaw swing and
//! a mid top-down<->third-person blend, all at 1280x720, into `.local/tp/`.
//!
//! Usage: `cargo run --example tp_edge_probe [-- <scene> ...]`

use std::cell::RefCell;
use std::rc::Rc;

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use potato_bro::data::WeaponId;
use potato_bro::install;
use potato_bro::model::Autoplay;

const W: u16 = 1280;
const H: u16 = 720;

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let scenes: Vec<String> = if wanted.is_empty() {
        ["topdown", "tp_static", "tp_turn", "transition"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        wanted
    };
    std::fs::create_dir_all(".local/tp").expect("create .local/tp");
    let _clock = mock::install();
    mock::set_ms(0);
    for scene in scenes {
        let pixels = render(&scene);
        let path = format!(".local/tp/{scene}.png");
        write_png(&path, u32::from(W), u32::from(H), &pixels);
        println!("wrote {path}");
    }
}

fn step(
    app: &mut App<FramebufSurface<impl FnMut(&[u8], PhysicalRect)>>,
    game: &potato_bro::model::GameHandle,
    n: u32,
) {
    for _ in 0..n {
        mock::advance_ms(16);
        app.tick();
        game.update(|state| {
            state.sim.player.hp = Fixed::from_int(400);
            state.sim.player.max_hp = Fixed::from_int(400);
        });
    }
}

fn render(scene: &str) -> Vec<u8> {
    let last = Rc::new(RefCell::new(Vec::<u8>::new()));
    let sink = Rc::clone(&last);
    let surface = FramebufSurface::new(W, H, move |buf: &[u8], _area: PhysicalRect| {
        if let Ok(mut slot) = sink.try_borrow_mut() {
            slot.clear();
            slot.extend_from_slice(buf);
        }
    });
    let mut app = App::new(surface);
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.start_run();
    game.set_autoplay(Autoplay::Off);
    step(&mut app, &game, 60);
    match scene {
        "topdown" => {}
        "tp_static" => {
            game.toggle_camera();
            step(&mut app, &game, 120);
        }
        "tp_turn" => {
            game.toggle_camera();
            step(&mut app, &game, 120);
            game.update(|state| state.fx.rig.turn(Fixed::from_int(45)));
            step(&mut app, &game, 10);
        }
        "transition" => {
            game.toggle_camera();
            step(&mut app, &game, 12);
        }
        other => panic!("unknown scene {other}"),
    }
    // Capture immediately: no extra settle, so mid-spring poses stay mid-spring.
    mock::advance_ms(16);
    app.tick();
    let pixels = last.borrow();
    assert_eq!(
        pixels.len(),
        W as usize * H as usize * 4,
        "framebuffer size"
    );
    pixels.clone()
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let mut crc_input = Vec::with_capacity(4 + body.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(body);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Minimal PNG writer using stored (uncompressed) deflate blocks.
fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        let row = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
        raw.extend_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let last_block = offset + len == raw.len();
        zlib.push(u8::from(last_block));
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).expect("write png");
}
