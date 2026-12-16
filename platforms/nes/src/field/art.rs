//! Original CHR tiles, nametable and OAM layouts for the field cartridges.
use super::{Game, LANES};

fn xy(id: u8, n: u8) -> (u8, u8) {
    let x = if id & 1 == 0 { n % 4 } else { 3 - n % 4 };
    let y = if id & 2 == 0 { n / 4 } else { 2 - n / 4 };
    (56 + 48 * x, 80 + 48 * y)
}

fn glyph(c: char) -> [u8; 7] {
    match c {
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'Y' => [17, 17, 17, 10, 4, 4, 4],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        _ => [0; 7],
    }
}

fn encode(mut get: impl FnMut(usize, usize) -> u8) -> [u8; 16] {
    let mut out = [0; 16];
    for y in 0..8 {
        for x in 0..8 {
            let c = get(x, y);
            out[y] |= (c & 1) << (7 - x);
            out[y + 8] |= (c >> 1) << (7 - x);
        }
    }
    out
}

pub(super) fn tiles(game: Game, id: u8, prg: &mut [u8], chr: &mut [u8]) {
    let mut data = vec![0u8; 256 * 240];
    let mut dot = |x: usize, y: usize, v: u8| data[y * 256 + x] = v;
    for x in 0..256 {
        for y in [16, 17, 47, 202, 224] {
            dot(x, y, if y == 17 { 2 } else { 1 });
        }
        for y in 6..25 {
            if (x / 8 + y) % 5 == 0 && x % 8 == 2 {
                dot(x, 8 * y + 3, 1);
            }
        }
        for y in 0..4 {
            if (x + 2 * y) % 28 < 12 {
                dot(x, 230 + y, 1);
            }
        }
    }
    let title = match game {
        Game::Dock => "D O C K",
        Game::Pulse => "P U L S E",
        Game::Relay => "R E L A Y",
        Game::Duet => "D U E T",
        Game::Tempo => "T E M P O",
        Game::Weave => "W E A V E",
    };
    for (s, y) in [(title, 29), ("LIVE", 212)] {
        let start = if y == 212 { 54 } else { 128 - 4 * s.len() };
        for (i, c) in s.chars().enumerate() {
            for (j, bits) in glyph(c).into_iter().enumerate() {
                for x in 0..5 {
                    if bits & (16 >> x) != 0 {
                        dot(start + 8 * i + x, y + j, 3);
                    }
                }
            }
        }
    }
    for i in 0..12 {
        for y in 0..(i % 4 + 1) * 2 {
            dot(164 + i * 4, 219 - y, 2);
            dot(165 + i * 4, 219 - y, 1);
        }
    }
    if game == Game::Dock {
        for (a, b) in LANES {
            let (x1, y1) = xy(id, a);
            let (x2, y2) = xy(id, b);
            for i in 0..49 {
                let x = usize::from(x1.min(x2)) + if x1 != x2 { i } else { 0 };
                let y = usize::from(y1.min(y2)) + if y1 != y2 { i } else { 0 };
                for j in 0..5 {
                    dot(
                        if x1 == x2 { x + j - 2 } else { x },
                        if y1 == y2 { y + j - 2 } else { y },
                        if j == 0 || j == 4 || i % 4 == 0 { 2 } else { 1 },
                    );
                }
            }
        }
        for n in 0..12 {
            let (x, y) = xy(id, n);
            let (x, y) = (usize::from(x), usize::from(y));
            for i in 0..23 {
                for j in 0..23 {
                    let r = i32::abs(i as i32 - 11) + i32::abs(j as i32 - 11);
                    if r <= 18 {
                        let c = if r == 18 || i == 0 || j == 0 {
                            2
                        } else if r <= 2 {
                            3
                        } else {
                            1
                        };
                        dot(x + i - 11, y + j - 11, c);
                    }
                }
            }
            if n == 3 || n == 11 {
                let icon = if n == 3 {
                    [0x70, 0x88, 0x88, 0x73, 0x0e, 0x0b, 0, 0]
                } else {
                    [0xff, 0x81, 0xbd, 0xa5, 0xa5, 0xa5, 0x81, 0xff]
                };
                for (j, bits) in icon.into_iter().enumerate() {
                    for i in 0..8 {
                        dot(
                            x + i - 4,
                            y + j - 4,
                            if bits & (128 >> i) != 0 { 3 } else { 0 },
                        );
                    }
                }
            }
        }
    } else {
        if game == Game::Relay {
            for i in 0..6 {
                let x = 48 + (i / 2) * 64 + (i % 2) * 16;
                for j in 0..10 {
                    dot(x + j + 4, 76, 3);
                    dot(x + j + 4, 78, 2);
                    dot(x + j + 4, 80, 1);
                }
            }
        }
        for x in 40..216 {
            for y in [96, 157] {
                dot(x, y, 2);
            }
            if x % 5 < 3 {
                dot(x, 127, 2);
            }
        }
        for k in 0..3 {
            let cx = 64 + 64 * k;
            for y in 0..39 {
                for x in 0..39 {
                    let d = (x as i32 - 19).pow(2) + (y as i32 - 19).pow(2);
                    if d < 359 {
                        dot(
                            cx + x - 19,
                            108 + y,
                            if (250..310).contains(&d) {
                                2
                            } else if d > 98 {
                                1
                            } else {
                                0
                            },
                        );
                    }
                }
            }
            for n in 0..=k {
                for y in 0..6 {
                    dot(cx + 4 * n - 2 * k, 169 + y, 3);
                }
            }
        }
    }
    let mut unique = Vec::new();
    for i in 0..960 {
        let tile = encode(|x, y| data[(8 * (i / 32) + y) * 256 + 8 * (i % 32) + x]);
        let n = unique.iter().position(|t| *t == tile).unwrap_or_else(|| {
            unique.push(tile);
            unique.len() - 1
        });
        assert!(n < 256);
        prg[0x400 + i] = n as u8;
    }
    for (i, t) in unique.iter().enumerate() {
        chr[16 * i..16 * i + 16].copy_from_slice(t);
    }
    let palette = match game {
        Game::Dock => [15, 1, 33, 48],
        Game::Pulse => [15, 3, 35, 48],
        Game::Relay => [15, 12, 40, 48],
        Game::Duet => [15, 2, 34, 48],
        Game::Tempo => [15, 6, 39, 48],
        Game::Weave => [15, 4, 36, 48],
    };
    prg[0x200..0x204].copy_from_slice(&palette);
    prg[0x210..0x220]
        .copy_from_slice(&[15, 6, 39, 48, 15, 10, 42, 48, 15, 1, 17, 33, 15, 7, 40, 48]);
    let drone = [
        "0000000000000000",
        "0000003333000000",
        "0000332222330000",
        "0003222222223000",
        "0032221221222300",
        "0322211111122230",
        "0322113111312230",
        "0322113111312230",
        "0322211111122230",
        "0032222222222300",
        "0003312222133000",
        "0030023333200300",
        "0030022002200300",
        "0000000000000000",
        "0000000000000000",
        "0000000000000000",
    ];
    for i in 0..10 {
        let tile = encode(|x, y| match i {
            0..=3 => drone[8 * (i / 2) + y].as_bytes()[8 * (i % 2) + x] - b'0',
            4 | 5 => {
                if (x as i32 - 3).pow(2) + (y as i32 - 3).pow(2) < 13 {
                    if i == 4 {
                        1
                    } else {
                        3
                    }
                } else {
                    0
                }
            }
            6 => {
                if x == 0 || x == 7 || y == 0 || y == 7 || x == y || x + y == 7 {
                    3
                } else {
                    2
                }
            }
            8 => {
                if (2..6).contains(&x) && (2..6).contains(&y) {
                    2
                } else {
                    0
                }
            }
            _ => 0,
        });
        let offset = 0x1000 + i * 16;
        chr[offset..offset + 16].copy_from_slice(&tile);
    }
}

pub(super) fn objects(game: Game, id: u8, state: u8) -> [u8; 24] {
    if matches!(game, Game::Duet | Game::Tempo | Game::Weave) {
        let lamps = [0, 1, 3, 7].get(usize::from(state)).copied().unwrap_or(0);
        let mut sprites = objects(Game::Pulse, id, lamps);
        if state == 4 {
            sprites[12..16].copy_from_slice(&[163, 6, 0, 124]);
        }
        return sprites;
    }
    let mut oam = [255; 24];
    let done = if game == Game::Dock {
        let (x, y) = xy(id, (state & 15) % 12);
        for i in 0..4 {
            oam[i * 4..i * 4 + 4].copy_from_slice(&[
                y - 9 + 8 * (i as u8 / 2),
                i as u8,
                0,
                x - 8 + 8 * (i as u8 % 2),
            ]);
        }
        state == 27
    } else {
        for i in 0..3 {
            let on = if game == Game::Relay {
                usize::from(state & 7) / 2 > i
            } else {
                state & (1 << i) != 0
            };
            oam[i * 4..i * 4 + 4].copy_from_slice(&[
                123,
                if on { 5 } else { 4 },
                if on { 1 } else { 2 },
                60 + 64 * i as u8,
            ]);
        }
        if game == Game::Relay {
            if state >= 8 {
                oam[12..16].copy_from_slice(&[163, 6, 0, 60 + 64 * ((state & 7) / 2)]);
            }
            state == 6
        } else {
            state == 7
        }
    };
    if done {
        oam[20..24].copy_from_slice(&[28, 6, 1, 200]);
    }
    oam
}
