//! Self-contained NROM programs for black-box, multi-episode experiments.
//! The host makes the image once. No game callbacks are used during play.
mod art;
pub mod duet;
pub mod tempo;
pub mod weave;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Dock,
    Pulse,
    Relay,
    Duet,
    Tempo,
    Weave,
}

const LANES: [(u8, u8); 13] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (4, 5),
    (6, 7),
    (8, 9),
    (9, 10),
    (10, 11),
    (0, 4),
    (1, 5),
    (2, 6),
    (4, 8),
    (6, 10),
];

impl Game {
    fn next(self, id: u8, state: u8, key: u8) -> u8 {
        match self {
            Self::Dock => {
                // The key is on a dead-end pier. Returning to the same
                // intersection with the key unlocks the exit at node 11.
                let at = state & 15;
                if at == 11 {
                    return state;
                }
                for (a, b) in LANES {
                    let dest = if a == at {
                        b
                    } else if b == at {
                        a
                    } else {
                        continue;
                    };
                    let dir = match i16::from(dest) - i16::from(at) {
                        -4 => 4,
                        4 => 5,
                        -1 => 6,
                        1 => 7,
                        _ => unreachable!(),
                    };
                    let flip = if dir < 6 { id >> 1 } else { id };
                    if key == dir ^ (flip & 1) && (dest != 11 || state & 16 != 0) {
                        return dest | if dest == 3 { 16 } else { state & 16 };
                    }
                }
                state
            }
            Self::Duet | Self::Tempo | Self::Weave => {
                unreachable!("This game uses a full controller latch")
            }
            Self::Relay => {
                // Six latches. The high bit changes which outcome is rare.
                // A tripped latch requires a new cold start. WAIT never trips it.
                if state >= 6 {
                    return state;
                }
                let code = (id & 127)
                    .rotate_left(u32::from(state))
                    .wrapping_add(state * 3);
                match key.wrapping_sub(code) & 7 {
                    0 => state + 1,
                    1 | 2 if id >= 128 => state + 1,
                    1..=3 => state + 8,
                    _ => state,
                }
            }
            Self::Pulse => {
                // Three independent binary switches wired to overlapping lamps.
                if state == 7 {
                    return state;
                }
                match key.wrapping_sub(id) & 7 {
                    0 => state ^ 3,
                    1 => state ^ 6,
                    2 => state ^ 2,
                    _ => state,
                }
            }
        }
    }

    /// Build an original 16 KiB PRG + 8 KiB CHR iNES file.
    pub fn image(self, id: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; 16 + 16384 + 8192];
        bytes[..6].copy_from_slice(b"NES\x1a\x01\x01");
        let (prg, chr) = bytes[16..].split_at_mut(16384);
        art::tiles(self, id, prg, chr);
        let mut init = vec![0x78, 0xa0, 0, 0xa9, 8, 0x8d, 0, 0x20];
        for (address, source, count) in [
            (0x3f00u16, 0x82, 32u8),
            (0x2000, 0x84, 0),
            (0x2100, 0x85, 0),
            (0x2200, 0x86, 0),
            (0x2300, 0x87, 0),
        ] {
            let [hi, lo] = address.to_be_bytes();
            init.extend([0xa9, hi, 0x8d, 6, 0x20, 0xa9, lo, 0x8d, 6, 0x20, 0xa2, 0]);
            init.extend([
                0xbd, 0, source, 0x8d, 7, 0x20, 0xe8, 0xe0, count, 0xd0, 0xf5,
            ]);
        }
        if matches!(self, Self::Duet | Self::Tempo | Self::Weave) {
            init.extend([0xa2, 0]);
        }
        init.extend([0xa9, 0x1e, 0x8d, 1, 0x20, 0x4c, 0, 0x80]);
        prg[0x300..0x300 + init.len()].copy_from_slice(&init);
        prg[0x3ffc..0x3ffe].copy_from_slice(&[0, 0x83]);
        // Keep the state in Y. Dock exposes inventory, Pulse exposes lamps.
        // Relay adds a transient mirror and a scrambled persistent state.
        let mut input = vec![
            0xad, 2, 0x20, 0x10, 0xfb, 0xa9, 1, 0x8d, 0x16, 0x40, 0xa9, 0, 0x8d, 0x16, 0x40,
        ];
        let relay = self == Self::Relay;
        let mirror = 0x20 + (id >> 3);
        if relay {
            // A is zero just after the strobe. Reflect input for one frame.
            input.extend([0x85, mirror]);
        }
        if self == Self::Weave {
            weave::program(&mut input, prg, id, mirror);
        } else if self == Self::Tempo {
            tempo::program(&mut input, prg, id, mirror);
        } else if self == Self::Duet {
            duet::program(&mut input, prg, id, mirror);
        } else {
            for key in 0..8u8 {
                let skip = if relay { 11 } else { 7 };
                input.extend([0xad, 0x16, 0x40, 0x29, 1, 0xf0, skip]);
                if relay {
                    input.extend([0xa9, 1 << key, 0x85, mirror]);
                }
                input.extend([0xb9, key * 32, 0x90, 0xa8, 0x4c, 0, 0x81]);
                for state in 0..32 {
                    prg[0x1000 + usize::from(key) * 32 + usize::from(state)] =
                        self.next(id, state, key);
                }
            }
        }
        input.extend([0x4c, 0, 0x81]);
        assert!(input.len() <= 256);
        prg[..input.len()].copy_from_slice(&input);
        if relay {
            for n in 0..32u8 {
                prg[0x1100 + usize::from(n)] = n.wrapping_mul(id.wrapping_mul(2) | 1);
            }
        }
        let mut draw = vec![
            0xe6,
            2,
            0x98,
            0x29,
            if self == Self::Dock { 16 } else { 7 },
            0x85,
            0x60 + (id & 31),
            0xa9,
            0,
            0x8d,
            3,
            0x20,
        ];
        if matches!(self, Self::Duet | Self::Tempo | Self::Weave) {
            draw[6] = 0x60 + (id % 91);
        }
        if relay {
            // LDA $9100,Y instead of TYA / AND. No progress order in RAM.
            draw[2..5].copy_from_slice(&[0xb9, 0, 0x91]);
        }
        for state in 0..32u8 {
            for (i, byte) in art::objects(self, id, state).into_iter().enumerate() {
                prg[0x2000 + i * 32 + usize::from(state)] = byte;
            }
        }
        for i in 0..24u16 {
            let [lo, hi] = (0xa000 + 32 * i).to_le_bytes();
            draw.extend([0xb9, lo, hi, 0x8d, 4, 0x20]);
        }
        // A blinking beacon in the footer tests idle filtering in both modalities.
        draw.extend([
            0xa9, 211, 0x8d, 4, 0x20, 0xa5, 2, 0x29, 1, 0x09, 8, 0x8d, 4, 0x20, 0xa9, 1, 0x8d, 4,
            0x20, 0xa9, 40, 0x8d, 4, 0x20, 0x4c, 0, 0x80,
        ]);
        assert!(draw.len() <= 256);
        prg[0x100..0x100 + draw.len()].copy_from_slice(&draw);
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{load, Nes};

    #[test]
    fn dock_position_is_visual_and_inventory_is_not() {
        let mut nes = Nes::cold(load(&Game::Dock.image(0)).unwrap());
        nes.frame(0).unwrap();
        nes.frame(128).unwrap();
        let start = *nes.ram();
        nes.frame(128).unwrap();
        let junction = nes.video();
        nes.frame(128).unwrap();
        nes.frame(64).unwrap();
        assert_eq!(nes.video(), junction);
        assert_eq!(nes.ram()[0x60], 16);
        assert_eq!(start[0x60], 0);
        for key in [32, 32, 128] {
            nes.frame(key).unwrap();
        }
        let done = nes.video();
        nes.frame(64).unwrap();
        nes.frame(16).unwrap();
        assert_eq!(nes.video(), done);
    }

    #[test]
    fn pulse_accepts_switches_in_any_order() {
        for id in [0u8, 37, 255] {
            for order in [[0, 1, 2], [2, 0, 1]] {
                let mut nes = Nes::cold(load(&Game::Pulse.image(id)).unwrap());
                for n in order {
                    nes.frame(1 << (id.wrapping_add(n) & 7)).unwrap();
                }
                assert_eq!(nes.ram()[0x60 + usize::from(id & 31)], 7);
            }
        }
    }

    #[test]
    fn relay_has_both_branch_distributions_and_separate_terminal_states() {
        for id in 0..=255 {
            for stage in 0..6 {
                let edges: Vec<_> = (0..8).map(|k| Game::Relay.next(id, stage, k)).collect();
                let count = |v| edges.iter().filter(|&&n| n == v).count();
                assert_eq!(count(stage), 4);
                assert_eq!(count(stage + 1), if id < 128 { 1 } else { 3 });
                assert_eq!(count(stage + 8), if id < 128 { 3 } else { 1 });
                for k in 0..8 {
                    assert_eq!(Game::Relay.next(id, stage + 8, k), stage + 8);
                    assert_eq!(Game::Relay.next(id, 6, k), 6);
                }
            }
        }
    }

    #[test]
    fn relay_exposes_an_echo_a_hidden_transition_and_a_real_finish() {
        for id in [0, 37, 165, 255] {
            let mut game = Nes::cold(load(&Game::Relay.image(id)).unwrap());
            let echo = 0x20 + usize::from(id >> 3);
            let stored = 0x60 + usize::from(id & 31);
            for n in 0..6 {
                let key = (0..8)
                    .find(|&k| Game::Relay.next(id, n, k) == n + 1)
                    .unwrap();
                let mut idle = game.clone();
                idle.frame(0).unwrap();
                game.frame(1 << key).unwrap();
                assert_eq!(game.ram()[echo], 1 << key);
                assert_ne!(game.ram()[stored], idle.ram()[stored]);
                if n % 2 == 0 {
                    assert_eq!(game.video(), idle.video());
                }
                let value = game.ram()[stored];
                game.frame(0).unwrap();
                assert_eq!(game.ram()[echo], 0);
                assert_eq!(game.ram()[stored], value);
                assert_eq!(game.video()[29 * 256 + 200] == 48, n == 5);
            }
        }
    }
}
