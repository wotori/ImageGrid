//! Fixed synthetic artwork for the four offline demo slots. No project input.
use crate::decode;
use image::{DynamicImage, Rgb, RgbImage};
pub fn sample(slot: u8) -> Result<Vec<u8>, decode::Error> {
    let palettes = [
        [
            [251, 215, 164],
            [222, 83, 48],
            [38, 69, 76],
            [251, 243, 210],
        ],
        [
            [230, 167, 132],
            [247, 216, 148],
            [61, 39, 71],
            [221, 74, 57],
        ],
        [[39, 69, 97], [247, 187, 94], [18, 33, 55], [108, 165, 170]],
        [[233, 218, 191], [213, 61, 44], [31, 51, 63], [86, 137, 129]],
    ];
    let palette = palettes[usize::from(slot.saturating_sub(1)) % 4];
    let image = RgbImage::from_fn(320, 480, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let n = i32::from(slot);
        let sun = (x - (62 + n * 40)).pow(2) + (y - 159).pow(2) < 72 * 72;
        let tower = if n % 2 == 0 { 78 } else { 231 };
        let dist = (x - tower).abs();
        let i = if !(13..307).contains(&x) || !(13..467).contains(&y) {
            3
        } else if y > 304 {
            if (y + n * 14) % 19 < 3 && (x + y * 11) % 127 < 70 {
                3
            } else if y > 410 || x < 135 - (y - 300) * 2 {
                2
            } else {
                0
            }
        } else if y > 273 - (x - 170).abs() / 3 + (x * n / 49) % 3 * 8 {
            2
        } else if (111..253).contains(&y) && dist < 11 + (y - 111) / 12 {
            if (y / 23) % 2 == 0 { 3 } else { 1 }
        } else if (92..112).contains(&y) && dist < (y - 90) || (111..135).contains(&y) && dist < 15
        {
            2
        } else if sun {
            1
        } else if (y - 36).abs() < 2 && (32..126).contains(&x) {
            2
        } else {
            0
        };
        let grain = ((x * 29 + y * 17 + x * y * 3) % 11 - 5) as i8;
        Rgb(palette[i].map(|c: u8| c.saturating_add_signed(grain)))
    });
    decode::png(&DynamicImage::ImageRgb8(image))
}
