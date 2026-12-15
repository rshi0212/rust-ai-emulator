//! Duet's controller program runs inside the cartridge. X holds the timer,
//! Y holds the lamp state. Only the pad echo and lamp state enter work RAM.

fn wiring(id: u8) -> [u8; 4] {
    let chords: Vec<_> = (1u8..=255)
        .filter(|m| m.count_ones() == 2 && *m != 0x30 && *m != 0xc0)
        .collect();
    std::array::from_fn(|i| chords[(usize::from(id & 31) + i * 9) % chords.len()])
}

fn lag(id: u8, stage: u8) -> u8 {
    2 + ((id >> 5) + stage) % 3
}

pub(super) fn program(input: &mut Vec<u8>, prg: &mut [u8], id: u8, mirror: u8) {
    let keys = wiring(id);
    prg[0x1000..0x1003].copy_from_slice(&keys[..3]);
    for i in 0..3u8 {
        prg[0x1010 + usize::from(i)] = lag(id, i);
    }
    // The common code has already strobed controller one. LSR puts each
    // serial bit in carry. Eight RORs overwrite every bit of the old echo.
    for _ in 0..8 {
        input.extend([0xad, 0x16, 0x40, 0x4a, 0x66, mirror]);
    }
    input.extend([
        0xe0, 0, 0xf0, 7, // CPX #0, BEQ check
        0xca, 0xd0, 1, 0xc8, // DEX, BNE draw, INY
        0x4c, 0, 0x81, // JMP draw
        0xc0, 3, 0x90, 3, // check: CPY #3, BCC compare
        0x4c, 0, 0x81, // terminal
        0xa5, mirror, 0xd9, 0, 0x90, // compare: LDA echo, CMP $9000,Y
        0xd0, 6, 0xbe, 0x10, 0x90, // BNE other, LDX $9010,Y
        0x4c, 0, 0x81, // JMP draw
    ]);
    if id >= 128 {
        // A second absorbing outcome makes terminal inference ambiguous.
        input.extend([0xc9, keys[3], 0xd0, 2, 0xa0, 4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{field::Game, load, Nes};

    #[test]
    fn independent_buttons_never_start_a_timer() {
        for id in [37, 101, 202] {
            let mut machine = Nes::cold(load(&Game::Duet.image(id)).unwrap());
            for mask in 0..8 {
                machine.frame(1 << mask).unwrap();
                assert_eq!(machine.ram()[0x20 + usize::from(id >> 3)], 1 << mask);
            }
            for _ in 0..6 {
                machine.frame(0).unwrap();
            }
            assert_eq!(machine.ram()[0x60 + usize::from(id % 91)], 0);
        }
    }

    #[test]
    fn delayed_pairs_light_lamps_and_another_terminal_is_not_a_win() {
        for id in [0, 37, 47, 101, 202, 255] {
            let mut machine = Nes::cold(load(&Game::Duet.image(id)).unwrap());
            let mut other = machine.clone();
            let index = 0x60 + usize::from(id % 91);
            let keys = wiring(id);
            for stage in 0..3u8 {
                machine.frame(keys[usize::from(stage)]).unwrap();
                assert_eq!(machine.ram()[index], stage);
                for t in 1..=lag(id, stage) {
                    machine.frame(0).unwrap();
                    assert_eq!(machine.ram()[index], stage + u8::from(t == lag(id, stage)));
                }
            }
            assert_eq!(machine.video()[29 * 256 + 200], 48);
            other.frame(keys[3]).unwrap();
            assert_eq!(other.ram()[index], if id >= 128 { 4 } else { 0 });
            assert_ne!(other.video()[29 * 256 + 200], 48);
        }
    }

    #[test]
    fn transfer_pair_shares_controls_but_not_delays_or_state_addresses() {
        assert_eq!(wiring(37), wiring(101));
        assert_ne!(wiring(37), wiring(47));
        assert_ne!(lag(37, 0), lag(101, 0));
        for id in 0..=255 {
            let mut keys = wiring(id);
            keys.sort();
            assert!(keys.windows(2).all(|v| v[0] != v[1]));
        }
    }
}
