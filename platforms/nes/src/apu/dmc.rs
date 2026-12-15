//! NTSC delta decoder. The reader can run ahead of the shifter by one byte.
//! Keep both in the snapshot, even after the CPU disables further transfers.
const PERIODS: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Dmc {
    flags: u8,
    start: u8,
    size: u8,
    address: u16,
    remaining: u16,
    buffer: Option<u8>,
    shift: Option<u8>,
    bits: u8,
    pub timer: u16,
    pub level: u8,
    pub irq: bool,
}

impl Dmc {
    pub fn new() -> Self {
        Self {
            flags: 0,
            start: 0,
            size: 0,
            address: 0xc000,
            remaining: 0,
            buffer: None,
            shift: None,
            bits: 8,
            timer: PERIODS[0],
            level: 0,
            irq: false,
        }
    }

    fn restart(&mut self) {
        self.address = 0xc000 + u16::from(self.start) * 64;
        self.remaining = 1 + u16::from(self.size) * 16;
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x4010 => {
                self.flags = value;
                if value & 128 == 0 {
                    self.irq = false;
                }
            }
            0x4011 => self.level = value & 127,
            0x4012 => self.start = value,
            0x4013 => self.size = value,
            0x4015 => {
                self.irq = false;
                if value & 16 == 0 {
                    self.remaining = 0;
                } else if self.remaining == 0 {
                    self.restart();
                }
            }
            _ => unreachable!(),
        }
    }

    pub fn status(&self) -> u8 {
        (u8::from(self.irq) << 7) | (u8::from(self.remaining != 0) << 4)
    }

    pub fn fetch(&mut self, read: &mut impl FnMut(u16) -> u8) -> u16 {
        if self.buffer.is_some() || self.remaining == 0 {
            return 0;
        }
        self.buffer = Some(read(self.address));
        self.address = self.address.wrapping_add(1).max(0x8000);
        self.remaining -= 1;
        if self.remaining == 0 {
            if self.flags & 64 != 0 {
                self.restart();
            } else {
                self.irq = self.flags & 128 != 0;
            }
        }
        // Instruction-level model, no CPU read/write phase or OAM arbitration.
        4
    }

    pub fn clock(&mut self) {
        self.timer = PERIODS[usize::from(self.flags & 15)];
        if let Some(byte) = &mut self.shift {
            match *byte & 1 {
                1 if self.level <= 125 => self.level += 2,
                0 if self.level >= 2 => self.level -= 2,
                _ => {}
            }
            *byte >>= 1;
        }
        self.bits -= 1;
        if self.bits == 0 {
            self.bits = 8;
            self.shift = self.buffer.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_fetch_latches_irq_before_the_byte_plays() {
        let mut d = Dmc::new();
        d.write(0x4010, 0x8f);
        d.write(0x4011, 0xfe);
        d.write(0x4012, 3);
        d.write(0x4015, 16);
        assert_eq!(d.status(), 16);
        assert_eq!(
            d.fetch(&mut |a| {
                assert_eq!(a, 0xc0c0);
                1
            }),
            4
        );
        assert_eq!(d.status(), 128);
        d.write(0x4015, 0);
        for _ in 0..8 {
            d.clock();
        }
        assert_eq!((d.status(), d.timer, d.level), (0, 54, 126));
        d.clock();
        assert_eq!(d.level, 126);
        d.clock();
        assert_eq!(d.level, 124);
        d.write(0x4011, 1);
        d.clock();
        assert_eq!(d.level, 1);
    }

    #[test]
    fn loop_reloads_the_reader_without_overwriting_the_buffer() {
        let mut d = Dmc::new();
        d.write(0x4010, 0xc0);
        d.write(0x4015, 16);
        assert_eq!(d.fetch(&mut |_| 0b0000_0010), 4);
        assert_eq!(d.fetch(&mut |_| panic!()), 0);
        assert_eq!(d.status(), 16);
        for _ in 0..8 {
            d.clock();
        }
        assert_eq!(d.fetch(&mut |_| 0xff), 4);
        d.clock();
        assert_eq!(d.level, 0);
        d.clock();
        assert_eq!(d.level, 2);
    }

    #[test]
    fn wrap_into_switchable_program_rom_and_acknowledge() {
        let mut d = Dmc::new();
        d.write(0x4012, 255);
        d.write(0x4013, 4);
        d.write(0x4010, 128);
        d.write(0x4015, 16);
        let mut seen = Vec::new();
        for _ in 0..65 {
            d.fetch(&mut |a| {
                seen.push(a);
                0
            });
            for _ in 0..8 {
                d.clock();
            }
        }
        assert_eq!(seen[0], 0xffc0);
        assert_eq!(&seen[63..], &[0xffff, 0x8000]);
        assert_eq!(d.status(), 128);
        d.write(0x4010, 0);
        assert_eq!(d.status(), 0);
    }
}
