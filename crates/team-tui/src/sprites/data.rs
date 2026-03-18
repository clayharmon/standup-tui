use ratatui::style::Color;

use super::{SpriteFrame, SpriteSheet};

// Color aliases for compact sprite definitions
const C: Option<Color> = Some(Color::Cyan);
const M: Option<Color> = Some(Color::Magenta);
const B: Option<Color> = Some(Color::Blue);
const G: Option<Color> = Some(Color::Green);
const Y: Option<Color> = Some(Color::Yellow);
const R: Option<Color> = Some(Color::Red);
const W: Option<Color> = Some(Color::White);
const S: Option<Color> = Some(Color::Gray); // skin
const N: Option<Color> = None;

// ─── PM (Cyan): person with clipboard ───

static PM_F1_R0: &[Option<Color>] = &[N, N, C, C, N, N];
static PM_F1_R1: &[Option<Color>] = &[N, C, S, S, C, N];
static PM_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static PM_F1_R3: &[Option<Color>] = &[N, C, C, C, C, N];
static PM_F1_R4: &[Option<Color>] = &[W, C, C, C, C, W];
static PM_F1_R5: &[Option<Color>] = &[N, N, C, C, N, N];

static PM_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static PM_F2_R1: &[Option<Color>] = &[N, N, C, C, N, N];
static PM_F2_R2: &[Option<Color>] = &[N, C, S, S, C, N];
static PM_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static PM_F2_R4: &[Option<Color>] = &[N, C, C, C, C, N];
static PM_F2_R5: &[Option<Color>] = &[W, C, C, C, C, W];

pub static PM_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[PM_F1_R0, PM_F1_R1, PM_F1_R2, PM_F1_R3, PM_F1_R4, PM_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[PM_F2_R0, PM_F2_R1, PM_F2_R2, PM_F2_R3, PM_F2_R4, PM_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

// ─── UX (Magenta): person with pencil ───

static UX_F1_R0: &[Option<Color>] = &[N, N, M, M, N, N];
static UX_F1_R1: &[Option<Color>] = &[N, M, S, S, M, N];
static UX_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static UX_F1_R3: &[Option<Color>] = &[N, M, M, M, M, N];
static UX_F1_R4: &[Option<Color>] = &[N, M, M, M, M, Y];
static UX_F1_R5: &[Option<Color>] = &[N, N, M, M, N, N];

static UX_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static UX_F2_R1: &[Option<Color>] = &[N, N, M, M, N, N];
static UX_F2_R2: &[Option<Color>] = &[N, M, S, S, M, N];
static UX_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static UX_F2_R4: &[Option<Color>] = &[N, M, M, M, M, N];
static UX_F2_R5: &[Option<Color>] = &[N, M, M, M, M, Y];

pub static UX_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[UX_F1_R0, UX_F1_R1, UX_F1_R2, UX_F1_R3, UX_F1_R4, UX_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[UX_F2_R0, UX_F2_R1, UX_F2_R2, UX_F2_R3, UX_F2_R4, UX_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

// ─── Architect (Blue): person with blueprint ───

static AR_F1_R0: &[Option<Color>] = &[N, N, B, B, N, N];
static AR_F1_R1: &[Option<Color>] = &[N, B, S, S, B, N];
static AR_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static AR_F1_R3: &[Option<Color>] = &[N, B, B, B, B, N];
static AR_F1_R4: &[Option<Color>] = &[W, B, B, B, B, N];
static AR_F1_R5: &[Option<Color>] = &[N, N, B, B, N, N];

static AR_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static AR_F2_R1: &[Option<Color>] = &[N, N, B, B, N, N];
static AR_F2_R2: &[Option<Color>] = &[N, B, S, S, B, N];
static AR_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static AR_F2_R4: &[Option<Color>] = &[N, B, B, B, B, N];
static AR_F2_R5: &[Option<Color>] = &[W, B, B, B, B, N];

pub static ARCHITECT_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[AR_F1_R0, AR_F1_R1, AR_F1_R2, AR_F1_R3, AR_F1_R4, AR_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[AR_F2_R0, AR_F2_R1, AR_F2_R2, AR_F2_R3, AR_F2_R4, AR_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

// ─── Senior Dev (Green): person with laptop ───

static SD_F1_R0: &[Option<Color>] = &[N, N, G, G, N, N];
static SD_F1_R1: &[Option<Color>] = &[N, G, S, S, G, N];
static SD_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static SD_F1_R3: &[Option<Color>] = &[N, G, G, G, G, N];
static SD_F1_R4: &[Option<Color>] = &[N, G, G, G, G, N];
static SD_F1_R5: &[Option<Color>] = &[N, N, G, G, N, N];

static SD_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static SD_F2_R1: &[Option<Color>] = &[N, N, G, G, N, N];
static SD_F2_R2: &[Option<Color>] = &[N, G, S, S, G, N];
static SD_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static SD_F2_R4: &[Option<Color>] = &[N, G, G, G, G, N];
static SD_F2_R5: &[Option<Color>] = &[N, G, G, G, G, N];

pub static SENIOR_DEV_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[SD_F1_R0, SD_F1_R1, SD_F1_R2, SD_F1_R3, SD_F1_R4, SD_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[SD_F2_R0, SD_F2_R1, SD_F2_R2, SD_F2_R3, SD_F2_R4, SD_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

// ─── Junior Dev 1 (Yellow): person with coffee ───

static J1_F1_R0: &[Option<Color>] = &[N, N, Y, Y, N, N];
static J1_F1_R1: &[Option<Color>] = &[N, Y, S, S, Y, N];
static J1_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static J1_F1_R3: &[Option<Color>] = &[N, Y, Y, Y, Y, N];
static J1_F1_R4: &[Option<Color>] = &[N, Y, Y, Y, Y, N];
static J1_F1_R5: &[Option<Color>] = &[N, N, Y, Y, N, W];

static J1_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static J1_F2_R1: &[Option<Color>] = &[N, N, Y, Y, N, N];
static J1_F2_R2: &[Option<Color>] = &[N, Y, S, S, Y, N];
static J1_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static J1_F2_R4: &[Option<Color>] = &[N, Y, Y, Y, Y, N];
static J1_F2_R5: &[Option<Color>] = &[N, Y, Y, Y, Y, W];

pub static JUNIOR_DEV_1_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[J1_F1_R0, J1_F1_R1, J1_F1_R2, J1_F1_R3, J1_F1_R4, J1_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[J1_F2_R0, J1_F2_R1, J1_F2_R2, J1_F2_R3, J1_F2_R4, J1_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

// ─── Junior Dev 2 (Red): person with notebook ───

static J2_F1_R0: &[Option<Color>] = &[N, N, R, R, N, N];
static J2_F1_R1: &[Option<Color>] = &[N, R, S, S, R, N];
static J2_F1_R2: &[Option<Color>] = &[N, N, S, S, N, N];
static J2_F1_R3: &[Option<Color>] = &[N, R, R, R, R, N];
static J2_F1_R4: &[Option<Color>] = &[N, R, R, R, R, N];
static J2_F1_R5: &[Option<Color>] = &[W, N, R, R, N, N];

static J2_F2_R0: &[Option<Color>] = &[N, N, N, N, N, N];
static J2_F2_R1: &[Option<Color>] = &[N, N, R, R, N, N];
static J2_F2_R2: &[Option<Color>] = &[N, R, S, S, R, N];
static J2_F2_R3: &[Option<Color>] = &[N, N, S, S, N, N];
static J2_F2_R4: &[Option<Color>] = &[N, R, R, R, R, N];
static J2_F2_R5: &[Option<Color>] = &[W, R, R, R, R, N];

pub static JUNIOR_DEV_2_IDLE: SpriteSheet = SpriteSheet {
    frames: &[
        SpriteFrame {
            pixels: &[J2_F1_R0, J2_F1_R1, J2_F1_R2, J2_F1_R3, J2_F1_R4, J2_F1_R5],
            width: 6,
            height: 6,
        },
        SpriteFrame {
            pixels: &[J2_F2_R0, J2_F2_R1, J2_F2_R2, J2_F2_R3, J2_F2_R4, J2_F2_R5],
            width: 6,
            height: 6,
        },
    ],
};

/// Get the idle sprite sheet for a given agent role.
pub fn idle_sheet(role: team_core::agents::AgentRole) -> &'static SpriteSheet {
    match role {
        team_core::agents::AgentRole::Pm => &PM_IDLE,
        team_core::agents::AgentRole::Ux => &UX_IDLE,
        team_core::agents::AgentRole::Architect => &ARCHITECT_IDLE,
        team_core::agents::AgentRole::SeniorDev => &SENIOR_DEV_IDLE,
        team_core::agents::AgentRole::JuniorDev1 => &JUNIOR_DEV_1_IDLE,
        team_core::agents::AgentRole::JuniorDev2 => &JUNIOR_DEV_2_IDLE,
    }
}

#[cfg(test)]
mod tests {
    use team_core::agents::AgentRole;

    use super::*;

    #[test]
    fn all_sprites_have_two_frames() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            assert_eq!(sheet.frames.len(), 2, "sprite for {role} should have 2 frames");
        }
    }

    #[test]
    fn all_sprites_are_6x6() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            for (i, frame) in sheet.frames.iter().enumerate() {
                assert_eq!(frame.width, 6, "frame {i} of {role} should be 6 wide");
                assert_eq!(frame.height, 6, "frame {i} of {role} should be 6 tall");
                assert_eq!(frame.pixels.len(), 6, "frame {i} of {role} should have 6 pixel rows");
                for (r, row) in frame.pixels.iter().enumerate() {
                    assert_eq!(row.len(), 6, "frame {i} row {r} of {role} should have 6 pixels");
                }
            }
        }
    }

    #[test]
    fn sprites_render_to_3_terminal_rows() {
        for role in AgentRole::ALL {
            let sheet = idle_sheet(role);
            let rendered = super::super::render_halfblock(sheet.frame_at(0));
            assert_eq!(rendered.len(), 3, "6 pixel rows -> 3 terminal rows for {role}");
        }
    }
}
