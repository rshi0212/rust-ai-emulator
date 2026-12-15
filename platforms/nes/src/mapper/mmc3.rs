//! MMC3B banking and level-triggered IRQ. The PPU currently supplies a
//! scanline approximation, not a time series of filtered A12 edges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Mmc3 {
    select: u8,
    regs: [u8; 8],
    protect: u8,
    latch: u8,
    count: u8,
    reload: bool,
    enabled: bool,
    pub irq: bool,
}
impl Mmc3 {
    pub fn write(&mut self, addr: u16, v: u8, vertical: &mut bool) {
        match addr & 0xe001 {
            0x8000 => self.select = v,
            0x8001 => self.regs[(self.select & 7) as usize] = v,
            0xa000 => *vertical = v & 1 == 0,
            0xa001 => self.protect = v,
            0xc000 => self.latch = v,
            0xc001 => self.reload = true,
            0xe000 => {
                self.enabled = false;
                self.irq = false;
            }
            0xe001 => self.enabled = true,
            _ => unreachable!(),
        }
    }
    pub fn readable(&self) -> bool {
        self.protect & 128 != 0
    }
    pub fn writable(&self) -> bool {
        self.protect & 192 == 128
    }
    pub fn clock(&mut self) {
        if self.reload || self.count == 0 {
            self.count = self.latch;
            self.reload = false;
        } else {
            self.count -= 1;
        }
        if self.enabled && self.count == 0 {
            self.irq = true;
        }
    }
    pub fn prg(&self, i: usize, size: usize) -> usize {
        let last = size / 8192 - 1;
        let page = match i >> 13 {
            3 => last,
            1 => usize::from(self.regs[7] & 63),
            slot if (slot == 0) == (self.select & 64 == 0) => usize::from(self.regs[6] & 63),
            _ => last - 1,
        };
        (page * 8192 + i % 8192) % size
    }
    pub fn chr(&self, slot: usize) -> usize {
        let s = slot ^ (usize::from(self.select >> 7) * 4);
        if s < 4 {
            usize::from(self.regs[s / 2] & 0xfe) + (s & 1)
        } else {
            usize::from(self.regs[s - 2])
        }
    }
}
