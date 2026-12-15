//! Public instrumented homebrew. The program itself samples the controller,
//! writes the HUD and produces a pulse arpeggio through APU registers.
fn put(code: &mut Vec<u8>, v: u8, addr: u16) {
    let [l, h] = addr.to_le_bytes();
    code.extend([0xa9, v, 0x8d, l, h]);
}

pub fn lab_image(id: u8) -> Vec<u8> {
    build(id, false)
}

pub(crate) fn build(id: u8, echo: bool) -> Vec<u8> {
    generate(id, echo, false)
}

pub(crate) fn course(id: u8) -> Vec<u8> {
    generate(id, false, true)
}

fn generate(id: u8, echo: bool, quest: bool) -> Vec<u8> {
    let mut image = crate::challenge_image(id);
    let (prg, chr) = image[16..].split_at_mut(16384);
    // Heart, diamond, flag. A horizontal bar follows each glyph.
    for (i, rows) in [
        [0x66, 0xff, 0xff, 0x7e, 0x3c, 0x18, 0, 0],
        [0x18, 0x3c, 0x7e, 0xff, 0x7e, 0x3c, 0x18, 0],
        [0xfe, 0xaa, 0xfe, 0xaa, 0xfe, 0x80, 0x80, 0x80],
    ]
    .iter()
    .enumerate()
    {
        let offset = 0x1000 + 16 * (4 + i);
        chr[offset..offset + 8].copy_from_slice(rows);
    }
    for width in 0..=8 {
        let base = 0x1000 + 16 * (16 + width);
        chr[base + 2..base + 6].fill((0xff00u16 >> width) as u8);
    }
    // Leave the two independent clocks intact. Switch to the extended draw routine.
    prg[39..42].copy_from_slice(&[0x4c, 0, 0x88]);
    let progress = 0x80 + 3 * (id >> 3);
    let base = 0x40 + ((id % 10) * 6);
    let [x, y, lives, points, stage] =
        std::array::from_fn(|n| base + ((n + usize::from(id)) % 5) as u8);
    let mut code = vec![0xa5, progress, 0xc9, 6, 0x90, 2, 0xa9, 6, 0xaa];
    let mut table = 0x0a00;
    for (addr, values) in [
        (x, [16, 48, 80, 112, 144, 176, 208]),
        (y, [120, 112, 104, 112, 120, 112, 120]),
        (points, [0, 2, 4, 6, 8, 10, 12]),
        (stage, [1, 1, 1, 2, 2, 2, 3]),
    ] {
        prg[table..table + 7].copy_from_slice(&values);
        let [l, h] = (0x8000 + table as u16).to_le_bytes();
        code.extend([0xbd, l, h, 0x85, addr]);
        table += 8;
    }
    code.extend([
        0xa5, 0x21, 0x38, 0xe9, 1, 0x29, 15, 0xa8, 0xb9, 0x40, 0x8a, 0x85, lives,
    ]);
    prg[0xa40..0xa50].copy_from_slice(&[3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1]);
    if quest {
        crate::quest::hud(&mut code, id, stage, lives, points);
    }
    put(&mut code, 0, 0x2003);
    for tile in 0..4u8 {
        code.extend([
            0xa5,
            y,
            0x18,
            0x69,
            if tile < 2 { 255 } else { 7 },
            0x8d,
            4,
            0x20,
        ]);
        put(&mut code, tile, 0x2004);
        put(&mut code, 0, 0x2004);
        code.extend([0xa5, x, 0x18, 0x69, (tile % 2) * 8, 0x8d, 4, 0x20]);
    }
    for (i, addr) in [lives, points, stage].into_iter().enumerate() {
        let top = 7 + 12 * i as u8;
        for v in [top, 4 + i as u8, 0, 192] {
            put(&mut code, v, 0x2004);
        }
        for part in 0..2u8 {
            put(&mut code, top, 0x2004);
            code.extend([0xa5, addr]);
            if part == 0 {
                code.extend([0xc9, 8, 0x90, 2, 0xa9, 8]);
            } else {
                code.extend([0x38, 0xe9, 8, 0xb0, 2, 0xa9, 0]);
            }
            code.extend([0x18, 0x69, 16, 0x8d, 4, 0x20]);
            put(&mut code, 0, 0x2004);
            put(&mut code, 204 + 8 * part, 0x2004);
        }
    }
    if quest {
        // Keep the draw routine below the lookup tables at $8a00.
        let mut banner = Vec::new();
        crate::quest::banner(&mut banner, id);
        banner.push(0x60);
        prg[0xf00..0xf00 + banner.len()].copy_from_slice(&banner);
        code.extend([0x20, 0, 0x8f]);
    }
    // The pitch follows the position. Only the CPU writes to the APU.
    put(&mut code, 1, 0x4015);
    put(&mut code, 0x96, 0x4000);
    put(&mut code, 0x08, 0x4001);
    prg[0xa50..0xa57].copy_from_slice(&[253, 225, 201, 189, 169, 150, 126]);
    code.extend([0xbd, 0x50, 0x8a, 0x8d, 2, 0x40]);
    put(&mut code, 0x08, 0x4003);
    if echo {
        put(&mut code, 0x0f, 0x4010);
        put(&mut code, 0x30, 0x4012);
        put(&mut code, 1, 0x4013);
        put(&mut code, 0x11, 0x4015);
    }
    code.extend([0x4c, 0, 0x80]);
    assert!(code.len() < 512);
    prg[0x800..0x800 + code.len()].copy_from_slice(&code);
    image
}

#[test]
fn hardware_produces_visible_hud_and_reproducible_audio() {
    for id in [0, 37, 255] {
        let mut nes = crate::Nes::cold(crate::load(&lab_image(id)).unwrap());
        nes.frame(0).unwrap();
        let mut twin = nes.clone();
        let mask = [8, 1, 32, 4, 128, 16, 2, 64][usize::from(id & 7)];
        for _ in 0..6 {
            nes.frame(mask).unwrap();
            twin.frame(mask).unwrap();
            assert_eq!(nes.audio(), twin.audio());
            assert!((790..=810).contains(&nes.audio().len()));
            assert!(nes.audio().iter().any(|s| *s != 0));
        }
        let p = nes.video();
        assert_eq!(p[128 * 256 + 216], 0x30);
        for (y, width) in [(10, 2), (22, 12), (34, 3)] {
            assert_eq!(
                p[y * 256 + 204..y * 256 + 220]
                    .iter()
                    .filter(|&&v| v == 0x16)
                    .count(),
                width
            );
        }
        assert_eq!(nes, twin);
    }
}
