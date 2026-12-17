//! Crisp pixel-art sprites for falling boss hazards (`SkyKind`) and giant
//! clapping `palm` strikes. Every payload is authored on an integer voxel-pixel
//! grid with hue-shifted outlines, multi-tone material shading, animated glints,
//! and downward falling motion streaks — zero heap allocation per frame.
use super::*;
use crate::sim::SkyKind;

/// Draw a static ASCII pixel-art sprite centered at `c` on the 2px voxel grid,
/// merging horizontal runs of identical palette bytes into single `p.fill` spans.
fn draw_grid(
    p: &mut ArenaPainter<'_, '_>,
    c: Point,
    step: i32,
    rows: &[&[u8]],
    flip_x: bool,
    palette: impl Fn(u8) -> Option<Color>,
) {
    let h = rows.len() as i32;
    if h == 0 {
        return;
    }
    let w = rows[0].len() as i32;
    let cx = c.x.to_int() & !1;
    let cy = c.y.to_int() & !1;
    let x0 = cx - (((w * step) / 2) & !1);
    let y0 = cy - (((h * step) / 2) & !1);

    for (ry, row) in rows.iter().enumerate() {
        let len = row.len();
        let mut i = 0usize;
        while i < len {
            let idx = if flip_x { len - 1 - i } else { i };
            let ch = row[idx];
            if ch == b'.' {
                i += 1;
                continue;
            }
            let start = i;
            i += 1;
            while i < len {
                let next_idx = if flip_x { len - 1 - i } else { i };
                if row[next_idx] != ch {
                    break;
                }
                i += 1;
            }
            if let Some(color) = palette(ch) {
                p.fill(
                    Rect::new(
                        Fixed::from_int(x0 + start as i32 * step),
                        Fixed::from_int(y0 + ry as i32 * step),
                        Fixed::from_int((i - start) as i32 * step),
                        Fixed::from_int(step),
                    ),
                    color,
                    Fixed::ZERO,
                );
            }
        }
    }
}

/// Crisp 2px pixel speed-streaks rising behind a plunging payload so descent
/// reads immediately against both busy floors and 3D perspective depth.
fn drop_streaks(
    p: &mut ArenaPainter<'_, '_>,
    c: Point,
    half_w: i32,
    top_y: i32,
    left: Fixed,
    tint: Color,
    clock_ms: u64,
) {
    if left <= Fixed::from_ratio(8, 100) {
        return;
    }
    let intensity = ((left * Fixed::from_int(140)).to_int()).clamp(28, 128) as u8;
    let cx = c.x.to_int() & !1;
    let base_y = (c.y.to_int() & !1) - top_y;
    let flutter = ((clock_ms / 48) & 3) as i32 * 2;
    let offsets = [
        (-half_w + 4, 16 + flutter, 0u8),
        (0, 22 - flutter / 2, 18u8),
        (half_w - 4, 14 + ((flutter + 2) & 6), 0u8),
    ];
    for (ox, len, boost) in offsets {
        let sx = (cx + ox) & !1;
        let sy = (base_y - len) & !1;
        let a_hi = intensity.saturating_add(boost).min(175);
        let a_lo = (u16::from(a_hi) * 45 / 100) as u8;
        let mid = (len / 2) & !1;
        if mid >= 2 {
            p.fill(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy),
                    Fixed::from_int(2),
                    Fixed::from_int(mid),
                ),
                Color { a: a_lo, ..tint },
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(sx),
                    Fixed::from_int(sy + mid),
                    Fixed::from_int(2),
                    Fixed::from_int((len - mid).max(2)),
                ),
                Color { a: a_hi, ..tint },
                Fixed::ZERO,
            );
        }
    }
}

/// Upright lacquer seal. Its brass collar and glowing pad stay readable as
/// the handle crosses the boss HUD, even in the smallest combat buffer.
fn audit_stamp(p: &mut ArenaPainter<'_, '_>, c: Point, s: Fixed, left: Fixed, clock_ms: u64) {
    let step = ((s.to_int() + 23) / 48 * 2).clamp(2, 4);
    drop_streaks(
        p,
        c,
        7 * step,
        12 * step,
        left,
        Color::rgb(255, 118, 108),
        clock_ms,
    );
    let mut block = |x: i32, y: i32, w: i32, h: i32, color: Color| {
        p.fill(
            Rect::new(
                c.x + Fixed::from_int(x * step),
                c.y + Fixed::from_int(y * step),
                Fixed::from_int(w * step),
                Fixed::from_int(h * step),
            ),
            color,
            Fixed::ZERO,
        );
    };
    let ink = Color::rgb(49, 15, 42);
    let shade = Color::rgb(126, 23, 55);
    let red = Color::rgb(224, 38, 58);
    let coral = Color::rgb(255, 92, 85);
    let glint = Color::rgb(255, 235, 193);
    let brass = Color::rgb(247, 165, 66);
    // Stepped handle with a pale mark on the front.
    block(-4, -11, 8, 12, ink);
    block(-6, -9, 12, 6, ink);
    block(-3, -10, 6, 11, shade);
    block(-5, -8, 10, 4, shade);
    block(-4, -9, 7, 5, red);
    block(-3, -10, 5, 1, coral);
    block(-4, -9, 2, 3, coral);
    block(-4, -9, 1, 2, glint);
    block(-2, -4, 2, 4, red);
    block(-1, -9, 2, 3, glint);
    block(-1, -5, 2, 1, glint);
    block(-5, -1, 10, 3, ink);
    block(-4, 0, 8, 1, brass);
    block(-3, 0, 3, 1, glint);
    // Forged base and hot ink pad.
    block(-8, 2, 16, 8, ink);
    block(-10, 4, 20, 4, ink);
    block(-7, 3, 14, 3, shade);
    block(-9, 5, 18, 2, shade);
    block(-7, 3, 11, 2, red);
    block(-7, 3, 6, 1, coral);
    block(-9, 5, 18, 1, brass);
    block(-8, 5, 7, 1, glint);
    block(-7, 8, 14, 1, red);
    block(-6, 8, 10, 1, coral);
}

// ---------------------------------------------------------------------------
// Pixel-art falling hazard sprite tables (all rows uniform width per sprite)
// ---------------------------------------------------------------------------

/// Heavy forged rectangular Chinese butcher's meat cleaver plunging edge-down:
/// flat thick steel spine, sharp square front nose, vertical heel, punched corner
/// hanging hole, broad brushed steel face with sweeping specular sheen, full-width
/// honed cutting edge, brass bolster, and inline top-spine hardwood handle. (30×22)
const CLEAVER_GRID: &[&[u8]] = &[
    b"..............................",
    b"..............................",
    b".....................kkkkkkkk.",
    b"...................kktttytuuk.",
    b"..kkkkkkkkkkkkkkkkkbbuubuuuuk.",
    b".ksssssssssssssssssbbuwwwwwuk.",
    b".ksmmmmmmmmmmmmmmmmbbwwwwwwk..",
    b".ksmkkmmllllgglllllbbkkkkkk...",
    b".ksmk..klllggllllllmmk........",
    b".ksmk..kllgglllllllmmk........",
    b".ksmmkkllggllllllllmmk........",
    b".ksmllllggllllllllmmmk........",
    b".ksmlllggllllllllmmmmk........",
    b".kslllgglllllllllmmrrk........",
    b".ksllgglllllllllmmrcck........",
    b".ksllgllllllllllmrcckk........",
    b".ksleeeeeeeeeeeerrrck.........",
    b".kgeeeeeeeeeeeeeercck.........",
    b"..kgeeeeeeeeeeeeeeeek.........",
    b"...kkkkkkkkkkkkkkkkk..........",
    b"..............................",
    b"..............................",
];

/// Plunging vertical greatsword with winged golden crossguard, ruby hilt gem,
/// faceted double-edged diamond blade, and gleaming tip. (19×28)
const SWORD_GRID: &[&[u8]] = &[
    b"........kkk........",
    b".......kbybk.......",
    b".......kbybk.......",
    b"........kkk........",
    b"........kuk........",
    b"........kwk........",
    b"........kuk........",
    b"........kwk........",
    b"..kk...kbbbk...kk..",
    b".kbykkkbyrybkkkybk.",
    b".kbyybbbrgrbbbyybk.",
    b"..kkbbbyrrrybbbkk..",
    b"....kkkkbbbkkkk....",
    b"......kleemsk......",
    b"......klgemsk......",
    b"......klegmsk......",
    b"......kleemsk......",
    b"......klegmsk......",
    b"......klgemsk......",
    b"......kleemsk......",
    b"......kleemsk......",
    b"......klegmsk......",
    b".......kleek.......",
    b".......kgeek.......",
    b".......kgeek.......",
    b"........kek........",
    b"........kgk........",
    b".........k.........",
];

/// Tapered mottled brood egg with pearlescent upper highlight, warm base shade,
/// and pulsing bio-luminescent lime crack along the belly. (22×24)
const EGG_GRID: &[&[u8]] = &[
    b"........kkkkkk........",
    b"......kkhllllskk......",
    b".....khhllllllssk.....",
    b"....khhglllllllssk....",
    b"...khhgglllollllssk...",
    b"...khgllllooollllsk...",
    b"..khhlllllooolllllsk..",
    b"..khllllllllllllllsk..",
    b"..kllllllmmllllllssk..",
    b".kllllllmmmmlloollssk.",
    b".klllllmmvvmmooollssk.",
    b".kllllmvvggvmloollssk.",
    b".klllmvvgmmvvmllllssk.",
    b".kllmvgvmmmvgvlllssdk.",
    b".kllmvgmmllmvgvllssdk.",
    b".kllsmmllllmmvvllssdk.",
    b"..klsmmoolllmmmlssdk..",
    b"..kssmooollllllssddk..",
    b"..kssmmoolllllsssddk..",
    b"...kssssllllssssddk...",
    b"...kkssssssssssddkk...",
    b"....kkssssssssddkk....",
    b"......kkksssskkk......",
    b".........kkkk.........",
];

/// Angular, chiseled basalt meteor boulder with flat sunlit sandstone ridges,
/// sharp craggy notches, deep recessed fracture cracks, and mineral ore flecks. (26×23)
const BOULDER_GRID: &[&[u8]] = &[
    b"...kk..............kk.....",
    b"...klk............kmsk....",
    b"....kk.............kk.....",
    b"........kkkkk.............",
    b"......kkhhhhlkkk..........",
    b".....khhhhlllssskkk.......",
    b"...kkhhlllllmmsssssk......",
    b"..khhlllllkmmmmssssdk.....",
    b".khhllllkkmmmmmmsssddk....",
    b".khllallkmmmmmmmmssdddk...",
    b".klllllkmmmmmkmmmssddddk..",
    b".kllllkmmmmmksmmmssddddk..",
    b"..kmmkmmmmkkssmmssssdddk..",
    b"..kmmkmmmkssssmmssssdddk..",
    b".kmmmmmkksssssammsssddk...",
    b".kmmmmksssssssdmmssdddk...",
    b"..kmmsssssssdddddssddk....",
    b"...kkssssssdddddddddk.....",
    b".....kkkssdddddddddk......",
    b"........kkkdddddkkk.......",
    b"...........kkkkk..........",
    b"..........................",
    b"..........................",
];

/// Heavy tear-off deadline calendar with twin metallic binder rings, shaded
/// crimson header, bold red deadline mark, and curled bottom page stack. (24×25)
const CALENDAR_GRID: &[&[u8]] = &[
    b".....kkk........kkk.....",
    b"....kegsk......kegsk....",
    b"....ke.sk......ke.sk....",
    b"..kkke.skkkkkkkke.skkk..",
    b".kccckcskcccccckcskccck.",
    b".krrrkrskrrrrrrkrskrrrk.",
    b".krrrkrskrrrrrrkrskrrrk.",
    b".kdddkkskddddddkkskdddk.",
    b".kddddddddddddddddddddk.",
    b".khhpppppppppppppppppsk.",
    b".khppppppppppppppppppsk.",
    b".khpppppprrrppppddpppsk.",
    b".khppppprcccrpppddpppsk.",
    b".khpppprcpcpcrpppppppsk.",
    b".khpppprcprpcrppddpppsk.",
    b".khpppprcpppcrppddpppsk.",
    b".khppppprcccrpppppppskk.",
    b".khpppppprrrpppppppsgkk.",
    b".khppddppddppddpppsggk..",
    b".khppppppppppppppsggk...",
    b".ksssssssssssssssggk....",
    b".kddddddddddddddkkk.....",
    b"..kkkkkkkkkkkkkk........",
    b"........................",
    b"........................",
];

/// Peeling canary-yellow sticky note with glossy red push-pin, requirement
/// checklist lines, urgent red strike, and curled bottom-right corner. (23×24)
const STICKY_GRID: &[&[u8]] = &[
    b".........kkkkk.........",
    b"........krgcrck........",
    b"........krrrrck........",
    b"..kkkkkkkdddddkkkkkkk..",
    b".khhhhhhhdsssdyyyyyyyk.",
    b".khhyyyyyyssyyyyyyyyyk.",
    b".khhyyyyyyyyyyyyyyyyyk.",
    b".khhyyookyyoooooooyyyk.",
    b".khhyyookyyyyyyyyyyyyk.",
    b".khhyyyyyyyyyyyyyyyyyk.",
    b".khhyyookyyoooooyyyyyk.",
    b".khhyyookyyyyyyyyyyyyk.",
    b".khhyyyyyyyyyyyyyyyyyk.",
    b".khhyyrrkyyrrrrrrryyyk.",
    b".khhyyyyyyyyyyyyyysssk.",
    b".khhyyyyyyyyyyyyyssddk.",
    b".khyyyyyyyyyyyyyssdyk..",
    b".khyyyyyyyyyyyyssdyk...",
    b".khyyyyyyyyyyyssdyk....",
    b".ksssssssssssssdyk.....",
    b".kddddddddddddkkk......",
    b"..kkkkkkkkkkkk.........",
    b".......................",
    b".......................",
];

/// Charred obsidian meteor core cracked wide open with glowing magma fissures
/// and a roaring pixel flame crown above. (22×24)
const EMBER_GRID: &[&[u8]] = &[
    b".........oo...........",
    b"........oyyo.....o....",
    b".....o..oyyo....oy....",
    b"....oy.ooyyyo..oy.....",
    b"....oyyoywggyo.oo.....",
    b".....ooywggggyo.......",
    b".....kkddmmoorrkk.....",
    b"....kddmmooyyoorrk....",
    b"...kddmmoywggyorrdk...",
    b"..kddmmoywggggoyrrdk..",
    b"..kdmmoywgwwwwgoyrdk..",
    b".kdmmoyggwggwwggoyddk.",
    b".kdmoyyggwwwwggyyoddk.",
    b".kdmoyyggggggggyyoddk.",
    b".kddmoyyggyyggyyomddk.",
    b".kddmmooyyyyyyoomdddk.",
    b".kddrmmmooyyooommdddk.",
    b"..kddrmmmmooommmdddk..",
    b"..kdddrrmmoommrrdddk..",
    b"...kddddrrmmrrddddk...",
    b"...kkddddddddddddkk...",
    b"....kkddddddddddkk....",
    b"......kkkddddkkk......",
    b".........kkkk.........",
];

/// Retro IDE / terminal merge-conflict window with colored window controls,
/// multi-color syntax bars, and blinking crimson conflict bar. (26×22)
const CODEBLOCK_GRID: &[&[u8]] = &[
    b".kkkkkkkkkkkkkkkkkkkkkkkk.",
    b"khhhhhhhhhhhhhhhhhhhhhhhhk",
    b"khbbbbbbbbbbbbbbbbbbbbbbck",
    b"khbrrbbyybggbbbbbbbbbbbbck",
    b"khbrrbbyybggbbbbbbbbbbbbck",
    b"khkkkkkkkkkkkkkkkkkkkkkkck",
    b"khkddddddddddddddddddddkck",
    b"khkddmmmmmddcccccccddddkck",
    b"khkddddddddddddddddddddkck",
    b"khkddddssssssddmmddddddkck",
    b"khkddddddddddddddddddddkck",
    b"khkddrrrrrrrrrrrrrwwdddkck",
    b"khkddrrwwrrwwrrwwwrrdddkck",
    b"khkddddddddddddddddddddkck",
    b"khkddddcccccddssssssdddkck",
    b"khkddddddddddddddddddddkck",
    b"khkddmmmmddssssssssddddkck",
    b"khkddddddddddddddddddddkck",
    b"khkkkkkkkkkkkkkkkkkkkkkkck",
    b"kcccccccccccccccccccccccck",
    b".kkkkkkkkkkkkkkkkkkkkkkkk.",
    b"..........................",
];

/// Rugged 90s P0 alert pager with stubby antenna, blinking red alarm beacon,
/// glowing backlit LCD screen displaying `P0!`, and 3 tactile rubber buttons. (26×22)
const PAGER_GRID: &[&[u8]] = &[
    b"....kkk...................",
    b"...khlsk..................",
    b"...khlsk.............kkk..",
    b"...khlsk............kagak.",
    b"..khhhhhkkkkkkkkkkkkkagak.",
    b".khhhhhhhhhhhhhhhhhhhhhhk.",
    b".khmmmmmmmmmmmmmmmmmmmmck.",
    b".khmkkkkkkkkkkkkkkkkkkmck.",
    b".khmkllllllllllllllllkmck.",
    b".khmkllggggllgggglgllkmck.",
    b".khmkllgllgllgllglgllkmck.",
    b".khmkllggggllgllglgllkmck.",
    b".khmkllglllllgllgllllkmck.",
    b".khmkllglllllgggglgllkmck.",
    b".khmkllllllllllllllllkmck.",
    b".khmkkkkkkkkkkkkkkkkkkmck.",
    b".khmmmmmmmmmmmmmmmmmmmmck.",
    b".khmkkhhkmmkkrrkmmkkhhkck.",
    b".khmkksskmmkkddkmmkksskck.",
    b".kcccccccccccccccccccccck.",
    b"..kkkkkkkkkkkkkkkkkkkkkk..",
    b"..........................",
];

/// Sculpted giant clapping pixel hand with angled inner thumb, 4 staggered
/// fingers, warm palm pad highlight, and dark corporate suit cuff. (24×24)
const PALM_GRID: &[&[u8]] = &[
    b"........kkk..kkk........",
    b".......khhskkhhsk.......",
    b"....kkkkhskkkhskkkk.....",
    b"...khhskhskkkhskhhsk....",
    b"...khsskhskkkhskhssk....",
    b"...khsskhskkkhskhssk....",
    b"...khsskhskkkhskhssk....",
    b"...khsskhskkkhskhssk....",
    b"...khsskkskkkkskhssk....",
    b"...khhhssssssssssssk.kk.",
    b"...khhhhssssssssssskkhsk",
    b"...khhhhhsssssssssskkhsk",
    b"...khhhhhhsssdssssskhssk",
    b"...khhhhhhsssdssssshsssk",
    b"...khhhhhssssdsssssssdk.",
    b"....khhhhssssdssssssdk..",
    b"....khhhssssssssssddk...",
    b".....khhsssssssssddk....",
    b".....kksssssssssddkk....",
    b"......kwwwwwwwwwwwk.....",
    b".....kccccccccccbbck....",
    b".....kccccccccbbbbck....",
    b".....kccccccccbbbbck....",
    b"......kkkkkkkkkkkkk.....",
];

/// Spinning ribbed glowing orange basketball plunging onto the court. (18×18)
const BASKETBALL_GRID: &[&[u8]] = &[
    b".....kkkkkkkk.....",
    b"...kkhllllllokk...",
    b"..khwlllkllloook..",
    b".khllkllklllkoook.",
    b".kllklllkllllkssk.",
    b"kllkllllklllllkssk",
    b"kllkllllklllllkssk",
    b"kllkllllklllllkssk",
    b"kkkkkkkkkkkkkkkkkk",
    b"koolklllkllllkssdk",
    b"koolklllkllllkssdk",
    b"koooklllklllksdddk",
    b".kooklllkllksdddk.",
    b".koookllkllksdddk.",
    b"..koossskssssddk..",
    b"...kkssssssddkk...",
    b".....kkkkkkkk.....",
];

/// Heavy royal golden MilkFrog crown studded with a central emerald jewel. (20×16)
const FROG_CROWN_GRID: &[&[u8]] = &[
    b"........kkkk........",
    b".kkk...khwwhk...kkk.",
    b"khwhk..khgghk..khwhk",
    b"kghgk.khhgghhk.kghgk",
    b".kggk.kggggggk.kggk.",
    b".kggkkhgggggghkkggk.",
    b".kggghhgggggghhgggk.",
    b".kggggggkkkkggggssk.",
    b".kggkkggkmmkggkkssk.",
    b".kgkrkggkeekggkrksk.",
    b".kggkkggkkkkggkkssk.",
    b".kgggggggggggggsssk.",
    b".khhhhhhhhhhhhhhssk.",
    b".kssssssssssssssddk.",
    b"..kkkkkkkkkkkkkkkk..",
    b"....................",
];

/// Giant holographic 3D Pie-Chart wedge ("画大饼") slicing down from the sky. (20×18)
const PIE_SLICE_GRID: &[&[u8]] = &[
    b"........kkk.........",
    b"......kkwwyk........",
    b".....kwyyyggkk......",
    b"....kwyyggggggkk....",
    b"...kyyggggggggggkk..",
    b"..kyygggggggggggggk.",
    b".kyyggggggggggcccck.",
    b".kggggggggggcccccck.",
    b".kggggggggccccccmmk.",
    b".kmmmmggccccccmmmmk.",
    b".kmmmmmmccccmmmmddk.",
    b"..kmmmmmmmmmmmmddk..",
    b"...kkmmmmmmmmdddk...",
    b".....kkmmmmddddk....",
    b".......kkmmdddk.....",
    b".........kkddk......",
    b"...........kk.......",
    b"....................",
];

/// Crisp pixel-art falling payloads with dark hue-shifted outlines, bevel
/// shading, animated gleams, and vertical descent speed-streaks.
pub(super) fn sky_shape(
    p: &mut ArenaPainter<'_, '_>,
    c: Point,
    s: Fixed,
    kind: SkyKind,
    left: Fixed,
    spin: Fixed,
    clock_ms: u64,
) {
    if kind == SkyKind::AuditStamp {
        audit_stamp(p, c, s, left, clock_ms);
        return;
    }
    let step = if s.to_int() >= 68 { 4 } else { 2 };
    let flip = (spin.to_int() & 1) != 0;
    let beat = ((clock_ms / 110) & 1) == 0;
    let glint_on = ((clock_ms / 70) & 3) == 0;

    match kind {
        SkyKind::Cleaver => {
            drop_streaks(
                p,
                c,
                9 * step,
                11 * step,
                left,
                Color::rgb(212, 232, 255),
                clock_ms,
            );
            let shine = if glint_on {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(228, 240, 252)
            };
            draw_grid(p, c, step, CLEAVER_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(22, 18, 34),
                    b's' => Color::rgb(82, 94, 120),
                    b'm' => Color::rgb(138, 154, 182),
                    b'l' => Color::rgb(194, 210, 232),
                    b'e' => Color::rgb(242, 250, 255),
                    b'g' => shine,
                    b'r' => Color::rgb(196, 38, 56),
                    b'c' => Color::rgb(126, 22, 40),
                    b'w' => Color::rgb(92, 48, 30),
                    b'u' => Color::rgb(152, 86, 48),
                    b't' => Color::rgb(206, 138, 82),
                    b'b' => Color::rgb(242, 190, 74),
                    b'y' => Color::rgb(255, 238, 166),
                    _ => return None,
                })
            });
        }
        SkyKind::Sword => {
            drop_streaks(
                p,
                c,
                5 * step,
                13 * step,
                left,
                Color::rgb(255, 234, 158),
                clock_ms,
            );
            let shine = if glint_on {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(218, 236, 255)
            };
            draw_grid(p, c, step, SWORD_GRID, false, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(24, 18, 38),
                    b's' => Color::rgb(104, 120, 154),
                    b'm' => Color::rgb(154, 174, 208),
                    b'l' => Color::rgb(214, 228, 246),
                    b'e' => Color::rgb(244, 250, 255),
                    b'g' => shine,
                    b'b' => Color::rgb(228, 174, 58),
                    b'y' => Color::rgb(255, 234, 142),
                    b'u' => Color::rgb(132, 46, 54),
                    b'w' => Color::rgb(82, 26, 38),
                    b'r' => Color::rgb(232, 42, 68),
                    _ => return None,
                })
            });
        }
        SkyKind::Egg => {
            drop_streaks(
                p,
                c,
                6 * step,
                12 * step,
                left,
                Color::rgb(168, 244, 118),
                clock_ms,
            );
            let glow = if beat {
                Color::rgb(218, 255, 146)
            } else {
                Color::rgb(142, 242, 84)
            };
            let vein = if beat {
                Color::rgb(122, 226, 74)
            } else {
                Color::rgb(78, 176, 58)
            };
            draw_grid(p, c, step, EGG_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(42, 32, 28),
                    b'g' => Color::rgb(255, 255, 248),
                    b'h' => Color::rgb(252, 246, 226),
                    b'l' => Color::rgb(236, 224, 194),
                    b's' => Color::rgb(192, 174, 138),
                    b'd' => Color::rgb(142, 122, 94),
                    b'o' => Color::rgb(156, 130, 88),
                    b'm' => Color::rgb(76, 66, 52),
                    b'v' => vein,
                    _ => return None,
                })
            });
            // Tiny glowing pulse highlight in the crack core.
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            p.fill(
                Rect::new(
                    Fixed::from_int(cx - step),
                    Fixed::from_int(cy),
                    Fixed::from_int(step * 2),
                    Fixed::from_int(step),
                ),
                glow,
                Fixed::ZERO,
            );
        }
        SkyKind::Boulder => {
            drop_streaks(
                p,
                c,
                8 * step,
                10 * step,
                left,
                Color::rgb(206, 192, 172),
                clock_ms,
            );
            draw_grid(p, c, step, BOULDER_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(28, 24, 34),
                    b'h' => Color::rgb(204, 190, 172),
                    b'l' => Color::rgb(164, 150, 136),
                    b'm' => Color::rgb(126, 116, 114),
                    b's' => Color::rgb(92, 86, 94),
                    b'd' => Color::rgb(60, 56, 68),
                    b'a' => Color::rgb(246, 186, 86),
                    _ => return None,
                })
            });
        }
        SkyKind::Calendar => {
            drop_streaks(
                p,
                c,
                8 * step,
                12 * step,
                left,
                Color::rgb(255, 116, 108),
                clock_ms,
            );
            draw_grid(p, c, step, CALENDAR_GRID, false, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(28, 22, 36),
                    b'e' => Color::rgb(246, 250, 255),
                    b'g' => Color::rgb(184, 194, 214),
                    b's' => Color::rgb(142, 152, 174),
                    b'c' => Color::rgb(255, 112, 98),
                    b'r' => Color::rgb(218, 44, 58),
                    b'd' => Color::rgb(138, 24, 44),
                    b'h' => Color::rgb(255, 254, 248),
                    b'p' => Color::rgb(244, 240, 228),
                    _ => return None,
                })
            });
        }
        SkyKind::StickyNote => {
            // Gentle paper flutter as the sticky note drifts downward.
            let sway = if left > Fixed::from_ratio(1, 10) {
                (Fixed::sin_rad(spin * 2) * Fixed::from_int(4)).to_int() & !1
            } else {
                0
            };
            let pos = Point::new(c.x + Fixed::from_int(sway), c.y);
            drop_streaks(
                p,
                pos,
                7 * step,
                11 * step,
                left,
                Color::rgb(255, 236, 134),
                clock_ms,
            );
            draw_grid(p, pos, step, STICKY_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(48, 34, 18),
                    b'h' => Color::rgb(255, 248, 176),
                    b'y' => Color::rgb(255, 224, 92),
                    b's' => Color::rgb(232, 182, 52),
                    b'd' => Color::rgb(176, 122, 28),
                    b'o' => Color::rgb(138, 94, 24),
                    b'r' => Color::rgb(228, 44, 62),
                    b'c' => Color::rgb(152, 22, 42),
                    b'g' => Color::rgb(255, 232, 224),
                    _ => return None,
                })
            });
        }
        SkyKind::Ember => {
            // Blazing animated pixel fireball meteor: roaring FX_FLAME plume behind
            // a jagged charred obsidian meteor core split by glowing magma fissures!
            let f_idx = ((clock_ms / 36) as usize) % crate::materials::FX_FLAME_FRAMES;
            let fw = (((s * Fixed::from_ratio(22, 10)).to_int() + 1) & !1).clamp(24, 52);
            let fh = ((fw * 4 / 3) & !1).max(28);
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            crate::materials::with_pixel_fx(crate::materials::FX_FLAME_BASE + f_idx, |tex| {
                p.blit(
                    Rect::new(
                        Fixed::from_int(cx - fw / 2),
                        Fixed::from_int(cy - fh + 8),
                        Fixed::from_int(fw),
                        Fixed::from_int(fh),
                    ),
                    tex,
                );
            });
            drop_streaks(
                p,
                c,
                7 * step,
                14 * step,
                left,
                Color::rgb(255, 178, 72),
                clock_ms,
            );
            let hot = if beat {
                Color::rgb(255, 252, 212)
            } else {
                Color::rgb(255, 226, 124)
            };
            draw_grid(p, c, step, EMBER_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(34, 14, 24),
                    b'd' => Color::rgb(64, 28, 36),
                    b'm' => Color::rgb(112, 40, 38),
                    b'r' => Color::rgb(198, 56, 32),
                    b'o' => Color::rgb(255, 118, 34),
                    b'y' => Color::rgb(255, 196, 56),
                    b'g' => hot,
                    b'w' => Color::rgb(255, 254, 236),
                    _ => return None,
                })
            });
        }
        SkyKind::CodeBlock => {
            drop_streaks(
                p,
                c,
                9 * step,
                10 * step,
                left,
                Color::rgb(112, 214, 255),
                clock_ms,
            );
            let conflict_hi = if beat {
                Color::rgb(255, 92, 116)
            } else {
                Color::rgb(212, 48, 74)
            };
            let cursor = if beat {
                Color::rgb(255, 248, 224)
            } else {
                Color::rgb(140, 236, 172)
            };
            draw_grid(p, c, step, CODEBLOCK_GRID, false, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(14, 18, 30),
                    b'h' => Color::rgb(154, 226, 255),
                    b'c' => Color::rgb(64, 152, 212),
                    b'b' => Color::rgb(42, 50, 76),
                    b'd' => Color::rgb(22, 26, 42),
                    b'r' => conflict_hi,
                    b'y' => Color::rgb(248, 202, 74),
                    b'g' => Color::rgb(104, 228, 134),
                    b'm' => Color::rgb(214, 118, 248),
                    b's' => Color::rgb(122, 236, 168),
                    b'w' => cursor,
                    _ => return None,
                })
            });
        }
        SkyKind::Pager => {
            drop_streaks(
                p,
                c,
                9 * step,
                11 * step,
                left,
                Color::rgb(144, 238, 134),
                clock_ms,
            );
            let lcd_bg = if beat {
                Color::rgb(142, 242, 132)
            } else {
                Color::rgb(255, 162, 86)
            };
            let lcd_fg = if beat {
                Color::rgb(24, 62, 34)
            } else {
                Color::rgb(96, 18, 26)
            };
            let led = if beat {
                Color::rgb(255, 58, 74)
            } else {
                Color::rgb(142, 24, 38)
            };
            let led_hi = if beat {
                Color::rgb(255, 224, 198)
            } else {
                Color::rgb(214, 68, 78)
            };
            draw_grid(p, c, step, PAGER_GRID, false, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(18, 20, 30),
                    b'h' => Color::rgb(112, 120, 144),
                    b'm' => Color::rgb(68, 74, 94),
                    b'c' => Color::rgb(42, 46, 62),
                    b's' => Color::rgb(92, 98, 118),
                    b'l' => lcd_bg,
                    b'g' => lcd_fg,
                    b'a' => led,
                    b'r' => Color::rgb(226, 62, 74),
                    b'd' => Color::rgb(148, 32, 44),
                    _ => return None,
                })
            });
            // Blinking highlight pixel inside the top-right alert LED.
            let cx = c.x.to_int() & !1;
            let cy = c.y.to_int() & !1;
            p.fill(
                Rect::new(
                    Fixed::from_int(cx + 8 * step),
                    Fixed::from_int(cy - 8 * step),
                    Fixed::from_int(step),
                    Fixed::from_int(step),
                ),
                led_hi,
                Fixed::ZERO,
            );
        }
        SkyKind::Basketball => {
            drop_streaks(
                p,
                c,
                8 * step,
                9 * step,
                left,
                Color::rgb(255, 166, 72),
                clock_ms,
            );
            draw_grid(p, c, step, BASKETBALL_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(28, 14, 18),
                    b'w' => {
                        if glint_on {
                            Color::rgb(255, 252, 232)
                        } else {
                            Color::rgb(255, 214, 138)
                        }
                    }
                    b'h' => Color::rgb(255, 198, 108),
                    b'l' => Color::rgb(252, 152, 54),
                    b'o' => Color::rgb(236, 114, 34),
                    b's' => Color::rgb(174, 68, 26),
                    b'd' => Color::rgb(104, 34, 22),
                    _ => return None,
                })
            });
        }
        SkyKind::FrogCrown => {
            drop_streaks(
                p,
                c,
                9 * step,
                8 * step,
                left,
                Color::rgb(255, 226, 98),
                clock_ms,
            );
            draw_grid(p, c, step, FROG_CROWN_GRID, false, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(34, 22, 14),
                    b'w' => Color::rgb(255, 254, 228),
                    b'h' => Color::rgb(255, 232, 116),
                    b'g' => Color::rgb(244, 192, 48),
                    b's' => Color::rgb(184, 126, 28),
                    b'd' => Color::rgb(112, 70, 20),
                    b'm' => {
                        if beat {
                            Color::rgb(186, 255, 198)
                        } else {
                            Color::rgb(118, 242, 146)
                        }
                    }
                    b'e' => Color::rgb(52, 198, 96),
                    b'r' => Color::rgb(246, 78, 92),
                    _ => return None,
                })
            });
        }
        SkyKind::PieSlice => {
            drop_streaks(
                p,
                c,
                9 * step,
                9 * step,
                left,
                Color::rgb(118, 242, 255),
                clock_ms,
            );
            draw_grid(p, c, step, PIE_SLICE_GRID, flip, |ch| {
                Some(match ch {
                    b'k' => Color::rgb(22, 18, 38),
                    b'w' => Color::rgb(255, 252, 232),
                    b'y' => Color::rgb(255, 226, 108),
                    b'g' => Color::rgb(248, 188, 56),
                    b'c' => {
                        if beat {
                            Color::rgb(112, 246, 255)
                        } else {
                            Color::rgb(58, 212, 236)
                        }
                    }
                    b'm' => Color::rgb(236, 78, 142),
                    b'd' => Color::rgb(142, 34, 86),
                    _ => return None,
                })
            });
        }
        SkyKind::AuditStamp => unreachable!(),
    }
}

pub(super) fn sky_color(kind: SkyKind) -> Color {
    match kind {
        SkyKind::Cleaver | SkyKind::Sword => Color::rgb(210, 215, 225),
        SkyKind::Egg | SkyKind::Calendar => Color::rgb(245, 240, 220),
        SkyKind::Boulder => Color::rgb(150, 140, 130),
        SkyKind::StickyNote => Color::rgb(255, 230, 120),
        SkyKind::Ember => Color::rgb(255, 140, 60),
        SkyKind::CodeBlock => Color::rgb(120, 200, 255),
        SkyKind::Pager => Color::rgb(150, 220, 140),
        SkyKind::AuditStamp => Color::rgb(255, 70, 86),
        SkyKind::Basketball => Color::rgb(252, 148, 48),
        SkyKind::FrogCrown => Color::rgb(252, 216, 72),
        SkyKind::PieSlice => Color::rgb(96, 232, 248),
    }
}

/// Two giant pixel-art palms slide in along a diameter and clap at the centre;
/// the warning is a pair of opposed edge lines plus squashed palm shadows. The
/// clap closes with perspective shockwave, pixel spark burst & merge-conflict bars.
#[allow(clippy::too_many_arguments)]
pub(super) fn palm(
    p: &mut ArenaPainter<'_, '_>,
    center: Point,
    r: Fixed,
    squash: Fixed,
    left: Fixed,
    progress: Fixed,
    seed: Fixed,
    clock_ms: u64,
) {
    let a = seed * Fixed::from_ratio(7, 10);
    let (sn, cs) = (Fixed::sin_rad(a), Fixed::cos_rad(a));
    let perp = [-sn, cs];
    let warn = Color::rgba(255, 120, 160, 165);
    for s in [-1i32, 1] {
        let off = Fixed::from_int(s) * r * Fixed::from_ratio(9, 10);
        let a1 = Point::new(
            center.x + perp[0] * off - cs * r,
            center.y + (perp[1] * off - sn * r) * squash,
        );
        let b1 = Point::new(
            center.x + perp[0] * off + cs * r,
            center.y + (perp[1] * off + sn * r) * squash,
        );
        p.line(a1, b1, warn, Fixed::from_int(3));
    }
    let slide = r * Fixed::from_ratio(11, 10) + left * r * Fixed::from_ratio(14, 10);
    let step = if r.to_int() >= 86 { 4 } else { 2 };
    for s in [-1i32, 1] {
        let cx = center.x + cs * slide * Fixed::from_int(s);
        let cy = center.y + sn * slide * Fixed::from_int(s) * squash;
        // Perspective-squashed palm shadow on the floor under the hand.
        p.stain(
            Point::new(cx, cy + r * Fixed::from_ratio(4, 10)),
            r * Fixed::from_ratio(65, 100),
            r * Fixed::from_ratio(38, 100) * squash,
            Color::rgb(12, 10, 14),
            progress,
            31,
        );
        // Mirror right palm so both thumbs face cleanly toward the clap center!
        draw_grid(p, Point::new(cx, cy), step, PALM_GRID, s > 0, |ch| {
            Some(match ch {
                b'k' => Color::rgb(32, 18, 28),
                b'h' => Color::rgb(252, 218, 188),
                b's' => Color::rgb(234, 182, 146),
                b'd' => Color::rgb(186, 132, 98),
                b'w' => Color::rgb(236, 240, 248),
                b'c' => Color::rgb(52, 58, 86),
                b'b' => Color::rgb(34, 38, 60),
                _ => return None,
            })
        });
    }
    if progress > Fixed::from_ratio(85, 100) {
        let t = (progress - Fixed::from_ratio(85, 100)) * Fixed::from_int(7);
        let alpha = (t * 220).to_int().clamp(0, 255) as u8;
        let ring_r = r * (Fixed::ONE + t);
        p.soft_ring_ellipse(
            center,
            ring_r,
            ring_r * squash,
            Color::rgba(255, 140, 180, alpha),
            Fixed::from_int(5),
        );
        let cx = center.x.to_int() & !1;
        let cy = center.y.to_int() & !1;
        let imp_f = ((clock_ms / 28) as usize) % crate::materials::FX_IMPACT_FRAMES;
        let sz = (((r * Fixed::from_ratio(16, 10)).to_int() + 1) & !1).clamp(24, 56);
        crate::materials::with_impact_fx(false, imp_f, |tex| {
            p.blit_alpha(
                Rect::new(
                    Fixed::from_int(cx - sz / 2),
                    Fixed::from_int(cy - sz / 2),
                    Fixed::from_int(sz),
                    Fixed::from_int(sz),
                ),
                tex,
                alpha,
            );
        });
        super::conflict_bars(p, center, r, alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_uniform(name: &str, rows: &[&[u8]], expected_w: usize, valid: &[u8]) {
        assert!(!rows.is_empty(), "{name} empty");
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(
                row.len(),
                expected_w,
                "{name} row {i} length {} != {expected_w}",
                row.len()
            );
            for &b in *row {
                assert!(
                    b == b'.' || valid.contains(&b),
                    "{name} row {i} has unmapped byte {:?}",
                    b as char
                );
            }
        }
    }

    #[test]
    fn every_sky_sprite_grid_is_rectangular_and_mapped() {
        assert_uniform("cleaver", CLEAVER_GRID, 30, b"ksmlegrcwutby");
        assert_uniform("sword", SWORD_GRID, 19, b"ksmlegbyuwr");
        assert_uniform("egg", EGG_GRID, 22, b"kghlsdomv");
        assert_uniform("boulder", BOULDER_GRID, 26, b"khlmsda");
        assert_uniform("calendar", CALENDAR_GRID, 24, b"kegscrdhp");
        assert_uniform("sticky", STICKY_GRID, 23, b"khysdorcg");
        assert_uniform("ember", EMBER_GRID, 22, b"kdmroygw");
        assert_uniform("codeblock", CODEBLOCK_GRID, 26, b"khcbdrygmsw");
        assert_uniform("pager", PAGER_GRID, 26, b"khmcslgard");
        assert_uniform("palm", PALM_GRID, 24, b"khsdwcb");
    }
}
