//! A variable-length input language. X indexes a stream in PRG, Y counts
//! checkpoints. Mistakes rewind only the current phrase. All logic runs on NES.

fn phrases(id: u8) -> [Vec<u8>; 3] {
    let key = |n: u8| 1u8 << (id.wrapping_add(n) & 7);
    let pairs: Vec<_> = (1u8..=255)
        .filter(|b| b.count_ones() == 2 && *b != 48 && *b != 192)
        .collect();
    let pair = |n: usize| pairs[(usize::from(id & 63) + n) % pairs.len()];
    let mut parts = [
        vec![pair(0), key(2)],
        vec![key(0), key(0), 0, pair(9)],
        vec![key(3), pair(17), key(1)],
    ];
    if id & 8 != 0 {
        parts[0].insert(1, 0);
    }
    if id & 16 != 0 {
        parts[2].insert(2, pair(17));
    }
    parts.rotate_left(usize::from(id >> 6) % 3);
    parts
}

fn trap(id: u8) -> u8 {
    1 << (id.wrapping_add(6) & 7)
}

pub(super) fn program(code: &mut Vec<u8>, prg: &mut [u8], id: u8, mirror: u8) {
    let cue = 0xc0 + (id >> 2);
    let mut cursor = 0;
    for (stage, phrase) in phrases(id).iter().enumerate() {
        prg[0x1020 + stage] = cursor;
        for (i, &mask) in phrase.iter().enumerate() {
            prg[0x1000 + usize::from(cursor)] = mask;
            cursor += 1;
            prg[0x1010 + usize::from(cursor)] = (stage + usize::from(i + 1 == phrase.len())) as u8;
            prg[0x1100 + usize::from(cursor)] = cursor.wrapping_mul(id | 1);
        }
    }
    for _ in 0..8 {
        code.extend([0xad, 0x16, 0x40, 0x4a, 0x66, mirror]);
    }
    code.extend([
        0xc0, 3, 0x90, 3, // CPY #3, BCC compare
        0x4c, 0, 0x81, // terminal
        0xa5, mirror, // LDA echo
    ]);
    if id >= 128 {
        code.extend([
            0xc9,
            trap(id),
            0xd0,
            9, // never part of a phrase
            0xa0,
            4,
            0xa2,
            0,
            0x86,
            cue,
            0x4c,
            0,
            0x81,
        ]);
    }
    code.extend([
        0xdd, 0, 0x90, 0xd0, 8, // CMP stream,X / BNE rewind
        0xe8, 0xbd, 0x10, 0x90, 0xa8, // INX / LDA lamps,X / TAY
        0x4c, 0, 0, // JMP publish
        0xbe, 0x20, 0x90, // rewind: LDX checkpoint,Y
    ]);
    let publish = code.len();
    code[publish - 5..publish - 3].copy_from_slice(&(0x8000 + publish as u16).to_le_bytes());
    code.extend([0xbd, 0, 0x91, 0x85, cue]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{field::Game, load, Nes};

    #[test]
    fn mixed_inputs_rewind_at_checkpoints_and_freeze_at_the_goal() {
        for id in [0, 37, 47, 101, 202, 255] {
            let mut nes = Nes::cold(load(&Game::Weave.image(id)).unwrap());
            let status = 0x60 + usize::from(id % 91);
            let cue = 0xc0 + usize::from(id >> 2);
            for (stage, part) in phrases(id).iter().enumerate() {
                let checkpoint = nes.ram()[cue];
                for (i, &mask) in part.iter().enumerate() {
                    let mut missed = nes.clone();
                    missed.frame(255).unwrap();
                    assert_eq!(missed.ram()[status], stage as u8);
                    assert_eq!(missed.ram()[cue], checkpoint);
                    nes.frame(mask).unwrap();
                    assert_ne!(nes.ram()[cue], checkpoint);
                    assert_eq!(nes.ram()[status] > stage as u8, i + 1 == part.len());
                }
            }
            nes.frame(trap(id)).unwrap();
            assert_eq!(nes.ram()[status], 3);
            assert_eq!(nes.video()[29 * 256 + 200], 48);
        }
    }

    #[test]
    fn failure_is_absorbing_but_never_shows_the_completion_marker() {
        let id = 202;
        let mut nes = Nes::cold(load(&Game::Weave.image(id)).unwrap());
        nes.frame(trap(id)).unwrap();
        for key in phrases(id).into_iter().flatten() {
            nes.frame(key).unwrap();
        }
        assert_eq!(nes.ram()[0x60 + usize::from(id % 91)], 4);
        assert_ne!(nes.video()[29 * 256 + 200], 48);
    }

    #[test]
    fn all_patterns_are_legal_and_a_transfer_can_reorder_whole_phrases() {
        for id in 0..=255 {
            let parts = phrases(id);
            assert!(parts
                .iter()
                .flatten()
                .all(|&k| k != trap(id) && k.count_ones() <= 2 && k != 48 && k != 192));
        }
        let mut old = phrases(37);
        old.rotate_left(1);
        assert_eq!(old, phrases(101));
        assert_ne!(old, phrases(47));
    }
}
