pub mod data;

use ratatui::style::Color;

/// A single frame of a sprite, stored as rows of optional pixel colors.
/// Each pixel maps to a half-block character, giving 2x vertical resolution.
/// Width and height are in pixels (not terminal cells).
#[derive(Debug, Clone, Copy)]
pub struct SpriteFrame {
    pub pixels: &'static [&'static [Option<Color>]],
    #[allow(dead_code)]
    pub width: u16,
    #[allow(dead_code)]
    pub height: u16,
}

/// A set of frames forming an animation.
#[derive(Debug, Clone, Copy)]
pub struct SpriteSheet {
    pub frames: &'static [SpriteFrame],
}

impl SpriteSheet {
    /// Get the frame for the current animation tick.
    #[cfg(test)]
    pub fn frame_at(&self, tick: usize) -> &SpriteFrame {
        &self.frames[tick % self.frames.len()]
    }
}

/// A single rendered half-block cell: (character, foreground, background).
pub type HalfBlockCell = (char, Option<Color>, Option<Color>);

/// Render a sprite frame into a buffer of styled half-block lines.
///
/// Uses the half-block technique: each terminal cell encodes two vertical pixels.
/// Top pixel -> foreground color with `▀`, bottom pixel -> background color.
#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
pub fn render_halfblock(frame: &SpriteFrame) -> Vec<Vec<HalfBlockCell>> {
    let pixel_rows = frame.pixels;
    let cell_rows = (frame.height as usize).div_ceil(2);
    let mut lines = Vec::with_capacity(cell_rows);

    for row in 0..cell_rows {
        let top_y = row * 2;
        let bot_y = top_y + 1;
        let mut line = Vec::with_capacity(frame.width as usize);

        for col in 0..frame.width as usize {
            let top = pixel_rows.get(top_y).and_then(|r| r.get(col)).copied().flatten();
            let bot = pixel_rows.get(bot_y).and_then(|r| r.get(col)).copied().flatten();

            match (top, bot) {
                (None, None) => line.push((' ', None, None)),
                (Some(t), None) => line.push(('\u{2580}', Some(t), None)),
                (None, Some(b)) => line.push(('\u{2584}', Some(b), None)),
                (Some(t), Some(b)) => line.push(('\u{2580}', Some(t), Some(b))),
            }
        }

        lines.push(line);
    }

    lines
}

/// Render owned pixel data (from palette-swapped themes) into half-block cells.
#[allow(clippy::cast_possible_truncation)]
pub fn render_halfblock_pixels(pixels: &[Vec<Option<Color>>]) -> Vec<Vec<HalfBlockCell>> {
    let height = pixels.len();
    let width = pixels.first().map_or(0, Vec::len);
    let cell_rows = height.div_ceil(2);
    let mut lines = Vec::with_capacity(cell_rows);

    for row in 0..cell_rows {
        let top_y = row * 2;
        let bot_y = top_y + 1;
        let mut line = Vec::with_capacity(width);

        for col in 0..width {
            let top = pixels.get(top_y).and_then(|r| r.get(col)).copied().flatten();
            let bot = pixels.get(bot_y).and_then(|r| r.get(col)).copied().flatten();

            match (top, bot) {
                (None, None) => line.push((' ', None, None)),
                (Some(t), None) => line.push(('\u{2580}', Some(t), None)),
                (None, Some(b)) => line.push(('\u{2584}', Some(b), None)),
                (Some(t), Some(b)) => line.push(('\u{2580}', Some(t), Some(b))),
            }
        }

        lines.push(line);
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_sheet_cycles_frames() {
        static PIXEL_A: &[Option<Color>] = &[Some(Color::Red)];
        static PIXEL_B: &[Option<Color>] = &[Some(Color::Blue)];
        static FRAMES: &[SpriteFrame] = &[
            SpriteFrame { pixels: &[PIXEL_A], width: 1, height: 1 },
            SpriteFrame { pixels: &[PIXEL_B], width: 1, height: 1 },
        ];
        static SHEET: SpriteSheet = SpriteSheet { frames: FRAMES };

        let f0 = SHEET.frame_at(0);
        assert_eq!(f0.pixels[0][0], Some(Color::Red));

        let f1 = SHEET.frame_at(1);
        assert_eq!(f1.pixels[0][0], Some(Color::Blue));

        // Wraps around
        let f2 = SHEET.frame_at(2);
        assert_eq!(f2.pixels[0][0], Some(Color::Red));
    }

    #[test]
    fn render_halfblock_single_pixel() {
        static ROW: &[Option<Color>] = &[Some(Color::Red)];
        static PIXELS: &[&[Option<Color>]] = &[ROW];
        let frame = SpriteFrame { pixels: PIXELS, width: 1, height: 1 };

        let lines = render_halfblock(&frame);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].len(), 1);
        assert_eq!(lines[0][0].0, '\u{2580}');
        assert_eq!(lines[0][0].1, Some(Color::Red));
        assert_eq!(lines[0][0].2, None);
    }

    #[test]
    fn render_halfblock_two_rows() {
        static TOP: &[Option<Color>] = &[Some(Color::Red)];
        static BOT: &[Option<Color>] = &[Some(Color::Blue)];
        static PIXELS: &[&[Option<Color>]] = &[TOP, BOT];
        let frame = SpriteFrame { pixels: PIXELS, width: 1, height: 2 };

        let lines = render_halfblock(&frame);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0][0].0, '\u{2580}');
        assert_eq!(lines[0][0].1, Some(Color::Red));
        assert_eq!(lines[0][0].2, Some(Color::Blue));
    }

    #[test]
    fn render_halfblock_empty_pixels() {
        static ROW: &[Option<Color>] = &[None, None];
        static PIXELS: &[&[Option<Color>]] = &[ROW, ROW];
        let frame = SpriteFrame { pixels: PIXELS, width: 2, height: 2 };

        let lines = render_halfblock(&frame);
        assert_eq!(lines[0][0].0, ' ');
    }

    #[test]
    fn render_halfblock_bottom_only() {
        static TOP: &[Option<Color>] = &[None];
        static BOT: &[Option<Color>] = &[Some(Color::Green)];
        static PIXELS: &[&[Option<Color>]] = &[TOP, BOT];
        let frame = SpriteFrame { pixels: PIXELS, width: 1, height: 2 };

        let lines = render_halfblock(&frame);
        assert_eq!(lines[0][0].0, '\u{2584}');
        assert_eq!(lines[0][0].1, Some(Color::Green));
    }
}
