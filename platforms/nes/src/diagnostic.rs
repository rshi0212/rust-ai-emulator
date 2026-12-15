//! An original NROM diagnostic scene. This builds the immutable CHR/PRG image;
//! all data transfers and movement at run time are performed by the 6502.

fn pixel(x: i32, y: i32) -> u8 {
    let (dx, dy) = (x - 66, y - 61);
    let distance = dx * dx + dy * dy;
    let ring_y = dy + dx / 4;
    let ring = dx * dx + ring_y * ring_y * 13;
    if (1180..1690).contains(&ring) && (ring_y >= 0 || distance > 650) {
        return if ring < 1310 { 3 } else { 2 };
    }
    if distance <= 650 {
        if distance > 585 && dx + dy < 4 {
            return 3;
        }
        if (dx - 10) * (dx - 10) + (dy - 4) * (dy - 4) < 510 {
            return 1;
        }
        return if (dy - dx / 5).rem_euclid(9) < 2 {
            1
        } else {
            2
        };
    }
    if (98..=148).contains(&y) && (210..=227).contains(&x) {
        if x == 210 {
            return 2;
        }
        if (98..=111).contains(&y) {
            return if ((y - 98) / 4 + (x - 210) / 4) % 2 == 0 {
                3
            } else {
                1
            };
        }
    }
    if y == 149 && (12..=239).contains(&x) {
        return 1;
    }
    if (x - 24).rem_euclid(32) <= 1 && (146..=152).contains(&y) {
        return 2;
    }
    if y >= 166 {
        let mut c = 0;
        for (base, period, amp, shade) in [(164, 96, 38, 1), (183, 60, 27, 2), (197, 74, 20, 1)] {
            let line = base + (x % period - period / 2).abs() * amp / (period / 2);
            if y >= line {
                c = if y < line + 2 { shade + 1 } else { shade };
            }
        }
        if y > 220 {
            return if y == 221 {
                2
            } else if ((x + y / 2) % 26 == 0) || (y == 228 || y == 237) {
                1
            } else {
                0
            };
        }
        return c;
    }
    for (sx, sy) in [
        (17, 27),
        (177, 44),
        (105, 91),
        (236, 68),
        (146, 16),
        (36, 160),
    ] {
        let (a, b) = ((x - sx).abs(), (y - sy).abs());
        if (a == 0 && b <= 3) || (b == 0 && a <= 2) {
            return if a + b == 0 { 3 } else { 2 };
        }
    }
    let noise = (x as u32).wrapping_mul(2654435761) ^ (y as u32).wrapping_mul(2246822519);
    if (noise ^ (noise >> 15)) % 317 == 0 {
        2
    } else {
        0
    }
}

fn encode(mut color: impl FnMut(usize, usize) -> u8) -> [u8; 16] {
    let mut tile = [0; 16];
    for y in 0..8 {
        for x in 0..8 {
            let c = color(x, y);
            tile[y] |= (c & 1) << (7 - x);
            tile[y + 8] |= (c >> 1) << (7 - x);
        }
    }
    tile
}

pub(crate) fn add_scene(image: &mut [u8]) {
    let (prg, chr) = image[16..].split_at_mut(16384);
    let mut tiles = vec![[0u8; 16]];
    for row in 0..30 {
        for col in 0..32 {
            let tile = encode(|x, y| pixel((8 * col + x) as i32, (8 * row + y) as i32));
            let id = tiles.iter().position(|t| *t == tile).unwrap_or_else(|| {
                tiles.push(tile);
                tiles.len() - 1
            });
            assert!(id < 256);
            prg[0x400 + row * 32 + col] = id as u8;
        }
    }
    // The background table can contain at most 256 unique patterns.
    assert!(tiles.len() <= 256);
    for (id, tile) in tiles.iter().enumerate() {
        chr[id * 16..id * 16 + 16].copy_from_slice(tile);
    }
    // Four colour groups, selected per 16x16 cell through the attribute table.
    for row in 0..15 {
        for col in 0..16 {
            let palette = if row >= 10 {
                3
            } else if row < 6 && col <= 6 {
                1
            } else if col >= 13 {
                2
            } else {
                0
            };
            let index = 0x400 + 960 + (row / 2) * 8 + col / 2;
            prg[index] |= palette << ((row % 2) * 4 + (col % 2) * 2);
        }
    }
    let colors = [
        0x0f, 0x0c, 0x21, 0x30, 0x0f, 0x02, 0x22, 0x31, 0x0f, 0x06, 0x28, 0x30, 0x0f, 0x01, 0x12,
        0x22, 0x0f, 0x16, 0x28, 0x30,
    ];
    prg[0x200..0x200 + colors.len()].copy_from_slice(&colors);
    let ship = [
        "0000000000000000",
        "0000033000000000",
        "0000033300000000",
        "0000003330000000",
        "0000003333000000",
        "0003333333330000",
        "0001333332233300",
        "0211333332233330",
        "2221333333333333",
        "0211333333333300",
        "0001111111110000",
        "0000003333000000",
        "0000033300000000",
        "0000333000000000",
        "0000330000000000",
        "0000000000000000",
    ];
    for id in 0..4 {
        let tile = encode(|x, y| ship[(id / 2) * 8 + y].as_bytes()[(id % 2) * 8 + x] - b'0');
        let base = 0x1000 + id * 16;
        chr[base..base + 16].copy_from_slice(&tile);
    }
    // Reset code: select the sprite pattern table and copy palettes and nametable.
    let mut init = vec![0xa9, 8, 0x8d, 0, 0x20];
    for (address, source, count) in [
        (0x3f00u16, 0x82, 20u8),
        (0x2000, 0x84, 0),
        (0x2100, 0x85, 0),
        (0x2200, 0x86, 0),
        (0x2300, 0x87, 0),
    ] {
        let [high, low] = address.to_be_bytes();
        init.extend([0xa9, high, 0x8d, 6, 0x20, 0xa9, low, 0x8d, 6, 0x20, 0xa2, 0]);
        init.extend([
            0xbd, 0, source, 0x8d, 7, 0x20, 0xe8, 0xe0, count, 0xd0, 0xf5,
        ]);
    }
    init.extend([0xa9, 0x1e, 0x8d, 1, 0x20, 0x4c, 0, 0x80]);
    assert!(init.len() <= 128);
    prg[0x100..0x100 + init.len()].copy_from_slice(&init);
    prg[0x3ffc..0x3ffe].copy_from_slice(&0x8100u16.to_le_bytes());
    // The existing diagnostic branches here after updating RAM. A four-sprite
    // ship advances one checkpoint per positive sample, capped at the flag.
    prg[31..34].copy_from_slice(&[0x4c, 0x80, 0x81]);
    prg[0x300..0x307].copy_from_slice(&[16, 48, 80, 112, 144, 176, 208]);
    let mut draw = vec![
        0xa9, 0, 0x8d, 3, 0x20, 0xa5, 0x42, 0xc9, 6, 0x90, 2, 0xa9, 6, 0xaa,
    ];
    for tile in 0..4u8 {
        for v in [119 + (tile / 2) * 8, tile, 0] {
            draw.extend([0xa9, v, 0x8d, 4, 0x20]);
        }
        draw.extend([0xbd, 0, 0x83, 0x18, 0x69, (tile % 2) * 8, 0x8d, 4, 0x20]);
    }
    draw.extend([0x4c, 0, 0x80]);
    assert!(draw.len() <= 128);
    prg[0x180..0x180 + draw.len()].copy_from_slice(&draw);
}
