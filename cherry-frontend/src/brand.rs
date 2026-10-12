//! The Cherry mark, name and icons (`docs/branding/`), and the line drawings
//! (`cherry-frontend/assets/drawings/`: the television of the Library, the Master System pad of
//! Settings › Controls, the grease-pencil ring sized for the frontend's 256x192 picture). The
//! mark is a `ui::mark` sprite drawn from `docs/branding/logo/cherry-mark.svg`, the exact 16 x 16
//! sprite; the icons are embedded for the window (`icon::install`) and the exe (`build.rs`).
//!
//! `docs/branding/README.txt`: the sprite at whole-number scales only, never smoothed; the mark
//! shows only where no game is (the app icon, the empty library), never over a game picture.

#![allow(dead_code)]

pub use crate::ui::mark::{SPRITE, Sprite, parse_mark};
use std::sync::OnceLock;

pub const NAME: &str = "Cherry";
pub const WORDMARK: &str = "CHERRY";
pub const SERIES: &str = "Fruit Basket · No. 17";
/// The number in the pause panel's head (Silkscreen there).
pub const NUMBER: &str = "No.17";

pub const MARK_SVG: &str = include_str!("../../docs/branding/logo/cherry-mark.svg");
pub const MARK_NIGHT_SVG: &str = include_str!("../../docs/branding/logo/cherry-mark-night.svg");
/// `cherry.ico`: 16 to 256 px entries.
pub const ICO: &[u8] = include_bytes!("../../docs/branding/icons/cherry.ico");
pub const ICON_48_PNG: &[u8] = include_bytes!("../../docs/branding/icons/png/cherry-icon-48.png");
pub const ICON_128_PNG: &[u8] = include_bytes!("../../docs/branding/icons/png/cherry-icon-128.png");

/// The window icon (`icon::install`).
pub const ICON: crate::icon::Icon =
    crate::icon::Icon { ico: ICO, ico_name: "cherry.ico", pngs: &[ICON_48_PNG, ICON_128_PNG], sprite: mark };

/// The Master System pad for the Settings Controls page, and the Library's television.
pub const CONTROLLER_CONTROLS: &str = include_str!("../assets/drawings/controller-controls.svg");
pub const TV_LIBRARY: &str = include_str!("../assets/drawings/tv-library.svg");
/// The Save states selection ring for a 256x192 frame, and its centre.
pub const PENCIL_RING: &str = include_str!("../assets/drawings/pencil-ring.svg");
pub const PENCIL_RING_CENTRE: (f32, f32) = (160.0, 142.0);

/// Where the Library's television shows the picture and where the game's case stands.
pub const TV_PICTURE: (f32, f32) = (24.0, 72.0);
pub const TV_CASE: (f32, f32) = (77.0, 0.0);
/// Where the Library's television puts the Play and the Eject keycaps (beside its knobs).
pub const TV_KEYS: [(f32, f32); 2] = [(362.0, 101.0), (362.0, 155.0)];

/// The paper mark, parsed once.
pub fn mark() -> &'static Sprite {
    static MARK: OnceLock<Sprite> = OnceLock::new();
    MARK.get_or_init(|| parse_mark(MARK_SVG))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::drawings::{self, Geometry};
    use crate::ui::mark::Px;
    use crate::ui::tokens::{PAPER, hex};

    #[test]
    fn the_sprite_is_the_branding_sprite() {
        let m = mark();
        // docs/branding/logo/png/cherry-sprite-16.png: ink outline, cream highlights, the shade
        // stem leaf, one 2x2 red seed in the right cherry
        assert!(m.count(Px::Ink) > 50, "the outline and the left cherry");
        assert!(m.count(Px::Cream) > 15, "the highlights");
        assert!(m.count(Px::Shade) > 5, "the leaf");
        assert_eq!(m.count(Px::Red), 4);
    }

    #[test]
    fn night_mark_keeps_the_seed_and_drops_the_body() {
        let day = mark();
        let night = parse_mark(MARK_NIGHT_SVG);
        for i in 0..SPRITE * SPRITE {
            if day.px[i] == Px::Red {
                assert_eq!(night.px[i], Px::Red, "cell {i}");
            }
        }
        assert_eq!(night.count(Px::Cream), 0, "the night body is clear");
        assert!(night.count(Px::Ink) > 30, "the outline, cream on ink");
    }

    #[test]
    fn icon_bytes_are_an_ico_of_pngs() {
        assert_eq!(&ICO[0..4], &[0, 0, 1, 0]);
        let n = u16::from_le_bytes([ICO[4], ICO[5]]) as usize;
        assert!(n >= 4, "{n} entries");
        assert_eq!(&ICON_48_PNG[..4], b"\x89PNG");
        assert_eq!(&ICON_128_PNG[..4], b"\x89PNG");
        let buf = crate::icon::net_wm_icon(&ICON);
        assert_eq!((buf[0], buf[1]), (48, 48));
        let next = 2 + 48 * 48;
        assert_eq!((buf[next], buf[next + 1]), (128, 128));
    }

    #[test]
    fn controller_drawing_parses() {
        let d = drawings::parse(CONTROLLER_CONTROLS);
        assert_eq!((d.width, d.height), (504.0, 300.0));
        let dots: Vec<_> = d.shapes.iter().filter(|s| s.fill == Some(hex(0xC8322A))).collect();
        assert_eq!(dots.len(), 4, "one callout each: the D-pad, 1, 2, PAUSE");
        assert!(dots.iter().all(|s| s.stroke.is_none()));
        assert_eq!(d.shapes.iter().filter(|s| s.stroke_width == 1.0).count(), 4, "four leaders");
        assert!(d.shapes.iter().any(|s| matches!(s.geom, Geometry::Rect { .. }) && s.fill == Some(PAPER.bg)), "the body");
    }

    #[test]
    fn tv_drawing_parses_and_holds_the_picture() {
        let d = drawings::parse(TV_LIBRARY);
        assert_eq!((d.width, d.height), (436.0, 288.0));
        let ring = d.shapes.iter().find(|s| s.stroke == Some(hex(0xC8322A))).expect("the selection ring");
        assert_eq!(ring.stroke_width, 3.0);
        // the bezel surrounds the 256x192 picture, the set hides the case below y=56
        let Geometry::Rect { x, y, w, h, .. } = d.shapes[1].geom else { panic!("bezel") };
        let (px, py) = TV_PICTURE;
        assert!(x < px && y < py && x + w > px + 256.0 && y + h > py + 192.0);
        let Geometry::Rect { x: bx, y: by, w: bw, .. } = d.shapes[0].geom else { panic!("the set") };
        let (cx, _) = TV_CASE;
        assert!(by == 56.0 && bx < cx && bx + bw > cx + 150.0);
        let r = drawings::parse(PENCIL_RING);
        assert_eq!(r.shapes.len(), 1);
        assert_eq!(r.shapes[0].stroke_width, 3.5);
    }

    #[test]
    fn drawings_render() {
        use crate::ui::{Canvas, Fonts};
        let mut c = Canvas::new(520, 380, Fonts::new());
        c.clear(PAPER.bg);
        for svg in [CONTROLLER_CONTROLS, TV_LIBRARY, PENCIL_RING] {
            c.drawing(&drawings::parse(svg), 0.0, 0.0);
        }
        let ink = (0..520).flat_map(|x| (0..380).map(move |y| (x, y))).filter(|&(x, y)| c.pixel(x, y) != PAPER.bg).count();
        assert!(ink > 1000);
    }
}
