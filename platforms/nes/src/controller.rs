//! Serial controller. The input byte is A, B, Select, Start, Up, Down, Left, Right (LSB first).

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pad {
    pub buttons: u8,
    latched: u8,
    strobe: bool,
}

impl Pad {
    pub fn write(&mut self, value: u8) {
        let next = value & 1 != 0;
        if self.strobe && !next {
            self.latched = self.buttons;
        }
        self.strobe = next;
    }

    pub fn read(&mut self) -> u8 {
        if self.strobe {
            return self.buttons & 1;
        }
        let bit = self.latched & 1;
        self.latched = (self.latched >> 1) | 0x80;
        bit
    }
}

#[test]
fn strobe_and_serial_order() {
    let mut pad = Pad::default();
    pad.buttons = 0b1001_0101;
    pad.write(1);
    assert_eq!((pad.read(), pad.read()), (1, 1));
    pad.write(0);
    pad.buttons = 0;
    let bits: Vec<_> = (0..10).map(|_| pad.read()).collect();
    assert_eq!(bits, [1, 0, 1, 0, 1, 0, 0, 1, 1, 1]);
}
