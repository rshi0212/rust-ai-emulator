//! Tempo runs entirely in PRG. X counts held and neutral frames. Y counts lamps.
//! No host timer or helper writes to RAM while the program is running.

fn beat(id: u8, stage: u8) -> (u8, u8, u8, u8) {
    let button = id.wrapping_add(3 * stage) & 7;
    let other = (button + 1 + (((id >> 3) & 3) + stage * 2) % 7) & 7;
    let hold = 2 + ((id >> 5) + stage) % 3;
    let gap = 1 + ((id >> 4) + 2 * stage) % 3;
    (1 << button, hold, gap, 1 << other)
}

fn branch(code: &mut Vec<u8>, op: u8) -> usize {
    code.extend([op, 0]);
    code.len() - 1
}

fn bind(code: &mut [u8], operands: &[usize]) {
    for &index in operands {
        let offset = i8::try_from(code.len() - (index + 1)).unwrap();
        code[index] = offset as u8;
    }
}

pub(super) fn program(code: &mut Vec<u8>, prg: &mut [u8], id: u8, mirror: u8) {
    for stage in 0..3u8 {
        let (key, hold, gap, tap) = beat(id, stage);
        let base = 0x1000 + usize::from(stage);
        prg[base] = key;
        prg[base + 16] = hold;
        prg[base + 32] = hold + gap;
        prg[base + 48] = tap;
    }
    for _ in 0..8 {
        code.extend([0xad, 0x16, 0x40, 0x4a, 0x66, mirror]);
    }
    code.extend([0xc0, 3]); // CPY #3
    let done = branch(code, 0xb0);
    code.extend([0xa5, mirror]); // LDA echo
    let released = branch(code, 0xf0);
    code.extend([0xd9, 0, 0x90]); // CMP key,Y
    let held = branch(code, 0xf0);
    code.extend([0xd9, 0x30, 0x90]); // CMP tap,Y
    let wrong = branch(code, 0xd0);
    code.extend([0x8a, 0xd9, 0x20, 0x90]); // TXA, CMP deadline,Y
    let early = branch(code, 0xd0);
    code.push(0xc8); // INY, then reset X

    bind(code, &[done, wrong, early]);
    code.extend([0xa2, 0]); // LDX #0
    let cleared = branch(code, 0xf0); // always

    bind(code, &[released]);
    code.extend([0x8a, 0xd9, 0x10, 0x90]); // TXA, CMP hold,Y
    let short = branch(code, 0x90);
    code.extend([0xd9, 0x20, 0x90]); // CMP deadline,Y
    let waiting = branch(code, 0x90);
    let late = branch(code, 0xb0);

    bind(code, &[held]);
    code.extend([0x8a, 0xd9, 0x10, 0x90]);
    let growing = branch(code, 0x90);
    bind(code, &[short, late]);
    code.extend([0xa2, 0]);
    let expired = branch(code, 0xf0);

    bind(code, &[waiting, growing]);
    code.push(0xe8); // INX
    bind(code, &[cleared, expired]);
    code.extend([0x86, 0x40 + (id & 31)]); // STX phase
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{field::Game, load, Nes};

    fn play(nes: &mut Nes, key: u8, hold: u8, gap: u8, tap: u8) {
        for _ in 0..hold {
            nes.frame(key).unwrap();
        }
        for _ in 0..gap {
            nes.frame(0).unwrap();
        }
        nes.frame(tap).unwrap();
    }

    #[test]
    fn timing_errors_clear_the_counter_and_only_valid_taps_light_lamps() {
        for id in [0, 37, 47, 101, 255] {
            let mut nes = Nes::cold(load(&Game::Tempo.image(id)).unwrap());
            let at = 0x60 + usize::from(id % 91);
            for stage in 0..3 {
                let (key, h, g, tap) = beat(id, stage);
                for (hold, gap, end) in [
                    (h - 1, g, tap),
                    (h + 1, g, tap),
                    (h, g - 1, tap),
                    (h, g + 1, tap),
                    (h, g, tap | key),
                ] {
                    let mut wrong = nes.clone();
                    play(&mut wrong, key, hold, gap, end);
                    assert_eq!(wrong.ram()[at], stage);
                    assert_eq!(wrong.ram()[0x40 + usize::from(id & 31)], 0);
                }
                play(&mut nes, key, h, g, tap);
                assert_eq!(nes.ram()[at], stage + 1);
                assert_eq!(nes.video()[29 * 256 + 200] == 48, stage == 2);
            }
            nes.frame(255).unwrap();
            assert_eq!(nes.ram()[at], 3);
        }
    }

    #[test]
    fn all_patterns_use_two_distinct_single_buttons() {
        for id in 0..=255 {
            for stage in 0..3 {
                let (key, hold, gap, tap) = beat(id, stage);
                assert_eq!((key | tap).count_ones(), 2);
                assert!((2..=4).contains(&hold) && (1..=3).contains(&gap));
            }
        }
    }
}
