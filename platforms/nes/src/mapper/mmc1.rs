//! Standard MMC1B register set, up to 256 KiB PRG. Bit 7 clears a partial load.
use super::Mirror;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mmc1 {
    shift: u8,
    control: u8,
    pattern: [u8; 2],
    program: u8,
}

impl Default for Mmc1 {
    fn default() -> Self {
        Self {
            shift: 0x10,
            control: 0x0c,
            pattern: [0; 2],
            program: 0,
        }
    }
}

impl Mmc1 {
    pub fn write(&mut self, addr: u16, v: u8) {
        if v & 0x80 != 0 {
            self.shift = 0x10;
            self.control |= 0x0c;
            return;
        }
        let commit = self.shift & 1 != 0;
        self.shift = (self.shift >> 1) | ((v & 1) << 4);
        if commit {
            match addr & 0x6000 {
                0 => self.control = self.shift,
                0x2000 => self.pattern[0] = self.shift,
                0x4000 => self.pattern[1] = self.shift,
                _ => self.program = self.shift,
            }
            self.shift = 0x10;
        }
    }
    pub fn mirror(&self) -> Mirror {
        [
            Mirror::Lower,
            Mirror::Upper,
            Mirror::Vertical,
            Mirror::Horizontal,
        ][(self.control & 3) as usize]
    }
    pub fn ram(&self) -> bool {
        self.program & 16 == 0
    }
    pub fn prg(&self, i: usize, size: usize) -> usize {
        let bank = usize::from(self.program & 15);
        let page = match (self.control >> 2) & 3 {
            0 | 1 => (bank & !1) + (i >> 14),
            2 if i < 16384 => 0,
            3 if i >= 16384 => size / 16384 - 1,
            _ => bank,
        };
        (page * 16384 + i % 16384) % size
    }
    pub fn chr(&self, slot: usize) -> usize {
        if self.control & 16 == 0 {
            usize::from(self.pattern[0] & 30) * 4 + slot
        } else {
            usize::from(self.pattern[slot / 4]) * 4 + slot % 4
        }
    }
}
