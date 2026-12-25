//! Compile-time 3D voxel furniture, interactive office props, and pedestal
//! plinths for Tower of Crunch & Classic arena encounters.
//!
//! Every model is baked at compile time into a zero-alloc `PreparedSpriteStack`
//! using the shared 16-slot dual-bank lighting palette (`light`/`dark`), so
//! room furniture depth-sorts, casts shadows, and parallax-tilts identically to
//! heroes and bosses in both Top-Down and 3D Third-Person views.

use super::VoxelModel;
use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EMBER, EYE, GLOW, GOLD, INK, STEEL, STEEL_LO,
    TRIM, TRIM_HI, slots,
};
use super::sculpt::{
    CX, CY, Scratch, blank, blob, block, carve, cone, cyl, paint_front, paint_top, put, ring,
    voxel_model,
};
use crate::data::Palette;
use crate::sim::props::PropKind;

mod office;

/// CubicleDesk: wooden/slate office desk with 4 legs, cyan glowing monitor,
/// keyboard deck, and tiny coffee mug on the corner.
const fn cubicle_desk() -> Scratch {
    let mut g = blank();
    // Four sturdy steel legs (z = 0..8)
    block(&mut g, [16, 20, 0], [18, 22, 8], STEEL_LO);
    block(&mut g, [37, 20, 0], [39, 22, 8], STEEL_LO);
    block(&mut g, [16, 33, 0], [18, 35, 8], STEEL_LO);
    block(&mut g, [37, 33, 0], [39, 35, 8], STEEL_LO);
    // Modesty back panel
    block(&mut g, [18, 33, 2], [37, 34, 8], BODY_LO);
    // Warm wood / laminate tabletop (z = 9..11)
    block(&mut g, [15, 19, 9], [40, 36, 11], BODY);
    paint_top(&mut g, 16, 39, 20, 35, 0, BODY_HI);
    // Keyboard + mouse pad near the front edge
    block(&mut g, [21, 21, 12], [32, 24, 12], STEEL_LO);
    paint_top(&mut g, 22, 31, 22, 23, 0, EYE);
    block(&mut g, [34, 22, 12], [36, 24, 12], STEEL);
    // Monitor stand + wide widescreen monitor with bright cyan code display
    block(&mut g, [26, 30, 12], [29, 32, 14], STEEL_LO);
    block(&mut g, [20, 29, 14], [35, 32, 23], STEEL_LO);
    block(&mut g, [21, 28, 15], [34, 29, 22], ACCENT);
    // Subtle code lines + glowing status LED on the monitor bezel
    paint_front(&mut g, 23, 30, 20, 20, 1, GLOW);
    paint_front(&mut g, 23, 32, 18, 18, 1, EYE);
    paint_front(&mut g, 23, 28, 16, 16, 1, GLOW);
    put(&mut g, 33, 28, 14, GOLD);
    // Brass desk drawer pulls along the front apron
    put(&mut g, 19, 19, 10, GOLD);
    put(&mut g, 36, 19, 10, GOLD);
    // Tiny steaming mug on the left corner
    block(&mut g, [17, 23, 12], [19, 25, 14], BONE);
    put(&mut g, 18, 24, 14, EMBER);
    put(&mut g, 18, 24, 16, EYE);
    g
}

/// LootServerBlue: tall dark-steel server rack cabinet with glowing cyan LED
/// blade rows and top cooling fan grille.
const fn loot_server_blue() -> Scratch {
    let mut g = blank();
    // Base plinth + tall chassis (z = 0..27)
    block(&mut g, [19, 19, 0], [36, 36, 2], STEEL_LO);
    block(&mut g, [20, 20, 2], [35, 35, 26], BODY_LO);
    block(&mut g, [21, 20, 3], [34, 34, 25], BODY);
    // Corner steel rails
    block(&mut g, [20, 20, 2], [21, 21, 26], STEEL);
    block(&mut g, [34, 20, 2], [35, 21, 26], STEEL);
    block(&mut g, [20, 34, 2], [21, 35, 26], STEEL_LO);
    block(&mut g, [34, 34, 2], [35, 35, 26], STEEL_LO);
    // 5 horizontal blade bays with glowing cyan LED indicators on the front face
    let mut z = 5;
    while z <= 21 {
        block(&mut g, [22, 19, z], [33, 20, z + 1], INK);
        put(&mut g, 23, 19, z + 1, GLOW);
        put(&mut g, 25, 19, z + 1, ACCENT_HI);
        block(&mut g, [28, 19, z], [32, 19, z], ACCENT);
        z += 4;
    }
    // Top roof + gold power bus bar + glowing blue ventilation fan ring
    block(&mut g, [20, 20, 26], [35, 35, 27], STEEL_LO);
    block(&mut g, [22, 20, 27], [33, 21, 27], GOLD);
    put(&mut g, 21, 20, 24, EYE);
    ring(&mut g, [CX, CY], [4, 4], [7, 7], 27, 28, ACCENT_HI);
    blob(&mut g, [CX, CY, 27], [3, 3, 2], 2, GLOW);
    g
}

/// ServerRackBurning: heavy charred ProdOutage mainframe rack with breached
/// molten-orange blade bays, glowing side heat louvers, crimson alarm bar, and
/// ruptured top exhaust chimney venting core embers.
const fn server_rack_burning() -> Scratch {
    let mut g = blank();
    // Heavy scorched plinth + armored chassis (z = 0..26)
    block(&mut g, [17, 17, 0], [38, 38, 2], STEEL_LO);
    block(&mut g, [18, 18, 2], [37, 37, 26], BODY_LO);
    block(&mut g, [19, 19, 3], [36, 36, 25], BODY);
    // Reinforced corner steel rails with heat-reddened upper braces
    block(&mut g, [18, 18, 2], [19, 19, 26], STEEL);
    block(&mut g, [36, 18, 2], [37, 19, 26], STEEL);
    block(&mut g, [18, 36, 2], [19, 37, 26], STEEL_LO);
    block(&mut g, [36, 36, 2], [37, 37, 26], STEEL_LO);
    block(&mut g, [18, 18, 19], [19, 19, 23], TRIM);
    block(&mut g, [36, 18, 19], [37, 19, 23], TRIM);
    // Side industrial ventilation louvers glowing with furnace heat inside
    let mut sz = 6;
    while sz <= 20 {
        block(&mut g, [18, 22, sz], [19, 33, sz + 1], INK);
        block(&mut g, [19, 24, sz], [19, 31, sz], EMBER);
        block(&mut g, [36, 22, sz], [37, 33, sz + 1], INK);
        block(&mut g, [36, 24, sz], [36, 31, sz], EMBER);
        sz += 4;
    }
    // Lower front blade bay (z = 4..7): buckled cabinet with fault LEDs
    block(&mut g, [20, 17, 4], [35, 19, 7], INK);
    block(&mut g, [22, 17, 5], [33, 18, 6], BODY_HI);
    put(&mut g, 21, 17, 6, TRIM_HI);
    put(&mut g, 23, 17, 6, GOLD);
    put(&mut g, 34, 17, 6, EMBER);
    // Middle front bays (z = 10..17): BREACHED molten server cavity!
    carve(&mut g, [21, 17, 10], [34, 22, 17]);
    block(&mut g, [21, 22, 10], [34, 23, 17], EMBER);
    block(&mut g, [23, 21, 11], [32, 22, 16], ACCENT);
    block(&mut g, [25, 20, 12], [30, 21, 15], GLOW);
    // Warped hanging steel frame rib + molten lip along the breach
    block(&mut g, [26, 18, 12], [28, 19, 17], STEEL_LO);
    put(&mut g, 22, 18, 10, EMBER);
    put(&mut g, 33, 18, 10, EMBER);
    put(&mut g, 24, 18, 17, TRIM_HI);
    put(&mut g, 31, 18, 17, GOLD);
    // Upper front bay (z = 19..23): blistered blade strip with crimson emergency bar
    block(&mut g, [20, 17, 19], [35, 19, 23], INK);
    block(&mut g, [21, 17, 20], [34, 18, 20], TRIM);
    block(&mut g, [22, 17, 22], [33, 18, 22], TRIM_HI);
    put(&mut g, 24, 17, 22, GLOW);
    put(&mut g, 31, 17, 22, GLOW);
    // Scorched roof + exposed copper bus bars + ruptured glowing exhaust chimney (z = 26..29)
    block(&mut g, [18, 18, 26], [37, 37, 27], STEEL_LO);
    block(&mut g, [20, 18, 27], [35, 19, 28], TRIM_HI);
    block(&mut g, [21, 20, 27], [22, 34, 28], GOLD);
    block(&mut g, [33, 20, 27], [34, 34, 28], GOLD);
    carve(&mut g, [23, 23, 25], [32, 32, 28]);
    ring(&mut g, [CX, CY], [5, 5], [8, 8], 27, 29, STEEL);
    ring(&mut g, [CX, CY], [4, 4], [6, 6], 27, 28, TRIM);
    blob(&mut g, [CX, CY, 26], [4, 4, 2], 2, EMBER);
    blob(&mut g, [CX, CY, 27], [2, 2, 2], 2, GLOW);
    g
}

/// ServerRackOnline: restored ProdOutage mainframe rack with clean slate-steel
/// chassis, 5 steady emerald status blade bays, and glowing coolant fan ring.
const fn server_rack_online() -> Scratch {
    let mut g = blank();
    // Matching armored plinth & chassis footprint (z = 0..26)
    block(&mut g, [17, 17, 0], [38, 38, 2], STEEL_LO);
    block(&mut g, [18, 18, 2], [37, 37, 26], BODY_LO);
    block(&mut g, [19, 19, 3], [36, 36, 25], BODY);
    // Clean brushed steel corner rails
    block(&mut g, [18, 18, 2], [19, 19, 26], STEEL);
    block(&mut g, [36, 18, 2], [37, 19, 26], STEEL);
    block(&mut g, [18, 36, 2], [19, 37, 26], STEEL_LO);
    block(&mut g, [36, 36, 2], [37, 37, 26], STEEL_LO);
    // Side airflow grilles glowing cool emerald-teal
    let mut sz = 6;
    while sz <= 20 {
        block(&mut g, [18, 22, sz], [19, 33, sz + 1], INK);
        block(&mut g, [19, 24, sz], [19, 31, sz], TRIM_HI);
        block(&mut g, [36, 22, sz], [37, 33, sz + 1], INK);
        block(&mut g, [36, 24, sz], [36, 31, sz], TRIM_HI);
        sz += 4;
    }
    // 5 tidy horizontal server blade arrays with emerald LED status strips
    let mut z = 5;
    while z <= 21 {
        block(&mut g, [20, 17, z], [35, 19, z + 1], INK);
        put(&mut g, 21, 17, z + 1, GLOW);
        put(&mut g, 23, 17, z + 1, ACCENT_HI);
        block(&mut g, [26, 17, z], [34, 17, z], ACCENT);
        z += 4;
    }
    // Intact steel roof, copper bus rail, and cool emerald cooling fan ring
    block(&mut g, [18, 18, 26], [37, 37, 27], STEEL_LO);
    block(&mut g, [21, 18, 27], [34, 19, 27], GOLD);
    ring(&mut g, [CX, CY], [5, 5], [8, 8], 27, 28, STEEL);
    ring(&mut g, [CX, CY], [3, 3], [5, 5], 27, 28, ACCENT_HI);
    blob(&mut g, [CX, CY, 27], [3, 3, 2], 2, GLOW);
    g
}

/// ExplosiveBattery: chunky crimson/amber lithium hazard power pack with
/// twin hazard stripes and top warning beacon.
const fn explosive_battery() -> Scratch {
    let mut g = blank();
    // Heavy steel base + octagonal/rounded crimson drum
    cyl(&mut g, 4, [CX, CY], 10, 0, 2, STEEL_LO);
    cyl(&mut g, 4, [CX, CY], 9, 2, 19, BODY);
    // Twin bright yellow-gold hazard warning bands
    ring(&mut g, [CX, CY], [8, 8], [10, 10], 5, 7, GOLD);
    ring(&mut g, [CX, CY], [8, 8], [10, 10], 13, 15, GOLD);
    // Front charge-core window glowing bright ember/orange
    block(&mut g, [25, 19, 8], [30, 20, 12], INK);
    block(&mut g, [26, 18, 9], [29, 19, 11], EMBER);
    // Top cap + dual battery terminals + glowing fuse tip
    cyl(&mut g, 4, [CX, CY], 8, 20, 21, STEEL);
    block(&mut g, [23, 26, 22], [25, 29, 24], GOLD);
    block(&mut g, [30, 26, 22], [32, 29, 24], GOLD);
    blob(&mut g, [CX, CY, 23], [3, 3, 2], 2, GLOW);
    g
}

/// CoffeeMachine: dark-bronze/steel espresso brewer tower with drip tray,
/// steaming glass coffee carafe, and glowing amber gauge.
const fn coffee_machine() -> Scratch {
    let mut g = blank();
    // Drip tray base (z = 0..2)
    block(&mut g, [19, 19, 0], [36, 35, 2], STEEL_LO);
    paint_top(&mut g, 21, 34, 20, 25, 0, STEEL);
    // Back boiler column with chrome side panels & copper-gold trim (z = 2..22)
    block(&mut g, [20, 26, 2], [35, 35, 22], BODY);
    block(&mut g, [20, 27, 5], [21, 34, 19], STEEL);
    block(&mut g, [34, 27, 5], [35, 34, 19], STEEL);
    block(&mut g, [20, 26, 21], [35, 35, 22], GOLD);
    block(&mut g, [21, 27, 22], [34, 34, 24], TRIM);
    // Overhanging brew head (z = 15..22)
    block(&mut g, [20, 20, 15], [35, 27, 22], BODY_HI);
    // Glowing amber pressure gauge + power indicator on front brew head
    block(&mut g, [25, 19, 17], [30, 20, 20], INK);
    block(&mut g, [26, 19, 18], [29, 19, 19], GOLD);
    put(&mut g, 26, 19, 19, EYE);
    put(&mut g, 22, 19, 19, ACCENT_HI);
    put(&mut g, 33, 19, 19, GLOW);
    // Brewing spout + glass coffee carafe with specular highlight & rising steam
    block(&mut g, [27, 22, 12], [28, 24, 15], STEEL);
    cyl(&mut g, 2, [CX, 46], 5, 3, 10, TRIM_HI);
    cyl(&mut g, 2, [CX, 46], 4, 3, 8, INK);
    put(&mut g, 26, 20, 8, EYE);
    paint_top(&mut g, 26, 29, 22, 24, 0, EMBER);
    put(&mut g, 27, 23, 11, EYE);
    // Top cup warmer rim with two white espresso cups & warm crema
    block(&mut g, [22, 29, 24], [24, 31, 26], BONE);
    put(&mut g, 23, 30, 26, EMBER);
    block(&mut g, [31, 29, 24], [33, 31, 26], BONE);
    put(&mut g, 32, 30, 26, EMBER);
    g
}

/// OilDrum: ribbed charcoal-violet industrial barrel with metallic hoops
/// and glossy iridescent oil sheen on top.
const fn oil_drum() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 10, 0, 22, BODY);
    // Raised steel rolling hoops
    ring(&mut g, [CX, CY], [9, 9], [11, 11], 0, 1, STEEL_LO);
    ring(&mut g, [CX, CY], [9, 9], [11, 11], 7, 8, STEEL);
    ring(&mut g, [CX, CY], [9, 9], [11, 11], 14, 15, STEEL);
    ring(&mut g, [CX, CY], [9, 9], [11, 11], 21, 22, STEEL_LO);
    // Recessed top lid with glossy dark oil pool + golden bung cap
    carve(&mut g, [23, 23, 22], [32, 32, 22]);
    cyl(&mut g, 2, [CX, CY], 7, 21, 21, INK);
    put(&mut g, 25, 25, 22, ACCENT_HI);
    put(&mut g, 26, 25, 22, GLOW);
    block(&mut g, [30, 29, 22], [31, 30, 23], GOLD);
    g
}

/// CryoTank: frosted ice-cyan pressurized liquid nitrogen cylinder with
/// frost bands, pressure gauge, and top valve wheel.
const fn cryo_tank() -> Scratch {
    let mut g = blank();
    // Wide steel stand + rounded cryo canister
    cyl(&mut g, 2, [CX, CY], 10, 0, 2, STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 9, 2, 20, BODY);
    // Bright white frost condensation rings
    ring(&mut g, [CX, CY], [8, 8], [10, 10], 6, 7, EYE);
    ring(&mut g, [CX, CY], [8, 8], [10, 10], 14, 15, EYE);
    // Glowing cyan liquid-level sight glass on front
    block(&mut g, [26, 18, 8], [29, 20, 16], STEEL_LO);
    block(&mut g, [27, 18, 9], [28, 19, 15], GLOW);
    // Rounded dome shoulder + valve stem + cross wheel
    cone(&mut g, [CX, CY], [9, 9], [5, 5], 20, 23, BODY_HI);
    cyl(&mut g, 2, [CX, CY], 2, 23, 26, STEEL);
    block(&mut g, [24, 27, 26], [31, 28, 27], ACCENT_HI);
    block(&mut g, [27, 24, 26], [28, 31, 27], ACCENT_HI);
    g
}

/// StonePillar: imposing chiseled dark-slate architectural column with stepped
/// plinth, industrial yellow-black safety bumper band, fluted shaft, and optional
/// taped Meme/safety vertical poster on its cardinal faces (`poster`: 0=plain,
/// 1=MilkFrog/Doge gold-cream taped poster, 2=ThisIsFine/Hazard crimson poster).
const fn stone_pillar_styled(poster: u8) -> Scratch {
    let mut g = blank();
    // Wide stepped base plinth (z = 0..4)
    block(&mut g, [15, 15, 0], [40, 40, 2], BODY_LO);
    block(&mut g, [17, 17, 3], [38, 38, 4], STEEL_LO);
    // Tall fluted column shaft (z = 5..26)
    cyl(&mut g, 4, [CX, CY], 11, 5, 25, BODY);
    // Industrial yellow-black floor bumper stripe (z = 5..7)
    let mut bx = 18;
    while bx <= 36 {
        let ink = if ((bx / 3) & 1) == 0 { GOLD } else { INK };
        block(&mut g, [bx, 16, 5], [bx + 2, 17, 7], ink);
        block(&mut g, [bx, 38, 5], [bx + 2, 39, 7], ink);
        block(&mut g, [16, bx, 5], [17, bx + 2, 7], ink);
        block(&mut g, [38, bx, 5], [39, bx + 2, 7], ink);
        bx += 3;
    }
    // Vertical architectural highlight ribs on 4 cardinal faces
    block(&mut g, [26, 16, 8], [29, 18, 24], BODY_HI);
    block(&mut g, [26, 37, 8], [29, 39, 24], BODY_LO);
    block(&mut g, [16, 26, 8], [18, 29, 24], BODY_HI);
    block(&mut g, [37, 26, 8], [39, 29, 24], BODY_LO);
    // Subtle glowing gold corporate band near top
    ring(&mut g, [CX, CY], [10, 10], [12, 12], 22, 23, GOLD);
    if poster == 0 {
        block(&mut g, [27, 16, 10], [28, 16, 19], GLOW);
        block(&mut g, [16, 27, 10], [16, 28, 19], GLOW);
    } else if poster == 1 {
        // Taped cream/yellow MilkFrog / Doge vertical Meme poster on front & left!
        block(&mut g, [21, 16, 10], [34, 17, 21], INK);
        block(&mut g, [22, 16, 11], [33, 16, 20], BONE);
        block(&mut g, [24, 16, 13], [31, 16, 18], GOLD);
        put(&mut g, 25, 16, 17, ACCENT_HI);
        put(&mut g, 30, 16, 17, ACCENT_HI);
        put(&mut g, 26, 16, 17, INK);
        put(&mut g, 29, 16, 17, INK);
        block(&mut g, [25, 16, 13], [30, 16, 15], EYE);
        // Silver tape corners
        put(&mut g, 21, 16, 21, STEEL);
        put(&mut g, 34, 16, 21, STEEL);
        // Matching side poster on left face (for 3D camera orbits)
        block(&mut g, [16, 22, 11], [17, 33, 20], INK);
        block(&mut g, [16, 23, 12], [16, 32, 19], BONE);
        block(&mut g, [16, 25, 14], [16, 30, 18], GOLD);
    } else {
        // Taped crimson-orange "This Is Fine" / Hazard vertical poster!
        block(&mut g, [21, 16, 10], [34, 17, 21], INK);
        block(&mut g, [22, 16, 11], [33, 16, 20], EMBER);
        block(&mut g, [24, 16, 12], [31, 16, 17], GOLD);
        block(&mut g, [26, 16, 18], [29, 16, 19], INK);
        put(&mut g, 31, 16, 13, EYE);
        put(&mut g, 21, 16, 21, STEEL);
        put(&mut g, 34, 16, 21, STEEL);
        block(&mut g, [16, 22, 11], [17, 33, 20], INK);
        block(&mut g, [16, 23, 12], [16, 32, 19], EMBER);
        block(&mut g, [16, 25, 13], [16, 30, 17], GOLD);
    }
    // Flared capital crown (z = 26..30)
    block(&mut g, [17, 17, 26], [38, 38, 27], STEEL_LO);
    block(&mut g, [15, 15, 28], [40, 40, 30], BODY_HI);
    paint_top(&mut g, 18, 37, 18, 37, 0, STEEL);
    put(&mut g, 18, 18, 30, EYE);
    g
}

const fn stone_pillar() -> Scratch {
    stone_pillar_styled(0)
}

/// VendingShredder: purple-and-steel reroll vending kiosk with glowing neon
/// display window and arcade buttons.
const fn vending_shredder() -> Scratch {
    let mut g = blank();
    block(&mut g, [18, 19, 0], [37, 36, 26], BODY);
    block(&mut g, [19, 20, 26], [36, 35, 27], BODY_HI);
    // Glowing neon front display screen (z = 13..23)
    block(&mut g, [20, 18, 13], [35, 20, 23], STEEL_LO);
    block(&mut g, [21, 18, 14], [34, 19, 22], ACCENT);
    paint_front(&mut g, 23, 32, 19, 20, 1, GLOW);
    paint_front(&mut g, 25, 30, 16, 17, 1, EYE);
    // Paper-shredder slot + pickup tray (z = 3..9)
    block(&mut g, [21, 18, 3], [34, 20, 8], INK);
    block(&mut g, [22, 18, 10], [33, 19, 11], GOLD);
    g
}

/// Shopkeeper: cyber-merchant behind a sleek neon-trimmed Atrium Workbench
/// counter, complete with hooded cloak, glowing golden eyes, and holographic
/// workbench terminal.
const fn shopkeeper_counter() -> Scratch {
    let mut g = blank();
    // Sleek Atrium Workbench counter with gilded molding & glowing neon front strip
    block(&mut g, [14, 17, 0], [41, 25, 9], STEEL_LO);
    block(&mut g, [13, 16, 9], [42, 26, 11], BODY);
    block(&mut g, [13, 16, 11], [42, 17, 11], GOLD);
    // Glowing cyan neon front strip along the workbench
    block(&mut g, [15, 16, 5], [40, 17, 7], ACCENT_HI);
    // Small glowing holo-pad + catchlight on right side of counter
    block(&mut g, [34, 18, 12], [39, 23, 13], GLOW);
    put(&mut g, 35, 19, 13, EYE);
    // Merchant torso & cloak behind counter (z = 2..19)
    cyl(&mut g, 2, [CX, 62], 8, 2, 16, TRIM);
    // Merchant hooded head (z = 16..26)
    blob(&mut g, [CX, 62, 21], [7, 7, 6], 2, TRIM_HI);
    // Shadowed hood cavity + two bright glowing gold eyes looking forward
    block(&mut g, [24, 24, 18], [31, 26, 22], INK);
    put(&mut g, 25, 24, 20, GOLD);
    put(&mut g, 26, 24, 20, EYE);
    put(&mut g, 29, 24, 20, GOLD);
    put(&mut g, 30, 24, 20, EYE);
    // Floating gold coin badge above the hood
    ring(&mut g, [CX, 62], [2, 2], [4, 4], 27, 29, GOLD);
    put(&mut g, 27, 29, 29, EYE);
    g
}

/// PedestalPlinth: stepped obsidian & chrome altar pedestal with glowing
/// cyan/gold energy conduit ring and 4 gilded emitter prongs (the rotating 3D reward hovers above).
const fn pedestal_plinth() -> Scratch {
    let mut g = blank();
    // Broad octagonal base (z = 0..3)
    cyl(&mut g, 4, [CX, CY], 13, 0, 3, BODY_LO);
    // Recessed energy channel ring (z = 4..5)
    cyl(&mut g, 4, [CX, CY], 11, 4, 5, STEEL_LO);
    ring(&mut g, [CX, CY], [10, 10], [12, 12], 4, 5, ACCENT_HI);
    // Mid-pedestal column (z = 6..10)
    cyl(&mut g, 4, [CX, CY], 9, 6, 10, BODY);
    // Top display cap with 4 gilded emitter prongs & bright glowing emitter core (z = 11..14)
    cyl(&mut g, 4, [CX, CY], 11, 11, 12, STEEL);
    block(&mut g, [22, 22, 12], [23, 23, 14], GOLD);
    block(&mut g, [32, 22, 12], [33, 23, 14], GOLD);
    block(&mut g, [22, 32, 12], [23, 33, 14], GOLD);
    block(&mut g, [32, 32, 12], [33, 33, 14], GOLD);
    cyl(&mut g, 2, [CX, CY], 7, 13, 13, GLOW);
    block(&mut g, [27, 27, 13], [28, 28, 13], EYE);
    g
}

/// ElevatorPortal: golden twin-pillar elevator portal arch framing a
/// shimmering emerald ascent pad.
const fn elevator_portal() -> Scratch {
    let mut g = blank();
    // Floor platform pad (z = 0..2)
    block(&mut g, [14, 18, 0], [41, 37, 2], STEEL_LO);
    block(&mut g, [17, 21, 2], [38, 34, 2], ACCENT);
    // Twin vertical gold-trimmed elevator pillars on left & right (z = 2..26)
    block(&mut g, [14, 24, 2], [19, 31, 26], BODY);
    block(&mut g, [36, 24, 2], [41, 31, 26], BODY);
    block(&mut g, [15, 23, 4], [18, 24, 24], GOLD);
    block(&mut g, [37, 23, 4], [40, 24, 24], GOLD);
    // Overhead illuminated lintel arch (z = 25..30)
    block(&mut g, [13, 23, 25], [42, 32, 30], BODY_HI);
    block(&mut g, [19, 22, 26], [36, 23, 29], INK);
    // Glowing upward chevron indicator on top lintel
    put(&mut g, 27, 22, 28, GOLD);
    put(&mut g, 28, 22, 28, GOLD);
    put(&mut g, 26, 22, 27, GOLD);
    put(&mut g, 29, 22, 27, GOLD);
    put(&mut g, 25, 22, 26, GLOW);
    put(&mut g, 30, 22, 26, GLOW);
    g
}

/// GlitchRift: levitating jagged dark-violet crystal monolith surrounded by
/// floating cyan/magenta shard fragments.
const fn glitch_rift() -> Scratch {
    let mut g = blank();
    // Dark circular floor anchor
    cyl(&mut g, 2, [CX, CY], 10, 0, 1, INK);
    ring(&mut g, [CX, CY], [8, 8], [10, 10], 1, 2, ACCENT);
    // Floating jagged crystal obelisk (z = 5..29)
    cone(&mut g, [CX, CY], [2, 2], [8, 7], 5, 14, BODY);
    cone(&mut g, [CX, CY], [8, 7], [2, 2], 15, 29, BODY_HI);
    // Bright neon rift fissure down the center
    block(&mut g, [27, 22, 10], [28, 33, 24], GLOW);
    // Floating detached glitch pixel shards around it
    block(&mut g, [16, 24, 14], [18, 26, 17], ACCENT_HI);
    block(&mut g, [37, 29, 18], [39, 31, 21], EYE);
    block(&mut g, [20, 34, 22], [22, 36, 24], GLOW);
    g
}

/// TaintedCloset: tall ominous dark-obsidian wardrobe/closet with a glowing
/// magenta/crimson vertical light crack peeking between its double doors.
const fn tainted_closet() -> Scratch {
    let mut g = blank();
    // Wide dark cabinet body (z = 0..29)
    block(&mut g, [17, 20, 0], [38, 35, 28], BODY_LO);
    block(&mut g, [18, 21, 1], [37, 34, 27], BODY);
    // Ornate crown molding + base feet
    block(&mut g, [16, 19, 27], [39, 36, 29], STEEL_LO);
    block(&mut g, [16, 19, 0], [39, 36, 2], STEEL_LO);
    // Double front door panels + vertical glowing crimson/magenta seam crack!
    block(&mut g, [19, 19, 3], [26, 20, 26], TRIM);
    block(&mut g, [29, 19, 3], [36, 20, 26], TRIM);
    block(&mut g, [27, 19, 3], [28, 20, 26], GLOW);
    // Twin golden door handles + glowing eyes inside the crack
    put(&mut g, 25, 18, 14, GOLD);
    put(&mut g, 30, 18, 14, GOLD);
    put(&mut g, 27, 19, 19, EYE);
    put(&mut g, 28, 19, 19, EYE);
    g
}

/// PerformanceRoulette: retro-cyber KPI slot arcade cabinet with stepped
/// hazard plinth, glowing 3-reel jackpot display window, brass side pull lever
/// with ruby knob, crimson/cyan arcade deck buttons, and crowned neon marquee.
const fn performance_roulette() -> Scratch {
    let mut g = blank();
    // Stepped armored base plinth + coin payout hopper tray (z = 0..5)
    block(&mut g, [16, 17, 0], [39, 36, 2], STEEL_LO);
    block(&mut g, [17, 18, 2], [38, 35, 5], TRIM);
    block(&mut g, [22, 17, 2], [33, 19, 4], INK);
    block(&mut g, [24, 17, 2], [31, 18, 2], GOLD);
    // Main crimson-lacquer cabinet body with brushed corner pilasters (z = 5..24)
    block(&mut g, [17, 19, 5], [38, 35, 24], BODY);
    block(&mut g, [18, 20, 6], [37, 34, 23], BODY_HI);
    block(&mut g, [17, 19, 5], [18, 20, 24], STEEL);
    block(&mut g, [37, 19, 5], [38, 20, 24], STEEL);
    block(&mut g, [17, 34, 5], [18, 35, 24], STEEL_LO);
    block(&mut g, [37, 34, 5], [38, 35, 24], STEEL_LO);
    // Protruding ergonomic button deck (z = 10..12) with twin [G]/[H] arcade caps
    block(&mut g, [18, 16, 10], [37, 19, 12], STEEL_LO);
    paint_top(&mut g, 19, 36, 17, 19, 0, TRIM);
    block(&mut g, [21, 17, 13], [24, 18, 13], EMBER);
    block(&mut g, [31, 17, 13], [34, 18, 13], GLOW);
    put(&mut g, 27, 17, 13, GOLD);
    put(&mut g, 28, 17, 13, GOLD);
    // Recessed 3-reel KPI display window (z = 14..21) framed in gold trim
    block(&mut g, [19, 18, 13], [36, 20, 22], GOLD);
    carve(&mut g, [20, 18, 14], [35, 20, 21]);
    block(&mut g, [20, 20, 14], [35, 21, 21], INK);
    // Three luminous slot drums with crisp dark dividers and glowing jackpot pips
    block(&mut g, [21, 19, 15], [24, 20, 20], BONE);
    block(&mut g, [26, 19, 15], [29, 20, 20], BONE);
    block(&mut g, [31, 19, 15], [34, 20, 20], BONE);
    block(&mut g, [22, 19, 17], [23, 19, 18], ACCENT);
    block(&mut g, [27, 19, 17], [28, 19, 18], GOLD);
    block(&mut g, [32, 19, 17], [33, 19, 18], GLOW);
    // Center payline laser pips on left & right bezel
    put(&mut g, 19, 18, 17, EMBER);
    put(&mut g, 36, 18, 17, EMBER);
    // Iconic right-flank brass pull lever + raised crimson-gold handle sphere!
    block(&mut g, [39, 24, 13], [40, 27, 16], STEEL);
    block(&mut g, [40, 25, 14], [42, 26, 15], GOLD);
    block(&mut g, [41, 25, 15], [42, 26, 21], STEEL);
    blob(&mut g, [42, 26, 23], [2, 2, 2], 2, EMBER);
    put(&mut g, 42, 25, 24, GOLD);
    // Crowned neon KPI marquee arch + twin beacon studs (z = 24..29)
    block(&mut g, [17, 18, 24], [38, 35, 26], TRIM);
    block(&mut g, [19, 17, 25], [36, 19, 28], GOLD);
    block(&mut g, [20, 17, 26], [35, 18, 27], ACCENT_HI);
    put(&mut g, 23, 17, 26, GLOW);
    put(&mut g, 27, 17, 27, EYE);
    put(&mut g, 28, 17, 27, EYE);
    put(&mut g, 32, 17, 26, GLOW);
    block(&mut g, [20, 22, 26], [35, 33, 27], BODY_LO);
    put(&mut g, 21, 20, 28, GLOW);
    put(&mut g, 34, 20, 28, GLOW);
    g
}

/// RefactorTerminal: heavy dual-CRT retro-cyber mainframe CLI console with
/// ventilated base, glowing amber/cyan keyboard deck, angled twin code displays,
/// top magnetic tape reel, and cooling fins.
const fn refactor_terminal() -> Scratch {
    let mut g = blank();
    // Industrial ventilated pedestal base (z = 0..10)
    block(&mut g, [15, 18, 0], [40, 36, 2], STEEL_LO);
    block(&mut g, [16, 19, 2], [39, 35, 10], BODY_LO);
    block(&mut g, [18, 18, 3], [37, 19, 8], INK);
    block(&mut g, [20, 18, 4], [35, 18, 4], STEEL);
    block(&mut g, [20, 18, 6], [35, 18, 6], STEEL);
    block(&mut g, [20, 18, 8], [35, 18, 8], TRIM_HI);
    // Protruding angled CLI keyboard console deck (z = 10..13)
    block(&mut g, [15, 15, 10], [40, 22, 12], BODY);
    block(&mut g, [16, 16, 12], [39, 21, 12], STEEL_LO);
    // Mechanical keycap rows + glowing cyan trackball + amber execute key
    block(&mut g, [18, 17, 13], [31, 20, 13], STEEL);
    paint_top(&mut g, 19, 30, 18, 19, 0, BONE);
    block(&mut g, [33, 17, 13], [35, 19, 13], GOLD);
    put(&mut g, 37, 18, 13, GLOW);
    // Wide armored dual-CRT hood housing (z = 12..24)
    block(&mut g, [15, 21, 12], [40, 36, 24], BODY);
    block(&mut g, [16, 22, 13], [39, 35, 23], TRIM);
    block(&mut g, [15, 21, 12], [16, 22, 24], STEEL);
    block(&mut g, [39, 21, 12], [40, 22, 24], STEEL);
    // Left CRT: main glowing cyan CLI code refactor screen (`> git rebase`)
    block(&mut g, [17, 20, 14], [28, 22, 22], INK);
    block(&mut g, [18, 20, 15], [27, 21, 21], ACCENT);
    paint_front(&mut g, 19, 25, 20, 20, 1, GLOW);
    paint_front(&mut g, 19, 26, 18, 18, 1, EYE);
    paint_front(&mut g, 19, 23, 16, 16, 1, GLOW);
    // Right CRT: compact telemetry / diff purifier gauge
    block(&mut g, [30, 20, 14], [38, 22, 22], INK);
    block(&mut g, [31, 20, 15], [37, 21, 21], TRIM_HI);
    block(&mut g, [32, 20, 16], [33, 20, 19], GLOW);
    block(&mut g, [35, 20, 16], [36, 20, 20], GOLD);
    put(&mut g, 32, 20, 21, EYE);
    // Top roof heat-sink fins + spinning magnetic tape spool reel (z = 24..28)
    block(&mut g, [16, 22, 24], [39, 35, 25], STEEL_LO);
    let mut fx = 18;
    while fx <= 28 {
        block(&mut g, [fx, 24, 25], [fx + 1, 33, 27], STEEL);
        fx += 3;
    }
    ring(&mut g, [34, 29], [2, 2], [5, 5], 25, 28, GOLD);
    blob(&mut g, [34, 29, 26], [2, 2, 2], 2, GLOW);
    g
}

/// InternDesk: warm honey-oak junior workstation with steel legs, glowing open
/// mint-code laptop, articulated emerald banker desk lamp, a precarious stack of
/// 3 white coffee cups, and a bright front welcome nameplate.
const fn intern_desk() -> Scratch {
    let mut g = blank();
    // Four brushed-steel desk legs + rear privacy rail (z = 0..8)
    block(&mut g, [15, 20, 0], [17, 22, 8], STEEL_LO);
    block(&mut g, [38, 20, 0], [40, 22, 8], STEEL_LO);
    block(&mut g, [15, 34, 0], [17, 36, 8], STEEL_LO);
    block(&mut g, [38, 34, 0], [40, 36, 8], STEEL_LO);
    block(&mut g, [17, 34, 2], [38, 35, 8], BODY_LO);
    // Warm honey-oak tabletop (z = 9..11) + glowing emerald front badge plate
    block(&mut g, [14, 19, 9], [41, 37, 11], BODY);
    paint_top(&mut g, 15, 40, 20, 36, 0, BODY_HI);
    block(&mut g, [23, 18, 9], [32, 19, 11], TRIM);
    block(&mut g, [24, 18, 10], [31, 18, 10], ACCENT_HI);
    put(&mut g, 25, 18, 10, GOLD);
    put(&mut g, 30, 18, 10, GOLD);
    // Center open glowing laptop (base + angled glowing mint-green screen)
    block(&mut g, [23, 22, 12], [33, 28, 12], STEEL);
    paint_top(&mut g, 24, 32, 23, 26, 0, STEEL_LO);
    block(&mut g, [23, 28, 13], [33, 30, 20], STEEL_LO);
    block(&mut g, [24, 27, 14], [32, 28, 19], ACCENT);
    paint_front(&mut g, 25, 30, 18, 18, 1, GLOW);
    paint_front(&mut g, 25, 31, 16, 16, 1, EYE);
    paint_front(&mut g, 25, 28, 15, 15, 1, GLOW);
    // Articulated emerald banker desk lamp on the left corner (z = 12..24)
    block(&mut g, [16, 28, 12], [20, 32, 13], GOLD);
    block(&mut g, [17, 30, 14], [18, 31, 21], STEEL);
    block(&mut g, [18, 28, 21], [21, 30, 22], STEEL);
    block(&mut g, [18, 25, 21], [22, 29, 24], TRIM);
    paint_top(&mut g, 19, 21, 26, 28, 0, TRIM_HI);
    block(&mut g, [19, 26, 20], [21, 28, 20], GOLD);
    put(&mut g, 20, 27, 19, EYE);
    // Stack of 3 white coffee cups + sticky note pad on the right corner!
    block(&mut g, [35, 29, 12], [38, 32, 14], BONE);
    block(&mut g, [36, 30, 15], [38, 32, 16], BONE);
    block(&mut g, [35, 29, 17], [37, 31, 18], BONE);
    put(&mut g, 36, 30, 18, EMBER);
    block(&mut g, [35, 22, 12], [38, 25, 12], GOLD);
    g
}

/// TowerWallSolid: chunky 3D architectural office wall pillar/block for
/// 3D wall corners and accents (compact 24×24×24 voxel module).
const fn tower_wall_block() -> Scratch {
    let mut g = blank();
    block(&mut g, [16, 16, 0], [39, 39, 24], BODY);
    block(&mut g, [16, 16, 0], [39, 39, 3], BODY_LO);
    block(&mut g, [15, 15, 22], [40, 40, 25], BODY_HI);
    paint_top(&mut g, 17, 38, 17, 38, 0, STEEL_LO);
    block(&mut g, [16, 15, 12], [39, 16, 13], TRIM);
    g
}

// Spacing 384 = 1.5 world units/voxel (~36-40u wide on ground, matching sim radii 20-30u!).
voxel_model!(
    CUBICLE_DESK,
    cubicle_desk(),
    384,
    slots(Palette::new([152, 114, 82], [72, 54, 44], [64, 198, 245]))
);
voxel_model!(
    LOOT_SERVER_BLUE,
    loot_server_blue(),
    384,
    slots(Palette::new([46, 78, 128], [34, 48, 82], [76, 224, 255]))
);
voxel_model!(
    SERVER_RACK_BURNING,
    server_rack_burning(),
    400,
    slots(Palette::new([48, 40, 46], [218, 56, 38], [255, 172, 44]))
);
voxel_model!(
    SERVER_RACK_ONLINE,
    server_rack_online(),
    400,
    slots(Palette::new([46, 62, 82], [32, 162, 118], [88, 250, 176]))
);
voxel_model!(
    EXPLOSIVE_BATTERY,
    explosive_battery(),
    360,
    slots(Palette::new([212, 62, 48], [74, 44, 46], [255, 196, 54]))
);
voxel_model!(
    COFFEE_MACHINE,
    coffee_machine(),
    360,
    slots(Palette::new([112, 74, 54], [68, 44, 34], [242, 168, 72]))
);
voxel_model!(
    OIL_DRUM,
    oil_drum(),
    360,
    slots(Palette::new([66, 56, 86], [44, 38, 62], [192, 128, 242]))
);
voxel_model!(
    CRYO_TANK,
    cryo_tank(),
    360,
    slots(Palette::new(
        [76, 178, 232],
        [44, 112, 168],
        [176, 246, 255]
    ))
);
voxel_model!(
    STONE_PILLAR,
    stone_pillar(),
    400,
    slots(Palette::new(
        [108, 114, 138],
        [188, 152, 82],
        [148, 172, 214]
    ))
);
voxel_model!(
    STONE_PILLAR_POSTER_A,
    stone_pillar_styled(1),
    400,
    slots(Palette::new(
        [108, 114, 138],
        [246, 206, 56],
        [110, 202, 104]
    ))
);
voxel_model!(
    STONE_PILLAR_POSTER_B,
    stone_pillar_styled(2),
    400,
    slots(Palette::new([108, 114, 138], [232, 92, 54], [250, 188, 66]))
);
voxel_model!(
    VENDING_SHREDDER,
    vending_shredder(),
    384,
    slots(Palette::new([132, 68, 172], [68, 42, 98], [232, 148, 255]))
);
voxel_model!(
    SHOPKEEPER_COUNTER,
    shopkeeper_counter(),
    410,
    slots(Palette::new([48, 112, 132], [34, 62, 94], [86, 242, 228]))
);
voxel_model!(
    PEDESTAL_PLINTH,
    pedestal_plinth(),
    384,
    slots(Palette::new([54, 60, 88], [88, 96, 132], [108, 238, 206]))
);
voxel_model!(
    ELEVATOR_PORTAL,
    elevator_portal(),
    420,
    slots(Palette::new([64, 72, 102], [236, 192, 72], [76, 238, 186]))
);
voxel_model!(
    GLITCH_RIFT,
    glitch_rift(),
    400,
    slots(Palette::new([118, 44, 178], [46, 24, 86], [82, 242, 255]))
);
voxel_model!(
    TAINTED_CLOSET,
    tainted_closet(),
    400,
    slots(Palette::new([52, 24, 62], [78, 32, 82], [248, 66, 156]))
);
voxel_model!(
    TOWER_WALL_BLOCK,
    tower_wall_block(),
    400,
    slots(Palette::new([54, 58, 92], [96, 108, 154], [118, 222, 255]))
);
voxel_model!(
    PERFORMANCE_ROULETTE,
    performance_roulette(),
    396,
    slots(Palette::new([148, 42, 68], [46, 38, 64], [255, 198, 56]))
);
voxel_model!(
    REFACTOR_TERMINAL,
    refactor_terminal(),
    396,
    slots(Palette::new([42, 74, 98], [58, 114, 152], [76, 242, 212]))
);
voxel_model!(
    INTERN_DESK,
    intern_desk(),
    396,
    slots(Palette::new(
        [166, 122, 78],
        [52, 168, 116],
        [118, 250, 176]
    ))
);

/// Compile-time 3D voxel model for any interactive arena/tower prop.
pub fn prop_model(kind: PropKind) -> &'static VoxelModel {
    prop_model_variant(kind, 0)
}

/// Compile-time 3D voxel model for a prop with an optional deterministic visual
/// variant (used by `StonePillar` to show taped Meme/Hazard column posters).
pub fn prop_model_variant(kind: PropKind, variant: u8) -> &'static VoxelModel {
    match kind {
        PropKind::CubicleDesk => &CUBICLE_DESK,
        PropKind::LootServerBlue => &LOOT_SERVER_BLUE,
        PropKind::ExplosiveBattery => &EXPLOSIVE_BATTERY,
        PropKind::CoffeeMachine => &COFFEE_MACHINE,
        PropKind::OilDrum => &OIL_DRUM,
        PropKind::CryoTank => &CRYO_TANK,
        PropKind::StonePillar => match variant % 4 {
            1 | 2 => &STONE_PILLAR_POSTER_A,
            3 => &STONE_PILLAR_POSTER_B,
            _ => &STONE_PILLAR,
        },
        PropKind::VendingShredder => &VENDING_SHREDDER,
        PropKind::Shopkeeper => &SHOPKEEPER_COUNTER,
        PropKind::GlitchRift => &GLITCH_RIFT,
        PropKind::ElevatorPortal => &ELEVATOR_PORTAL,
        PropKind::TaintedCloset => &TAINTED_CLOSET,
        PropKind::Planter => &office::PLANTER,
        PropKind::TaskChair => &office::TASK_CHAIR,
        PropKind::Whiteboard => &office::WHITEBOARD,
        PropKind::Archive => &office::ARCHIVE,
        PropKind::TeaCart => &office::TEA_CART,
        PropKind::CableReel => &office::CABLE_REEL,
        PropKind::Couch => &office::COUCH,
        PropKind::Bollard => &office::BOLLARD,
        PropKind::CubiclePartition => &office::CUBICLE_PARTITION,
        PropKind::ConferenceTable => &office::CONFERENCE_TABLE,
        PropKind::ReceptionDesk => &office::RECEPTION_DESK,
        PropKind::WaterDispenser => &office::WATER_DISPENSER,
        PropKind::PerformanceRoulette => &PERFORMANCE_ROULETTE,
        PropKind::RefactorTerminal => &REFACTOR_TERMINAL,
        PropKind::InternDesk => &INTERN_DESK,
    }
}

/// Compile-time 3D voxel pedestal plinth model.
pub fn pedestal_model() -> &'static VoxelModel {
    &PEDESTAL_PLINTH
}

/// Compile-time 3D voxel architectural corner/wall pillar model.
pub fn tower_wall_model() -> &'static VoxelModel {
    &TOWER_WALL_BLOCK
}

/// Compile-time 3D voxel model for a burning ProdOutage server rack.
pub fn server_rack_burning_model() -> &'static VoxelModel {
    &SERVER_RACK_BURNING
}

/// Compile-time 3D voxel model for a restored ProdOutage server rack.
pub fn server_rack_online_model() -> &'static VoxelModel {
    &SERVER_RACK_ONLINE
}

/// All furniture models, for unit-test invariant verification.
#[cfg(test)]
pub fn all_furniture() -> [&'static VoxelModel; 33] {
    [
        &CUBICLE_DESK,
        &LOOT_SERVER_BLUE,
        &SERVER_RACK_BURNING,
        &SERVER_RACK_ONLINE,
        &EXPLOSIVE_BATTERY,
        &COFFEE_MACHINE,
        &OIL_DRUM,
        &CRYO_TANK,
        &STONE_PILLAR,
        &STONE_PILLAR_POSTER_A,
        &STONE_PILLAR_POSTER_B,
        &VENDING_SHREDDER,
        &SHOPKEEPER_COUNTER,
        &PEDESTAL_PLINTH,
        &ELEVATOR_PORTAL,
        &GLITCH_RIFT,
        &TAINTED_CLOSET,
        &TOWER_WALL_BLOCK,
        &PERFORMANCE_ROULETTE,
        &REFACTOR_TERMINAL,
        &INTERN_DESK,
        &office::PLANTER,
        &office::TASK_CHAIR,
        &office::WHITEBOARD,
        &office::ARCHIVE,
        &office::TEA_CART,
        &office::CABLE_REEL,
        &office::COUCH,
        &office::BOLLARD,
        &office::CUBICLE_PARTITION,
        &office::CONFERENCE_TABLE,
        &office::RECEPTION_DESK,
        &office::WATER_DISPENSER,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::types::Fixed;

    #[test]
    fn every_furniture_model_fits_stage_invariants() {
        let all = all_furniture();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(!std::ptr::eq(*a, *b), "two furniture models share a static");
            }
            let [w, d, h] = a.stack.extent();
            assert!(w <= 64 && d <= 64 && h <= 32, "extent {w}x{d}x{h}");
            assert_eq!(a.layers, h);
            assert!(a.stack.spacing_q8() > 0);
            let pivot = a.stack.pivot_q8();
            assert_eq!(pivot[0], i32::from(w) * 128);
            assert_eq!(pivot[1], i32::from(d) * 128);
            assert_eq!(pivot[2], 0);
            let levels = a.stack.levels();
            assert_eq!(levels.len(), 1);
            assert_eq!(levels[0].step(), 1);
            let samples: usize = (0..levels[0].layer_count())
                .map(|z| levels[0].layer(z).map_or(0, <[_]>::len))
                .sum();
            assert!(samples > 0, "furniture model {i} has no voxels");
            assert!(a.radius > Fixed::ZERO, "furniture model {i} radius");
            let palette = a.stack.palette();
            assert!(!palette.is_empty() && palette.len() <= 64);
            assert_eq!(a.light.len(), palette.len());
            assert_eq!(a.dark.len(), palette.len());
        }
    }
}
