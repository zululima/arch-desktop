// SPDX-License-Identifier: AGPL-3.0-or-later
//! Draws the tray icon: a resource's name over its percentage, on a colored tile.

/// The size Plasma's tray gives an icon on a screen at 100%, so small that the
/// letters are drawn dot by dot.
const SIDE: usize = 22;
const NAME_TOP: usize = 2;
const NUMBER_TOP: usize = 11;

/// Each letter's rows, from the top down.
const LETTERS: [(char, &str); 14] = [
    ('A', ".###. #...# #...# ##### #...# #...# #...#"),
    ('C', ".###. #...# #.... #.... #.... #...# .###."),
    ('D', "####. #...# #...# #...# #...# #...# ####."),
    ('E', "##### #.... #.... ####. #.... #.... #####"),
    ('G', ".###. #...# #.... #.### #...# #...# .###."),
    ('I', "# # # # # # #"),
    ('K', "#...# #..#. #.#.. ##... #.#.. #..#. #...#"),
    ('M', "#...# ##.## #.#.# #.#.# #...# #...# #...#"),
    ('N', "#...# ##..# #.#.# #..## #...# #...# #...#"),
    ('P', "####. #...# #...# ####. #.... #.... #...."),
    ('R', "####. #...# #...# ####. #.#.. #..#. #...#"),
    ('S', ".#### #.... #.... .###. ....# ....# ####."),
    ('T', "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#.."),
    ('U', "#...# #...# #...# #...# #...# #...# .###."),
];
const DIGITS: [(char, &str); 11] = [
    ('0', ".####. ##..## ##..## ##..## ##..## ##..## ##..## ##..## .####."),
    ('1', "..## .### #### ..## ..## ..## ..## ..## ..##"),
    ('2', ".####. ##..## ....## ....## ...##. ..##.. .##... ##.... ######"),
    ('3', ".####. ##..## ....## ....## ..###. ....## ....## ##..## .####."),
    ('4', "....## ...### ..#### .##.## ##..## ###### ....## ....## ....##"),
    ('5', "###### ##.... ##.... #####. ....## ....## ....## ##..## .####."),
    ('6', ".####. ##..## ##.... #####. ##..## ##..## ##..## ##..## .####."),
    ('7', "###### ....## ....## ...##. ...##. ..##.. ..##.. .##... .##..."),
    ('8', ".####. ##..## ##..## ##..## .####. ##..## ##..## ##..## .####."),
    ('9', ".####. ##..## ##..## ##..## .##### ....## ....## ##..## .####."),
    ('%', "##...# ##...# ....#. ...#.. ...#.. ..#... .#.... #...## #...##"),
];

type Grid = [[bool; SIDE]; SIDE];

/// The icon as ARGB pixels, `scale` times the tray's size on each side.
pub fn draw(name: &str, percent: u32, tile: [u8; 3], scale: usize) -> (usize, Vec<u8>) {
    let mut ink = [[false; SIDE]; SIDE];
    write(&mut ink, &LETTERS, name, NAME_TOP);
    // Three digits leave no room for the sign.
    let number = if percent >= 100 { "100".to_string() } else { format!("{percent}%") };
    write(&mut ink, &DIGITS, &number, NUMBER_TOP);

    let side = SIDE * scale;
    let mut pixels = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let (column, row) = (x / scale, y / scale);
            let from_corner = column.min(SIDE - 1 - column) + row.min(SIDE - 1 - row);
            pixels.extend(match (ink[row][column], from_corner) {
                (true, _) => [255; 4],
                (false, 0 | 1) => [0; 4],
                (false, _) => [255, tile[0], tile[1], tile[2]],
            });
        }
    }
    (side, pixels)
}

/// Puts `text` in the middle of the tile, its first row at `top`.
fn write(ink: &mut Grid, font: &[(char, &str)], text: &str, top: usize) {
    let glyphs: Vec<Vec<&str>> = text
        .chars()
        .filter_map(|c| font.iter().find(|(letter, _)| *letter == c))
        .map(|(_, rows)| rows.split(' ').collect())
        .collect();
    let width = glyphs.iter().map(|rows| rows[0].len() + 1).sum::<usize>().saturating_sub(1);
    let mut left = SIDE.saturating_sub(width) / 2;
    for rows in glyphs {
        for (y, row) in rows.iter().enumerate() {
            for (x, dot) in row.bytes().enumerate() {
                if let Some(cell) = ink.get_mut(top + y).and_then(|line| line.get_mut(left + x)) {
                    *cell = dot == b'#';
                }
            }
        }
        left += rows[0].len() + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_and_number_fits_the_tile() {
        let fits = |font: &[(char, &str)], text: &str| {
            let widths: Vec<usize> = text
                .chars()
                .map(|c| {
                    let rows = font.iter().find(|(letter, _)| *letter == c).expect("a drawn letter").1;
                    let width = rows.split(' ').next().unwrap().len();
                    assert!(rows.split(' ').all(|row| row.len() == width), "{c} is uneven");
                    width
                })
                .collect();
            assert!(widths.iter().sum::<usize>() + widths.len() - 1 <= SIDE, "{text} is too wide");
        };
        for name in ["CPU", "RAM", "GPU", "DISK", "NET"] {
            fits(&LETTERS, name);
        }
        for percent in 0..100 {
            fits(&DIGITS, &format!("{percent}%"));
        }
        fits(&DIGITS, "100");
    }

    #[test]
    fn a_larger_icon_is_the_same_picture() {
        let (small, one) = draw("CPU", 42, [1, 2, 3], 1);
        let (large, two) = draw("CPU", 42, [1, 2, 3], 2);
        assert_eq!((small, large), (22, 44));
        assert_eq!((one.len(), two.len()), (22 * 22 * 4, 44 * 44 * 4));
        for y in 0..large {
            for x in 0..large {
                let (from, to) = (4 * (y / 2 * small + x / 2), 4 * (y * large + x));
                assert_eq!(one[from..from + 4], two[to..to + 4]);
            }
        }
    }
}
