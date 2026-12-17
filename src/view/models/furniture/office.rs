//! Distinct silhouettes from above as well as from the shoulder camera.
//! All faces point to the front of the scratch grid. The room turns them
//! towards the aisle when the stage instantiates them.
use super::*;

const fn planter() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 12, 0, 2, STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 14, 3, 8, TRIM);
    cyl(&mut g, 2, [CX, CY], 16, 9, 10, TRIM_HI);
    cyl(&mut g, 2, [CX, CY], 12, 10, 10, INK);
    block(&mut g, [27, 27, 11], [28, 28, 23], BODY_LO);
    let mut i = 0;
    while i < 7 {
        let [x, y, z] = [
            [9, 1, 6],
            [-7, 6, 9],
            [6, -7, 12],
            [-8, -5, 6],
            [0, 9, 5],
            [-1, -5, 14],
            [2, 5, 15],
        ][i];
        let mut n = 0;
        while n <= 8 {
            let (u, v) = (28 + x * n / 8, 28 + y * n / 8);
            let h = 10 + z * n / 8 + n * (8 - n) / 4;
            let w = if n > 6 || n < 2 { 1 } else { 2 };
            block(
                &mut g,
                [u - w, v - w, h - 2],
                [u + w, v + w, h],
                if i % 2 == 0 { BODY } else { ACCENT },
            );
            put(
                &mut g,
                u,
                v,
                h,
                if i % 2 == 0 { BODY_HI } else { ACCENT_HI },
            );
            n += 1;
        }
        i += 1;
    }
    g
}

const fn chair() -> Scratch {
    let mut g = blank();
    block(&mut g, [21, 27, 1], [34, 28, 2], STEEL_LO);
    block(&mut g, [27, 21, 1], [28, 34, 2], STEEL_LO);
    let mut i = 0;
    while i < 4 {
        let [x, y] = [[20, 27], [34, 27], [27, 20], [27, 34]][i];
        block(&mut g, [x, y, 0], [x + 1, y + 1, 1], INK);
        i += 1;
    }
    block(&mut g, [26, 26, 3], [29, 29, 7], STEEL);
    block(&mut g, [21, 21, 7], [34, 33, 9], TRIM);
    block(&mut g, [22, 21, 10], [33, 32, 10], BODY_HI);
    block(&mut g, [21, 32, 10], [34, 34, 21], BODY);
    block(&mut g, [22, 31, 12], [33, 31, 19], BODY_HI);
    block(&mut g, [24, 31, 15], [31, 31, 16], TRIM_HI);
    block(&mut g, [23, 32, 22], [32, 34, 22], ACCENT);
    block(&mut g, [19, 24, 9], [20, 31, 13], STEEL_LO);
    block(&mut g, [35, 24, 9], [36, 31, 13], STEEL_LO);
    g
}

const fn board() -> Scratch {
    let mut g = blank();
    let mut x = 16;
    while x <= 39 {
        block(&mut g, [x, 22, 0], [x + 1, 33, 1], STEEL_LO);
        block(&mut g, [x, 27, 1], [x + 1, 28, 13], STEEL);
        x += 22;
    }
    block(&mut g, [12, 26, 8], [43, 29, 28], STEEL_LO);
    block(&mut g, [13, 25, 9], [42, 26, 27], BODY_HI);
    block(&mut g, [13, 29, 9], [42, 29, 27], BODY);
    block(&mut g, [14, 23, 8], [41, 25, 8], STEEL);
    block(&mut g, [17, 23, 9], [21, 24, 9], EMBER);
    block(&mut g, [24, 23, 9], [27, 24, 9], ACCENT);
    // A tiny flowchart with two outputs and a rejected branch.
    block(&mut g, [16, 24, 17], [37, 24, 17], TRIM);
    block(&mut g, [29, 24, 14], [29, 24, 22], TRIM);
    block(&mut g, [29, 24, 22], [36, 24, 22], TRIM);
    block(&mut g, [17, 23, 15], [23, 24, 19], ACCENT);
    block(&mut g, [34, 23, 20], [39, 24, 23], GOLD);
    block(&mut g, [34, 23, 14], [39, 24, 17], EMBER);
    block(&mut g, [15, 24, 24], [24, 24, 25], TRIM);
    // The reverse faces the camera in the south row. A three-column
    // task board reads from that side too, without repeating the diagram.
    block(&mut g, [15, 30, 23], [38, 30, 24], TRIM);
    block(&mut g, [16, 30, 16], [20, 30, 21], GOLD);
    block(&mut g, [24, 30, 18], [29, 30, 21], ACCENT);
    block(&mut g, [25, 30, 12], [30, 30, 15], EMBER);
    block(&mut g, [33, 30, 16], [38, 30, 21], ACCENT);
    block(&mut g, [34, 28, 29], [39, 29, 30], ACCENT_HI);
    g
}

const fn archive() -> Scratch {
    let mut g = blank();
    block(&mut g, [17, 20, 0], [38, 35, 1], STEEL_LO);
    block(&mut g, [16, 20, 2], [39, 35, 26], BODY_LO);
    let mut z = 3;
    while z < 25 {
        block(&mut g, [17, 19, z], [38, 19, z + 6], BODY);
        block(&mut g, [17, 18, z + 6], [38, 18, z + 6], BODY_HI);
        block(&mut g, [20, 18, z + 2], [24, 18, z + 4], BONE);
        block(&mut g, [29, 17, z + 3], [35, 18, z + 4], STEEL_LO);
        block(&mut g, [29, 17, z + 4], [35, 17, z + 4], GOLD);
        z += 8;
    }
    block(&mut g, [16, 19, 27], [39, 35, 27], BODY_HI);
    block(&mut g, [19, 24, 28], [31, 33, 29], TRIM);
    block(&mut g, [19, 24, 30], [31, 33, 30], BONE);
    block(&mut g, [20, 29, 30], [27, 30, 30], STEEL);
    block(&mut g, [32, 24, 28], [34, 28, 29], ACCENT);
    g
}

const fn cart() -> Scratch {
    let mut g = blank();
    let mut x = 18;
    while x <= 37 {
        let mut y = 22;
        while y <= 33 {
            block(&mut g, [x, y, 0], [x + 1, y + 1, 2], INK);
            block(&mut g, [x, y, 3], [x + 1, y + 1, 15], STEEL);
            y += 11;
        }
        x += 19;
    }
    block(&mut g, [17, 21, 3], [39, 35, 5], TRIM);
    block(&mut g, [20, 23, 6], [26, 32, 9], BODY_LO);
    block(&mut g, [28, 23, 6], [34, 32, 9], BODY);
    block(&mut g, [17, 21, 13], [39, 35, 14], BODY_HI);
    block(&mut g, [37, 22, 16], [38, 34, 17], STEEL);
    cyl(&mut g, 2, [45, 58], 7, 15, 21, TRIM_HI);
    cyl(&mut g, 2, [45, 58], 6, 22, 23, STEEL_LO);
    block(&mut g, [25, 27, 19], [28, 28, 20], GOLD);
    let mut i = 0;
    while i < 3 {
        let [a, b] = [[31, 31], [33, 25], [27, 24]][i];
        block(&mut g, [a - 1, b - 1, 15], [a + 1, b + 1, 17], BONE);
        put(&mut g, a, b, 17, EMBER);
        i += 1;
    }
    g
}

const fn reel() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 22, 0, 2, TRIM);
    cyl(&mut g, 2, [CX, CY], 16, 3, 12, BODY_LO);
    let mut z = 4;
    while z <= 12 {
        cyl(&mut g, 2, [CX, CY], 18, z, z, BODY_HI);
        z += 2;
    }
    cyl(&mut g, 2, [CX, CY], 22, 13, 14, TRIM_HI);
    cyl(&mut g, 2, [CX, CY], 16, 15, 15, STEEL_LO);
    block(&mut g, [20, 27, 15], [35, 28, 15], ACCENT);
    block(&mut g, [27, 20, 15], [28, 35, 15], ACCENT);
    cyl(&mut g, 2, [CX, CY], 7, 15, 16, STEEL);
    cyl(&mut g, 2, [CX, CY], 4, 16, 16, INK);
    g
}

const fn couch() -> Scratch {
    let mut g = blank();
    block(&mut g, [11, 20, 0], [44, 35, 3], TRIM);
    block(&mut g, [10, 19, 4], [45, 36, 7], BODY_LO);
    block(&mut g, [10, 32, 8], [45, 36, 18], BODY);
    block(&mut g, [11, 32, 19], [44, 35, 19], BODY_HI);
    let mut x = 15;
    while x < 41 {
        block(&mut g, [x, 18, 8], [x + 11, 31, 11], BODY);
        block(&mut g, [x + 1, 19, 12], [x + 11, 30, 12], BODY_HI);
        block(&mut g, [x, 30, 12], [x + 11, 32, 17], BODY_HI);
        x += 14;
    }
    block(&mut g, [10, 19, 8], [14, 31, 14], BODY);
    block(&mut g, [41, 19, 8], [45, 31, 14], BODY);
    block(&mut g, [16, 24, 13], [21, 30, 18], ACCENT);
    block(&mut g, [17, 24, 18], [20, 27, 19], ACCENT_HI);
    g
}

const fn post() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 15, 0, 1, STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 11, 2, 3, STEEL);
    cyl(&mut g, 2, [CX, CY], 7, 4, 20, BODY);
    cyl(&mut g, 2, [CX, CY], 9, 10, 12, TRIM);
    cyl(&mut g, 2, [CX, CY], 10, 17, 20, ACCENT_HI);
    cyl(&mut g, 2, [CX, CY], 9, 21, 22, STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 6, 23, 24, GOLD);
    g
}

/// CubiclePartition: slim modular office desk divider with steel T-feet,
/// slate-fabric acoustic lower panel, and frosted cyan glass privacy screen.
const fn partition() -> Scratch {
    let mut g = blank();
    // Steel T-foot stabilizers at both ends
    block(&mut g, [11, 22, 0], [14, 33, 1], STEEL_LO);
    block(&mut g, [41, 22, 0], [44, 33, 1], STEEL_LO);
    // Vertical aluminum end posts + bottom rail
    block(&mut g, [11, 26, 1], [13, 29, 22], STEEL);
    block(&mut g, [42, 26, 1], [44, 29, 22], STEEL);
    block(&mut g, [13, 26, 1], [42, 29, 2], STEEL_LO);
    // Lower acoustic fabric panel (z = 3..13) with sticky note accents
    block(&mut g, [14, 26, 3], [41, 29, 13], BODY);
    paint_front(&mut g, 16, 39, 5, 11, 0, BODY_HI);
    block(&mut g, [17, 25, 8], [21, 26, 11], GOLD);
    block(&mut g, [34, 25, 7], [38, 26, 10], EMBER);
    // Mid aluminum transom + frosted privacy glass upper pane (z = 14..21)
    block(&mut g, [13, 26, 14], [42, 29, 15], STEEL);
    block(&mut g, [14, 27, 16], [41, 28, 21], ACCENT);
    paint_front(&mut g, 16, 38, 17, 20, 0, ACCENT_HI);
    put(&mut g, 19, 26, 19, EYE);
    put(&mut g, 35, 26, 18, EYE);
    // Top cap rail
    block(&mut g, [11, 26, 22], [44, 29, 23], STEEL_LO);
    g
}

/// ConferenceTable: rich dark walnut boardroom table module with brushed-steel
/// twin pedestals, beveled tabletop, recessed brass cable hub, and meeting pads.
const fn conference_table() -> Scratch {
    let mut g = blank();
    // Brushed steel base sleds + vertical pedestals (z = 0..8)
    block(&mut g, [14, 21, 0], [18, 34, 1], STEEL_LO);
    block(&mut g, [37, 21, 0], [41, 34, 1], STEEL_LO);
    block(&mut g, [15, 25, 2], [17, 30, 8], STEEL);
    block(&mut g, [38, 25, 2], [40, 30, 8], STEEL);
    block(&mut g, [17, 26, 5], [38, 29, 7], STEEL_LO);
    // Wide walnut slab tabletop (z = 9..12)
    block(&mut g, [8, 15, 9], [47, 40, 10], BODY_LO);
    block(&mut g, [8, 15, 11], [47, 40, 12], BODY);
    paint_top(&mut g, 10, 45, 17, 38, 0, BODY_HI);
    // Center recessed steel/brass power & HDMI conference cable strip
    block(&mut g, [18, 26, 12], [37, 29, 12], STEEL_LO);
    block(&mut g, [22, 27, 13], [26, 28, 13], GOLD);
    block(&mut g, [30, 27, 13], [33, 28, 13], ACCENT);
    // Open conference notebook + water glass on opposite ends
    block(&mut g, [11, 18, 13], [16, 23, 13], BONE);
    block(&mut g, [40, 32, 13], [44, 37, 13], STEEL);
    put(&mut g, 42, 34, 14, GLOW);
    g
}

/// ReceptionDesk: commanding L-stepped corporate lobby reception counter with
/// glowing cyan/gold front signage strip and dual monitors behind the riser.
const fn reception_desk() -> Scratch {
    let mut g = blank();
    // Base kickplate + deep navy counter carcass (z = 0..17)
    block(&mut g, [8, 17, 0], [47, 38, 2], STEEL_LO);
    block(&mut g, [7, 16, 2], [48, 37, 11], BODY_LO);
    block(&mut g, [8, 16, 3], [47, 36, 11], BODY);
    // Inner work desktop surface (z = 11..12)
    paint_top(&mut g, 9, 46, 23, 36, 0, TRIM);
    // Raised front privacy riser wall (y = 16..22, z = 12..18)
    block(&mut g, [7, 16, 12], [48, 22, 18], BODY);
    block(&mut g, [7, 15, 18], [48, 23, 19], BODY_HI);
    // Glowing corporate front signage stripe + gold trim emblem!
    block(&mut g, [11, 15, 7], [44, 16, 8], GOLD);
    block(&mut g, [16, 15, 12], [39, 16, 15], INK);
    block(&mut g, [18, 15, 13], [26, 15, 14], GLOW);
    block(&mut g, [29, 15, 13], [37, 15, 14], ACCENT_HI);
    // Dual lobby monitors tucked behind the front riser
    block(&mut g, [14, 24, 12], [23, 26, 19], STEEL_LO);
    block(&mut g, [15, 25, 13], [22, 26, 18], ACCENT);
    block(&mut g, [32, 24, 12], [41, 26, 19], STEEL_LO);
    block(&mut g, [33, 25, 13], [40, 26, 18], ACCENT);
    // Small welcome bell / phone on top ledge
    block(&mut g, [41, 17, 20], [44, 20, 21], GOLD);
    g
}

/// WaterDispenser: chilled office water cooler tower with drip tray, red/blue
/// taps, and tall glowing translucent-cyan 5-gallon water jug on top.
const fn water_dispenser() -> Scratch {
    let mut g = blank();
    // White-slate tower cabinet (z = 0..17)
    block(&mut g, [20, 20, 0], [35, 35, 2], STEEL_LO);
    block(&mut g, [21, 21, 2], [34, 34, 17], BODY);
    paint_front(&mut g, 22, 33, 3, 16, 0, BODY_HI);
    // Recessed cup alcove + drip grate + cold(cyan)/hot(red) taps!
    carve(&mut g, [23, 20, 9], [32, 24, 14]);
    block(&mut g, [23, 21, 8], [32, 24, 9], STEEL_LO);
    put(&mut g, 25, 22, 14, ACCENT_HI);
    put(&mut g, 30, 22, 14, EMBER);
    // Top jug collar + tall glowing cyan 5-gallon bottle (z = 18..29)
    cyl(&mut g, 2, [CX, CY], 7, 17, 18, STEEL);
    cyl(&mut g, 2, [CX, CY], 7, 19, 27, ACCENT);
    ring(&mut g, [CX, CY], [6, 6], [7, 7], 22, 23, ACCENT_HI);
    cyl(&mut g, 2, [CX, CY], 5, 28, 29, GLOW);
    paint_front(&mut g, 24, 26, 20, 26, 1, EYE);
    g
}

voxel_model!(
    PLANTER,
    planter(),
    356,
    slots(Palette::new([47, 151, 95], [175, 100, 57], [110, 195, 92]))
);
voxel_model!(
    TASK_CHAIR,
    chair(),
    352,
    slots(Palette::new([62, 102, 162], [44, 56, 90], [79, 192, 219]))
);
voxel_model!(
    WHITEBOARD,
    board(),
    368,
    slots(Palette::new([174, 197, 207], [43, 54, 91], [29, 118, 179]))
);
voxel_model!(
    ARCHIVE,
    archive(),
    366,
    slots(Palette::new([100, 128, 149], [86, 41, 71], [240, 81, 74]))
);
voxel_model!(
    TEA_CART,
    cart(),
    356,
    slots(Palette::new([180, 114, 65], [98, 56, 49], [242, 218, 146]))
);
voxel_model!(
    CABLE_REEL,
    reel(),
    350,
    slots(Palette::new([218, 101, 44], [77, 89, 113], [232, 175, 54]))
);
voxel_model!(
    COUCH,
    couch(),
    352,
    slots(Palette::new([47, 122, 123], [49, 40, 64], [239, 155, 45]))
);
voxel_model!(
    BOLLARD,
    post(),
    368,
    slots(Palette::new([176, 121, 52], [51, 47, 66], [239, 185, 85]))
);
voxel_model!(
    CUBICLE_PARTITION,
    partition(),
    364,
    slots(Palette::new(
        [74, 88, 114],
        [126, 146, 176],
        [118, 214, 240]
    ))
);
voxel_model!(
    CONFERENCE_TABLE,
    conference_table(),
    384,
    slots(Palette::new([112, 68, 44], [156, 102, 66], [96, 198, 232]))
);
voxel_model!(
    RECEPTION_DESK,
    reception_desk(),
    396,
    slots(Palette::new([48, 76, 128], [186, 142, 92], [86, 224, 248]))
);
voxel_model!(
    WATER_DISPENSER,
    water_dispenser(),
    368,
    slots(Palette::new(
        [206, 216, 228],
        [134, 152, 176],
        [76, 214, 248]
    ))
);
