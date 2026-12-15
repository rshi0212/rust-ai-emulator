//! NTSC timing only, rendering disabled. Events are observed at instruction boundaries.

const FRAME: u32 = 341 * 262;
const START: u32 = 341 * 241 + 1;
const END: u32 = 341 * 261 + 1;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Clock {
    dot: u32,
    vblank: bool,
}

impl Clock {
    pub fn status(&mut self) -> u8 {
        u8::from(std::mem::take(&mut self.vblank)) << 7
    }

    pub fn tick(&mut self, cycles: u8) -> bool {
        let previous = self.dot;
        self.dot += u32::from(cycles) * 3;
        if previous < START && self.dot >= START {
            self.vblank = true;
        }
        if previous < END && self.dot >= END {
            self.vblank = false;
        }
        if self.dot >= FRAME {
            self.dot -= FRAME;
            return true;
        }
        false
    }
}

#[test]
fn status_clears_on_read_and_excess_dots_carry() {
    let mut clock = Clock {
        dot: START - 1,
        vblank: false,
    };
    assert!(!clock.tick(2));
    assert_eq!(clock.status(), 0x80);
    assert_eq!(clock.status(), 0);
    clock.dot = FRAME - 2;
    assert!(clock.tick(2));
    assert_eq!(clock.dot, 4);
}
