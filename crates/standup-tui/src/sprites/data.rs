use ratatui::style::Color;

use super::{SpriteFrame, SpriteSheet};

// ── Color palette ──
// Using Indexed colors for richer Stardew-style palette
const N: Option<Color> = None; // transparent
const SK: Option<Color> = Some(Color::Indexed(180)); // skin (warm peach)
const HR: Option<Color> = Some(Color::Indexed(94)); // brown hair
const BK: Option<Color> = Some(Color::Indexed(236)); // black/dark
const WH: Option<Color> = Some(Color::Indexed(255)); // white
const GY: Option<Color> = Some(Color::Indexed(245)); // light gray
const EY: Option<Color> = Some(Color::Indexed(234)); // eyes (dark)

// PM colors (navy suit, red tie)
const P1: Option<Color> = Some(Color::Indexed(24)); // navy blue
const P2: Option<Color> = Some(Color::Indexed(160)); // red tie
const P3: Option<Color> = Some(Color::Indexed(25)); // lighter navy

// UX colors (magenta beret, purple top)
const U1: Option<Color> = Some(Color::Indexed(133)); // magenta/purple
const U2: Option<Color> = Some(Color::Indexed(97)); // darker purple
const U3: Option<Color> = Some(Color::Indexed(220)); // pencil yellow

// Architect colors (blue hard hat, gray vest)
const A1: Option<Color> = Some(Color::Indexed(33)); // bright blue hat
const A2: Option<Color> = Some(Color::Indexed(26)); // darker blue
const A3: Option<Color> = Some(Color::Indexed(248)); // vest gray

// Senior Dev colors (green hoodie)
const S1: Option<Color> = Some(Color::Indexed(34)); // green hoodie
const S2: Option<Color> = Some(Color::Indexed(28)); // darker green
const S3: Option<Color> = Some(Color::Indexed(240)); // laptop gray

// Jr. Dev colors (yellow cap, blue shirt)
const J1: Option<Color> = Some(Color::Indexed(220)); // yellow cap
const J2: Option<Color> = Some(Color::Indexed(74)); // blue shirt
const J3: Option<Color> = Some(Color::Indexed(130)); // coffee brown

// QE colors (red glasses, teal shirt)
const K1: Option<Color> = Some(Color::Indexed(196)); // red glasses
const K2: Option<Color> = Some(Color::Indexed(37)); // teal shirt
const K3: Option<Color> = Some(Color::Indexed(253)); // notebook white

// ══════════════════════════════════════════════
// PM: Business person with tie and clipboard
// 10x12 pixels
// ══════════════════════════════════════════════

static PM_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, HR, HR, HR, HR, N, N, N],       // hair top
        &[N, N, HR, HR, HR, HR, HR, HR, N, N],     // hair sides
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],     // forehead
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],     // eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],     // nose/mouth
        &[N, N, N, SK, SK, SK, SK, N, N, N],       // chin
        &[N, N, P1, P1, P2, P2, P1, P1, N, N],     // collar + tie
        &[N, P1, P1, P1, P2, P2, P1, P1, P1, N],   // chest + tie
        &[WH, P1, P1, P1, P1, P1, P1, P1, P1, WH], // arms + clipboard
        &[N, P1, P1, P3, P3, P3, P3, P1, P1, N],   // waist
        &[N, N, P3, P3, N, N, P3, P3, N, N],       // legs
        &[N, N, BK, BK, N, N, BK, BK, N, N],       // shoes
    ],
    width: 10,
    height: 12,
};

static PM_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N], // (bounce offset)
        &[N, N, N, HR, HR, HR, HR, N, N, N],
        &[N, N, HR, HR, HR, HR, HR, HR, N, N],
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, P1, P1, P2, P2, P1, P1, N, N],
        &[N, P1, P1, P1, P2, P2, P1, P1, P1, N],
        &[WH, P1, P1, P1, P1, P1, P1, P1, P1, WH],
        &[N, P1, P1, P3, P3, P3, P3, P1, P1, N],
        &[N, N, P3, P3, N, N, P3, P3, N, N],
    ],
    width: 10,
    height: 12,
};

pub static PM_IDLE: SpriteSheet = SpriteSheet { frames: &[PM_F1, PM_F2] };

// ══════════════════════════════════════════════
// UX: Artist with beret and pencil
// ══════════════════════════════════════════════

static UX_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, U1, U1, U1, U1, U1, N, N, N],     // beret top
        &[N, U1, U1, U1, U1, U1, U1, U1, N, N],   // beret
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],    // forehead + hair
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],    // eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],    // face
        &[N, N, N, SK, SK, SK, SK, N, N, N],      // chin
        &[N, N, U2, U2, U2, U2, U2, U2, N, N],    // collar
        &[N, U2, U2, U2, U2, U2, U2, U2, U2, N],  // torso
        &[N, U2, U2, U2, U2, U2, U2, U2, U2, U3], // arms + pencil
        &[N, N, U2, U2, U2, U2, U2, U2, N, U3],   // waist + pencil
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // legs
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // shoes
    ],
    width: 10,
    height: 12,
};

static UX_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N],
        &[N, N, U1, U1, U1, U1, U1, N, N, N],
        &[N, U1, U1, U1, U1, U1, U1, U1, N, N],
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, U2, U2, U2, U2, U2, U2, N, N],
        &[N, U2, U2, U2, U2, U2, U2, U2, U2, N],
        &[N, U2, U2, U2, U2, U2, U2, U2, U2, U3],
        &[N, N, U2, U2, U2, U2, U2, U2, N, U3],
        &[N, N, BK, BK, N, N, BK, BK, N, N],
    ],
    width: 10,
    height: 12,
};

pub static UX_IDLE: SpriteSheet = SpriteSheet { frames: &[UX_F1, UX_F2] };

// ══════════════════════════════════════════════
// Architect: Engineer with hard hat and blueprint
// ══════════════════════════════════════════════

static AR_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, A1, A1, A1, A1, A1, A1, N, N],    // hard hat top
        &[N, A1, A1, A2, A2, A2, A2, A1, A1, N],  // hard hat brim
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],    // forehead
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],    // eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],    // face
        &[N, N, N, SK, SK, SK, SK, N, N, N],      // chin/beard
        &[N, N, A3, A3, A3, A3, A3, A3, N, N],    // vest collar
        &[N, A3, A3, A3, A3, A3, A3, A3, A3, N],  // vest
        &[WH, A3, A3, P1, P1, P1, P1, A3, A3, N], // arms + blueprint
        &[WH, N, A3, A3, A3, A3, A3, A3, N, N],   // blueprint roll
        &[N, N, P1, P1, N, N, P1, P1, N, N],      // legs
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // boots
    ],
    width: 10,
    height: 12,
};

static AR_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N],
        &[N, N, A1, A1, A1, A1, A1, A1, N, N],
        &[N, A1, A1, A2, A2, A2, A2, A1, A1, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, A3, A3, A3, A3, A3, A3, N, N],
        &[N, A3, A3, A3, A3, A3, A3, A3, A3, N],
        &[WH, A3, A3, P1, P1, P1, P1, A3, A3, N],
        &[WH, N, A3, A3, A3, A3, A3, A3, N, N],
        &[N, N, P1, P1, N, N, P1, P1, N, N],
    ],
    width: 10,
    height: 12,
};

pub static ARCHITECT_IDLE: SpriteSheet = SpriteSheet { frames: &[AR_F1, AR_F2] };

// ══════════════════════════════════════════════
// Senior Dev: Hacker with hoodie and laptop
// ══════════════════════════════════════════════

static SD_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, S2, S2, S2, S2, S2, S2, N, N],   // hood top
        &[N, S2, S1, S1, S1, S1, S1, S1, S2, N], // hood sides
        &[N, S2, S1, SK, SK, SK, SK, S1, S2, N], // hooded face
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],   // eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],   // face
        &[N, N, N, SK, SK, SK, SK, N, N, N],     // chin
        &[N, N, S1, S1, S1, S1, S1, S1, N, N],   // hoodie
        &[N, S1, S1, S1, S1, S1, S1, S1, S1, N], // chest
        &[N, S1, SK, S3, S3, S3, S3, SK, S1, N], // hands + laptop
        &[N, N, S1, S3, S3, S3, S3, S1, N, N],   // laptop screen
        &[N, N, S2, S2, N, N, S2, S2, N, N],     // legs
        &[N, N, BK, BK, N, N, BK, BK, N, N],     // shoes
    ],
    width: 10,
    height: 12,
};

static SD_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N],
        &[N, N, S2, S2, S2, S2, S2, S2, N, N],
        &[N, S2, S1, S1, S1, S1, S1, S1, S2, N],
        &[N, S2, S1, SK, SK, SK, SK, S1, S2, N],
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, S1, S1, S1, S1, S1, S1, N, N],
        &[N, S1, S1, S1, S1, S1, S1, S1, S1, N],
        &[N, S1, SK, S3, S3, S3, S3, SK, S1, N],
        &[N, N, S1, S3, S3, S3, S3, S1, N, N],
        &[N, N, S2, S2, N, N, S2, S2, N, N],
    ],
    width: 10,
    height: 12,
};

pub static SENIOR_DEV_IDLE: SpriteSheet = SpriteSheet { frames: &[SD_F1, SD_F2] };

// ══════════════════════════════════════════════
// Jr. Dev: Student with cap and coffee
// ══════════════════════════════════════════════

static JD_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, J1, J1, J1, J1, N, N, N],      // cap top
        &[N, J1, J1, J1, J1, J1, J1, J1, J1, N],  // cap brim
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],    // forehead
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],    // eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],    // face (smile)
        &[N, N, N, SK, SK, SK, SK, N, N, N],      // chin
        &[N, N, J2, J2, J2, J2, J2, J2, N, N],    // shirt collar
        &[N, J2, J2, J2, J2, J2, J2, J2, J2, N],  // shirt
        &[N, J2, J2, J2, J2, J2, J2, J2, J2, J3], // arms + coffee
        &[N, N, J2, J2, J2, J2, J2, J2, N, J3],   // waist + mug
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // legs (jeans)
        &[N, N, GY, GY, N, N, GY, GY, N, N],      // sneakers
    ],
    width: 10,
    height: 12,
};

static JD_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N],
        &[N, N, N, J1, J1, J1, J1, N, N, N],
        &[N, J1, J1, J1, J1, J1, J1, J1, J1, N],
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],
        &[N, N, SK, EY, SK, SK, EY, SK, N, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, J2, J2, J2, J2, J2, J2, N, N],
        &[N, J2, J2, J2, J2, J2, J2, J2, J2, N],
        &[N, J2, J2, J2, J2, J2, J2, J2, J2, J3],
        &[N, N, J2, J2, J2, J2, J2, J2, N, J3],
        &[N, N, BK, BK, N, N, BK, BK, N, N],
    ],
    width: 10,
    height: 12,
};

pub static JR_DEV_IDLE: SpriteSheet = SpriteSheet { frames: &[JD_F1, JD_F2] };

// ══════════════════════════════════════════════
// QE: Quality engineer with glasses and notebook
// ══════════════════════════════════════════════

static QE_F1: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, HR, HR, HR, HR, N, N, N],      // hair top
        &[N, N, HR, HR, HR, HR, HR, HR, N, N],    // hair
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],    // forehead
        &[N, K1, SK, EY, SK, SK, EY, SK, K1, N],  // glasses + eyes
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],    // face
        &[N, N, N, SK, SK, SK, SK, N, N, N],      // chin
        &[N, N, K2, K2, K2, K2, K2, K2, N, N],    // shirt collar
        &[N, K2, K2, K2, K2, K2, K2, K2, K2, N],  // shirt
        &[K3, K2, K2, K2, K2, K2, K2, K2, K2, N], // notebook + arm
        &[K3, N, K2, K2, K2, K2, K2, K2, N, N],   // notebook
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // legs
        &[N, N, BK, BK, N, N, BK, BK, N, N],      // shoes
    ],
    width: 10,
    height: 12,
};

static QE_F2: SpriteFrame = SpriteFrame {
    pixels: &[
        &[N, N, N, N, N, N, N, N, N, N],
        &[N, N, N, HR, HR, HR, HR, N, N, N],
        &[N, N, HR, HR, HR, HR, HR, HR, N, N],
        &[N, N, HR, SK, SK, SK, SK, HR, N, N],
        &[N, K1, SK, EY, SK, SK, EY, SK, K1, N],
        &[N, N, SK, SK, SK, SK, SK, SK, N, N],
        &[N, N, N, SK, SK, SK, SK, N, N, N],
        &[N, N, K2, K2, K2, K2, K2, K2, N, N],
        &[N, K2, K2, K2, K2, K2, K2, K2, K2, N],
        &[K3, K2, K2, K2, K2, K2, K2, K2, K2, N],
        &[K3, N, K2, K2, K2, K2, K2, K2, N, N],
        &[N, N, BK, BK, N, N, BK, BK, N, N],
    ],
    width: 10,
    height: 12,
};

pub static QE_IDLE: SpriteSheet = SpriteSheet { frames: &[QE_F1, QE_F2] };

/// Get the idle sprite sheet for a given agent role.
#[cfg(test)]
pub fn idle_sheet(role: standup_core::agents::AgentRole) -> &'static SpriteSheet {
    match role {
        standup_core::agents::AgentRole::Pm => &PM_IDLE,
        standup_core::agents::AgentRole::Ux => &UX_IDLE,
        standup_core::agents::AgentRole::Architect => &ARCHITECT_IDLE,
        standup_core::agents::AgentRole::SeniorDev => &SENIOR_DEV_IDLE,
        standup_core::agents::AgentRole::JrDev => &JR_DEV_IDLE,
        standup_core::agents::AgentRole::Qe => &QE_IDLE,
    }
}

// ══════════════════════════════════════════════
// Daily sprite theme palettes
// ══════════════════════════════════════════════
//
// Each theme defines per-agent color remappings: [(from_index, to_index); 3] × 6 agents.
// Theme 0 = original colors (identity mapping, handled by skipping the remap).
// Agent order: PM, UX, Architect, Sr Dev, Jr Dev, QE.

/// Per-agent palette: 3 color swaps.
type AgentPalette = [(u8, u8); 3];

const THEME_WARM: [AgentPalette; 6] = [
    [(24, 52), (160, 220), (25, 88)],   // PM: burgundy suit, gold tie
    [(133, 209), (97, 167), (220, 34)], // UX: coral beret, green pencil
    [(33, 160), (26, 124), (248, 180)], // Architect: red hat, tan vest
    [(34, 33), (28, 26), (240, 248)],   // Sr Dev: blue hoodie, silver laptop
    [(220, 196), (74, 34), (130, 180)], // Jr Dev: red cap, green shirt
    [(196, 33), (37, 160), (253, 253)], // QE: blue glasses, red shirt
];

const THEME_COOL: [AgentPalette; 6] = [
    [(24, 22), (160, 33), (25, 28)],    // PM: forest suit, blue tie
    [(133, 37), (97, 30), (220, 208)],  // UX: teal beret, orange pencil
    [(33, 93), (26, 57), (248, 117)],   // Architect: purple hat, blue vest
    [(34, 208), (28, 172), (240, 33)],  // Sr Dev: orange hoodie, blue laptop
    [(220, 33), (74, 208), (130, 220)], // Jr Dev: blue cap, orange shirt
    [(196, 220), (37, 34), (253, 253)], // QE: gold glasses, green shirt
];

const THEME_PASTEL: [AgentPalette; 6] = [
    [(24, 67), (160, 213), (25, 31)],    // PM: teal suit, pink tie
    [(133, 142), (97, 100), (220, 196)], // UX: olive beret, red pencil
    [(33, 220), (26, 178), (248, 255)],  // Architect: yellow hat, white vest
    [(34, 160), (28, 124), (240, 236)],  // Sr Dev: red hoodie, dark laptop
    [(220, 34), (74, 133), (130, 255)],  // Jr Dev: green cap, purple shirt
    [(196, 93), (37, 208), (253, 253)],  // QE: purple glasses, orange shirt
];

/// Number of available themes (including original).
pub const NUM_THEMES: usize = 4;

const THEMES: [&[AgentPalette; 6]; 3] = [&THEME_WARM, &THEME_COOL, &THEME_PASTEL];

/// Generate themed sprites for all 6 agents.
/// Returns 6 entries, each with 2 frames (as Vec pixel data).
/// Theme 0 = original, themes 1-3 = palette swaps.
pub fn generate_themed_sprites(theme: usize) -> Vec<[Vec<Vec<Option<Color>>>; 2]> {
    let base_sheets =
        [&PM_IDLE, &UX_IDLE, &ARCHITECT_IDLE, &SENIOR_DEV_IDLE, &JR_DEV_IDLE, &QE_IDLE];

    if theme == 0 {
        // Original colors — just clone the static data
        return base_sheets
            .iter()
            .map(|sheet| {
                let f0 = frame_to_vec(sheet.frames[0]);
                let f1 = frame_to_vec(sheet.frames[1]);
                [f0, f1]
            })
            .collect();
    }

    let palettes = THEMES[theme.min(NUM_THEMES - 1) - 1];

    base_sheets
        .iter()
        .enumerate()
        .map(|(agent_idx, sheet)| {
            let palette = &palettes[agent_idx];
            let f0 = apply_palette(&sheet.frames[0], *palette);
            let f1 = apply_palette(&sheet.frames[1], *palette);
            [f0, f1]
        })
        .collect()
}

fn frame_to_vec(frame: SpriteFrame) -> Vec<Vec<Option<Color>>> {
    frame.pixels.iter().map(|row| row.to_vec()).collect()
}

fn apply_palette(frame: &SpriteFrame, palette: AgentPalette) -> Vec<Vec<Option<Color>>> {
    frame
        .pixels
        .iter()
        .map(|row| {
            row.iter()
                .map(|pixel| {
                    pixel.map(|color| {
                        if let Color::Indexed(idx) = color {
                            for (from, to) in palette {
                                if idx == from {
                                    return Color::Indexed(to);
                                }
                            }
                        }
                        color
                    })
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use standup_core::agents::AgentRole;

    use super::*;

    #[test]
    fn all_sprites_have_two_frames() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            assert_eq!(sheet.frames.len(), 2, "sprite for {role} should have 2 frames");
        }
    }

    #[test]
    fn all_sprites_are_10x12() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            for (i, frame) in sheet.frames.iter().enumerate() {
                assert_eq!(frame.width, 10, "frame {i} of {role} should be 10 wide");
                assert_eq!(frame.height, 12, "frame {i} of {role} should be 12 tall");
                assert_eq!(frame.pixels.len(), 12, "frame {i} of {role} should have 12 pixel rows");
                for (r, row) in frame.pixels.iter().enumerate() {
                    assert_eq!(row.len(), 10, "frame {i} row {r} of {role} should have 10 pixels");
                }
            }
        }
    }

    #[test]
    fn sprites_render_to_6_terminal_rows() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            let rendered = super::super::render_halfblock(sheet.frame_at(0));
            assert_eq!(rendered.len(), 6, "12 pixel rows -> 6 terminal rows for {role}");
        }
    }

    #[test]
    fn generate_themed_sprites_original() {
        let sprites = generate_themed_sprites(0);
        assert_eq!(sprites.len(), 6, "Should have 6 agents");
        for agent_sprites in &sprites {
            assert_eq!(agent_sprites[0].len(), 12, "Frame 0 should have 12 rows");
            assert_eq!(agent_sprites[1].len(), 12, "Frame 1 should have 12 rows");
            for row in &agent_sprites[0] {
                assert_eq!(row.len(), 10, "Each row should have 10 pixels");
            }
        }
    }

    #[test]
    fn generate_themed_sprites_warm() {
        let sprites = generate_themed_sprites(1);
        assert_eq!(sprites.len(), 6);
        // Warm theme should differ from original
        let original = generate_themed_sprites(0);
        // At least one pixel should differ (theme applies color swaps)
        let mut found_diff = false;
        'outer: for (a, b) in sprites.iter().zip(original.iter()) {
            for (r1, r2) in a[0].iter().zip(b[0].iter()) {
                for (p1, p2) in r1.iter().zip(r2.iter()) {
                    if p1 != p2 {
                        found_diff = true;
                        break 'outer;
                    }
                }
            }
        }
        assert!(found_diff, "Warm theme should differ from original");
    }

    #[test]
    fn generate_themed_sprites_cool() {
        let sprites = generate_themed_sprites(2);
        assert_eq!(sprites.len(), 6);
    }

    #[test]
    fn generate_themed_sprites_pastel() {
        let sprites = generate_themed_sprites(3);
        assert_eq!(sprites.len(), 6);
    }

    #[test]
    fn generate_themed_sprites_clamped() {
        // Theme index beyond range should be clamped
        let sprites = generate_themed_sprites(99);
        assert_eq!(sprites.len(), 6);
    }

    #[test]
    fn apply_palette_remaps_colors() {
        let frame = &PM_IDLE.frames[0];
        let palette = [(24, 196), (160, 33), (25, 28)];
        let result = apply_palette(frame, palette);
        assert_eq!(result.len(), 12);
        // Check that navy blue (24) was remapped to red (196)
        let mut found_remap = false;
        for row in &result {
            for pixel in row {
                if *pixel == Some(Color::Indexed(196)) {
                    found_remap = true;
                    break;
                }
            }
        }
        assert!(found_remap, "Palette should remap Indexed(24) to Indexed(196)");
    }

    #[test]
    fn idle_sheet_returns_correct_sheet() {
        assert_eq!(idle_sheet(AgentRole::Pm).frames[0].width, 10);
        assert_eq!(idle_sheet(AgentRole::Ux).frames[0].width, 10);
        assert_eq!(idle_sheet(AgentRole::Architect).frames[0].width, 10);
        assert_eq!(idle_sheet(AgentRole::SeniorDev).frames[0].width, 10);
        assert_eq!(idle_sheet(AgentRole::JrDev).frames[0].width, 10);
        assert_eq!(idle_sheet(AgentRole::Qe).frames[0].width, 10);
    }
}
