//! A two-leg course executed entirely by the guest CPU. The menu, input
//! checks, two-frame recovery and finish are table-driven 6502 instructions.
pub fn quest_image(id: u8) -> Vec<u8> {
    let mut image = crate::lab::course(id);
    let (prg, chr) = image[16..].split_at_mut(16384);
    let state = slot(id);
    let progress = 0x80 + 3 * (id >> 3);
    let first = id & 7;
    let second = (first + 1 + ((id >> 3) % 7)) % 8;
    let mut required = [0; 16];
    required[0] = 1 << ((3 + (id >> 6)) & 7);
    required[1..6].fill(1 << first);
    required[6..11].fill(1 << second);
    let mut hazard = [0; 16];
    hazard[1..6].fill(1 << ((first + 3) % 8));
    hazard[6..11].fill(1 << ((second + 5) % 8));
    let advance = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 11, 13, 1, 15, 6];
    let idle = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 1, 15, 6];
    let fall = [0, 12, 12, 12, 12, 12, 14, 14, 14, 14, 14, 11, 13, 1, 15, 6];
    let distance = [0, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 6, 0, 0, 0, 0];
    let stage = [0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 2, 2];
    let alive = [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0];
    let points = [0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0, 0, 5, 5];
    let labels = [0, 5, 5, 5, 5, 5, 10, 10, 10, 10, 10, 20, 15, 15, 15, 15];
    for (i, table) in [
        required, hazard, advance, idle, fall, distance, stage, alive, points, labels,
    ]
    .iter()
    .enumerate()
    {
        let base = 0xe00 + 16 * i;
        prg[base..base + 16].copy_from_slice(table);
    }
    // Keep the original wait for vblank and strobe, then read all eight bits.
    prg[15..18].copy_from_slice(&[0x4c, 0, 0x8d]);
    let play = [
        0xa2, 8, 0xad, 0x16, 0x40, 0x4a, 0x66, 2, 0xca, 0xd0, 0xf7, // pad -> $02
        0xa6, state, 0xa5, 2, 0x3d, 0, 0x8e, 0xf0, 6, // required?
        0xbd, 0x20, 0x8e, 0x4c, 0x2a, 0x8d, 0xa5, 2, 0x3d, 0x10, 0x8e, 0xf0, 6, // hazard?
        0xbd, 0x40, 0x8e, 0x4c, 0x2a, 0x8d, 0xbd, 0x30, 0x8e, // passive transition
        0x85, state, 0xaa, 0xbd, 0x50, 0x8e, 0x85, progress, 0xa9, 0, 0x85, 2, 0x4c, 0x1d, 0x80,
    ];
    prg[0xd00..0xd00 + play.len()].copy_from_slice(&play);
    let font = [
        ('A', [14, 17, 17, 31, 17, 17, 17]),
        ('C', [15, 16, 16, 16, 16, 16, 15]),
        ('D', [30, 17, 17, 17, 17, 17, 30]),
        ('E', [31, 16, 16, 30, 16, 16, 31]),
        ('F', [31, 16, 16, 30, 16, 16, 16]),
        ('L', [16, 16, 16, 16, 16, 16, 31]),
        ('R', [30, 17, 17, 30, 20, 18, 17]),
        ('Y', [17, 17, 10, 4, 4, 4, 4]),
        ('1', [4, 12, 4, 4, 4, 4, 14]),
        ('2', [14, 17, 1, 2, 4, 8, 31]),
        (' ', [0; 7]),
    ];
    for (i, (_, glyph)) in font.iter().enumerate() {
        let start = 0x1000 + 16 * (32 + i);
        for (row, bits) in glyph.iter().enumerate() {
            chr[start + row] = bits << 2;
            chr[start + 8 + row] = bits << 2;
        }
    }
    for (i, c) in "READYFLY 1FLY 2FALL CLEAR".chars().enumerate() {
        prg[0xea0 + i] = 32 + font.iter().position(|x| x.0 == c).unwrap() as u8;
    }
    image
}

pub(crate) fn slot(id: u8) -> u8 {
    8 + id % 16
}

pub(crate) fn hud(code: &mut Vec<u8>, id: u8, stage: u8, lives: u8, points: u8) {
    code.extend([0xa4, slot(id)]);
    for (table, dest) in [(0x60, stage), (0x70, lives), (0x80, points)] {
        code.extend([0xb9, table, 0x8e, 0x85, dest]);
    }
}

pub(crate) fn banner(code: &mut Vec<u8>, id: u8) {
    code.extend([0xa4, slot(id), 0xb9, 0x90, 0x8e, 0xa8]);
    for x in 0..5 {
        code.extend([
            0xa9,
            78,
            0x8d,
            4,
            0x20,
            0xb9,
            0xa0,
            0x8e,
            0x8d,
            4,
            0x20,
            0xc8,
            0xa9,
            0,
            0x8d,
            4,
            0x20,
            0xa9,
            108 + 8 * x,
            0x8d,
            4,
            0x20,
        ]);
    }
}

#[test]
fn recovery_returns_to_each_checkpoint_and_finish_is_sticky() {
    for id in [0, 37, 127, 255] {
        let mut c = crate::Nes::cold(crate::load(&quest_image(id)).unwrap());
        let at = usize::from(slot(id));
        c.frame(0).unwrap();
        let title = c.video();
        assert_eq!(c.ram()[at], 0);
        c.frame(1 << (3 + (id >> 6))).unwrap();
        assert_ne!(title, c.video());
        let a = id & 7;
        let b = (a + 1 + ((id >> 3) % 7)) % 8;
        for (leg, key, trap) in [(1, a, 3), (6, b, 5)] {
            assert_eq!(c.ram()[at], leg);
            c.frame(1 << key).unwrap();
            c.frame(1 << ((key + trap) % 8)).unwrap();
            assert!(c.ram()[at] >= 12);
            c.frame(0).unwrap();
            c.frame(0).unwrap();
            assert_eq!(c.ram()[at], leg);
            for _ in 0..5 {
                c.frame(1 << key).unwrap();
            }
        }
        for _ in 0..8 {
            c.frame(1).unwrap();
            assert_eq!(c.ram()[at], 11);
        }
    }
}
