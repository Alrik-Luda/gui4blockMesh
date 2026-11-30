//! Colours of the faces: one colour per patch from a fixed list, a light grey for the faces
//! that go to the default patch, a neutral grey for internal faces, and for loose faces
//! (which no block uses) a taupe striped in dark brown, so they never read as a plain fill
//! nor as the orange of the selection.

use egui::Color32;

/// Patch colours, used in patch order and repeated after the last. Chosen so that no two are
/// closer than 60 in RGB distance (nor to the colours below), in mid to light tones so dark
/// edges read on them on both the dark and the light background. Red, orange and amber are
/// left out (they mean errors and warnings), and so are greys (the default patch and internal
/// faces) and taupes (loose faces).
pub const PATCH_COLOURS: [Color32; 10] = [
    Color32::from_rgb(0x4e, 0x9a, 0xd6),
    Color32::from_rgb(0x6d, 0xbf, 0x5c),
    Color32::from_rgb(0xa5, 0x7f, 0xd8),
    Color32::from_rgb(0x2f, 0xb9, 0x8a),
    Color32::from_rgb(0xd6, 0x72, 0xb4),
    Color32::from_rgb(0xcf, 0xc9, 0x4f),
    Color32::from_rgb(0x62, 0x40, 0xdd),
    Color32::from_rgb(0x74, 0xe7, 0xb5),
    Color32::from_rgb(0xb7, 0xeb, 0x8e),
    Color32::from_rgb(0x8e, 0xc0, 0xeb),
];

/// Faces in no patch, which go to the default patch (the dictionary's `defaultPatch`, or
/// blockMesh's `defaultFaces`). Outside the patch list, so it never repeats a patch colour
/// however many patches there are.
pub const DEFAULT_PATCH_COLOUR: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xd2);

/// Internal faces (shared by two blocks), shown in X-ray.
pub const INTERNAL_FACE_COLOUR: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);

/// Loose faces, which no block uses (construction faces made with Create face): the base
/// of their two-colour stripes.
pub const LOOSE_FACE_COLOUR: Color32 = Color32::from_rgb(0xb0, 0xa0, 0x90);

/// The stripes over loose faces.
pub const LOOSE_STRIPE_COLOUR: Color32 = Color32::from_rgb(0x4a, 0x3f, 0x36);

/// Lines and points drawn over opaque faces.
pub const SURFACE_EDGE_COLOUR: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);

/// Opacity of external faces in X-ray.
pub const XRAY_FACE_ALPHA: f32 = 0.22;
/// Opacity of internal faces in X-ray.
pub const XRAY_INTERNAL_FACE_ALPHA: f32 = 0.12;
/// Share of the accent colour mixed into highlighted faces.
pub const HIGHLIGHT_MIX: f32 = 0.5;

/// The colour of the patch at `index` in patch order.
pub fn patch_colour(index: usize) -> Color32 {
    PATCH_COLOURS[index % PATCH_COLOURS.len()]
}

/// `colour` lit by `light` (0 = black, 1 = unchanged).
pub fn shaded(colour: Color32, light: f32) -> Color32 {
    let scale = |c: u8| (c as f32 * light.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(scale(colour.r()), scale(colour.g()), scale(colour.b()))
}

/// `colour` mixed with `other` by `share` (0 = only `colour`).
pub fn mixed(colour: Color32, other: Color32, share: f32) -> Color32 {
    let mix =
        |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * share.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(
        mix(colour.r(), other.r()),
        mix(colour.g(), other.g()),
        mix(colour.b(), other.b()),
    )
}

/// `colour` with an opacity (0 = invisible, 1 = opaque).
pub fn with_alpha(colour: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        colour.r(),
        colour.g(),
        colour.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_colours_repeat_and_stay_distinct_from_the_warning_tones() {
        assert_eq!(patch_colour(0), patch_colour(PATCH_COLOURS.len()));
        let distance = |a: Color32, b: Color32| {
            let d = |x: u8, y: u8| (x as f32 - y as f32).powi(2);
            (d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b())).sqrt()
        };
        let others = [
            INTERNAL_FACE_COLOUR,
            DEFAULT_PATCH_COLOUR,
            LOOSE_FACE_COLOUR,
        ];
        for (i, colour) in PATCH_COLOURS.iter().enumerate() {
            for other in PATCH_COLOURS[i + 1..].iter().chain(&others) {
                assert!(
                    distance(*colour, *other) > 60.0,
                    "{colour:?} and {other:?} are too alike"
                );
            }
        }
    }

    #[test]
    fn shading_and_mixing_stay_in_range() {
        let blue = PATCH_COLOURS[0];
        assert_eq!(shaded(blue, 1.0), blue);
        assert_eq!(shaded(blue, 0.0), Color32::BLACK);
        assert_eq!(mixed(blue, Color32::WHITE, 1.0), Color32::WHITE);
        assert_eq!(with_alpha(blue, 0.0).a(), 0);
    }
}
