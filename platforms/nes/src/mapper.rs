//! Per-machine mapper state. Immutable resources and untouched RAM pages
//! are shared between snapshots until a write diverges.
mod mmc1;
mod mmc3;
use crate::Error;
use std::sync::Arc;

const PRG: usize = 16384;
const CHR: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapper {
    Nrom,
    Mmc1,
    Uxrom,
    Cnrom,
    Mmc3,
    Axrom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirror {
    Lower,
    Upper,
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Registers {
    Fixed,
    Discrete(usize),
    Axrom(u8),
    One(mmc1::Mmc1),
    Three(mmc3::Mmc3),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cartridge {
    prg: Arc<[u8]>,
    chr: Arc<[u8]>,
    writable: bool,
    vertical: bool,
    board: Mapper,
    registers: Registers,
    wram: Option<Arc<[u8; 8192]>>,
    pages: [usize; 8],
    window: Option<Arc<[u8; 8192]>>,
}

impl Cartridge {
    pub(crate) fn new(board: Mapper, prg: &[u8], chr: &[u8], vertical: bool) -> Self {
        let registers = match board {
            Mapper::Axrom => Registers::Axrom(0),
            Mapper::Nrom => Registers::Fixed,
            Mapper::Mmc1 => Registers::One(Default::default()),
            Mapper::Mmc3 => Registers::Three(Default::default()),
            _ => Registers::Discrete(0),
        };
        let mut c = Self {
            prg: Arc::from(prg),
            chr: if chr.is_empty() {
                vec![0; CHR].into()
            } else {
                Arc::from(chr)
            },
            writable: chr.is_empty(),
            vertical,
            board,
            registers,
            wram: matches!(board, Mapper::Mmc1 | Mapper::Mmc3).then(|| Arc::new([0; 8192])),
            pages: std::array::from_fn(|i| i),
            window: None,
        };
        c.remap();
        c
    }
    pub fn mapper(&self) -> Mapper {
        self.board
    }
    pub fn prg_size(&self) -> usize {
        self.prg.len()
    }
    pub fn chr_ram(&self) -> bool {
        self.writable
    }
    pub fn chr(&self) -> &[u8] {
        if let Some(ref window) = self.window {
            return window.as_slice();
        }
        let start = self.pages[0] * 1024;
        &self.chr[start..start + CHR]
    }
    fn remap(&mut self) {
        let pages: [usize; 8] = std::array::from_fn(|s| {
            let p = match &self.registers {
                Registers::One(r) => r.chr(s),
                Registers::Three(r) => r.chr(s),
                Registers::Discrete(n) if self.board == Mapper::Cnrom => n * 8 + s,
                _ => s,
            };
            p % (self.chr.len() / 1024)
        });
        if self.pages == pages {
            return;
        }
        self.pages = pages;
        self.window = if pages.iter().enumerate().all(|(i, p)| *p == pages[0] + i) {
            None
        } else {
            let mut buf = [0; 8192];
            for (slot, page) in pages.into_iter().enumerate() {
                buf[slot * 1024..slot * 1024 + 1024]
                    .copy_from_slice(&self.chr[page * 1024..page * 1024 + 1024]);
            }
            Some(Arc::new(buf))
        };
    }
    pub fn mirroring(&self) -> Mirror {
        match &self.registers {
            Registers::Axrom(value) => {
                if value & 16 == 0 {
                    Mirror::Lower
                } else {
                    Mirror::Upper
                }
            }
            Registers::One(r) => r.mirror(),
            _ if self.vertical => Mirror::Vertical,
            _ => Mirror::Horizontal,
        }
    }
    pub fn vertical_mirroring(&self) -> bool {
        self.mirroring() == Mirror::Vertical
    }
    pub(crate) fn byte(&self, addr: u16) -> u8 {
        let i = usize::from(addr - 0x8000);
        let size = self.prg.len();
        let index = match &self.registers {
            Registers::Axrom(value) => (usize::from(value & 7) * 32768 + i) % size,
            Registers::One(r) => r.prg(i, size),
            Registers::Three(r) => r.prg(i, size),
            Registers::Discrete(bank) if self.board == Mapper::Uxrom => {
                if i < PRG {
                    bank * PRG + i
                } else {
                    size - PRG + i % PRG
                }
            }
            _ => i % size,
        };
        self.prg[index]
    }
    pub(crate) fn select(&mut self, addr: u16, value: u8) -> Result<(), Error> {
        let before = self.byte(addr);
        match &mut self.registers {
            Registers::Fixed => return Err(Error::Write(addr)),
            Registers::Axrom(reg) => *reg = value & 0x17,
            Registers::One(r) => r.write(addr, value),
            Registers::Three(r) => r.write(addr, value, &mut self.vertical),
            Registers::Discrete(bank) => {
                let count = if self.board == Mapper::Uxrom {
                    self.prg.len() / PRG
                } else {
                    self.chr.len() / CHR
                };
                *bank = usize::from(value & before) & (count - 1);
            }
        }
        self.remap();
        Ok(())
    }
    pub(crate) fn enable_nrom_ram(&mut self) {
        debug_assert_eq!(self.board, Mapper::Nrom);
        self.wram = Some(Arc::new([0; 8192]));
    }
    pub(crate) fn read_ram(&self, addr: u16) -> Result<u8, Error> {
        let ram = self.wram.as_ref().ok_or(Error::Read(addr))?;
        let enabled = match &self.registers {
            Registers::Fixed => true,
            Registers::One(r) => r.ram(),
            Registers::Three(r) => r.readable(),
            _ => false,
        };
        Ok(if enabled {
            ram[usize::from(addr & 8191)]
        } else {
            0
        })
    }
    pub(crate) fn write_ram(&mut self, addr: u16, v: u8) -> Result<(), Error> {
        let ram = self.wram.as_mut().ok_or(Error::Write(addr))?;
        let enabled = match &self.registers {
            Registers::Fixed => true,
            Registers::One(r) => r.ram(),
            Registers::Three(r) => r.writable(),
            _ => false,
        };
        if enabled {
            Arc::make_mut(ram)[usize::from(addr & 8191)] = v;
        }
        Ok(())
    }
    pub(crate) fn write_chr(&mut self, index: usize, value: u8) {
        if self.writable {
            let page = self.pages[index / 1024];
            Arc::make_mut(&mut self.chr)[page * 1024 + index % 1024] = value;
            if let Some(ref mut buf) = self.window {
                for (i, p) in self.pages.iter().enumerate() {
                    if *p == page {
                        Arc::make_mut(buf)[i * 1024 + index % 1024] = value;
                    }
                }
            }
        }
    }
    pub(crate) fn irq(&self) -> bool {
        matches!(&self.registers, Registers::Three(r) if r.irq)
    }
    pub(crate) fn scanline(&mut self) {
        if let Registers::Three(r) = &mut self.registers {
            r.clock();
        }
    }
    pub(crate) fn reset(&self) -> u16 {
        u16::from_le_bytes([self.byte(0xfffc), self.byte(0xfffd)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{load, Nes};

    fn make(board: Mapper, ram: bool) -> Cartridge {
        let prg: Vec<u8> = (0..131072).map(|i| (i / 8192) as u8).collect();
        let chr: Vec<u8> = (0..32768).map(|i| (i / 1024) as u8).collect();
        Cartridge::new(board, &prg, if ram { &[] } else { &chr }, false)
    }
    fn serial(c: &mut Cartridge, a: u16, v: u8) {
        for i in 0..5 {
            c.select(a, (v >> i) & 1).unwrap();
        }
    }
    #[test]
    fn mmc1_serial_modes_reset_and_mirroring() {
        let mut c = make(Mapper::Mmc1, false);
        assert_eq!(c.byte(0xc000), 14);
        c.select(0xe000, 1).unwrap();
        c.select(0x8000, 128).unwrap();
        serial(&mut c, 0xe000, 3);
        assert_eq!((c.byte(0x8000), c.byte(0xc000)), (6, 14));
        serial(&mut c, 0x8000, 10);
        assert_eq!(c.mirroring(), Mirror::Vertical);
        assert_eq!((c.byte(0x8000), c.byte(0xc000)), (0, 6));
        serial(&mut c, 0x8000, 1);
        assert_eq!(c.mirroring(), Mirror::Upper);
        assert_eq!((c.byte(0x8000), c.byte(0xc000)), (4, 6));
        serial(&mut c, 0xa000, 5);
        assert_eq!(c.chr()[0], 16);
        serial(&mut c, 0x8000, 0x1f);
        serial(&mut c, 0xc000, 2);
        assert_eq!(c.mirroring(), Mirror::Horizontal);
        assert_eq!((c.chr()[0], c.chr()[4096]), (20, 8));
        c.write_ram(0x6123, 88).unwrap();
        serial(&mut c, 0xe000, 16);
        c.write_ram(0x6123, 99).unwrap();
        assert_eq!(c.read_ram(0x6123), Ok(0));
        serial(&mut c, 0xe000, 0);
        assert_eq!(c.read_ram(0x6123), Ok(88));
    }

    #[test]
    fn mmc3_inversion_and_protection() {
        let mut c = make(Mapper::Mmc3, false);
        for (r, v) in [(6, 5), (7, 11), (0, 9), (2, 15)] {
            c.select(0x8000, r).unwrap();
            c.select(0x8001, v).unwrap();
        }
        let banks = |cart: &Cartridge| [0x8000, 0xa000, 0xc000, 0xe000].map(|a| cart.byte(a));
        assert_eq!(banks(&c), [5, 11, 14, 15]);
        assert_eq!((c.chr()[0], c.chr()[1024], c.chr()[4096]), (8, 9, 15));
        c.select(0x8000, 0xc0).unwrap();
        assert_eq!(banks(&c), [14, 11, 5, 15]);
        assert_eq!((c.chr()[0], c.chr()[4096]), (15, 8));
        c.select(0xa000, 0).unwrap();
        assert!(c.vertical_mirroring());
        c.select(0xa001, 0x80).unwrap();
        c.write_ram(0x7fff, 53).unwrap();
        let old = c.clone();
        c.select(0xa001, 0xc0).unwrap();
        c.write_ram(0x7fff, 99).unwrap();
        assert_eq!(c.read_ram(0x7fff), Ok(53));
        c.select(0xa001, 0x80).unwrap();
        c.write_ram(0x7fff, 12).unwrap();
        assert_eq!(old.read_ram(0x7fff), Ok(53));
    }

    #[test]
    fn chr_ram_aliases_live_and_are_isolated_on_fork() {
        let mut c = make(Mapper::Mmc1, true);
        serial(&mut c, 0x8000, 0x1c);
        let old = c.clone();
        c.write_chr(4097, 42);
        assert_eq!((c.chr()[1], c.chr()[4097]), (42, 42));
        assert_eq!(old.chr()[1], 0);
        serial(&mut c, 0xc000, 1);
        assert_eq!((c.chr()[1], c.chr()[4097]), (42, 0));
    }

    #[test]
    fn mmc3_irq_reload_acknowledge_and_zero_latch() {
        let mut c = make(Mapper::Mmc3, true);
        for (a, v) in [(0xc000, 2), (0xc001, 0), (0xe001, 0)] {
            c.select(a, v).unwrap();
        }
        c.scanline();
        c.scanline();
        assert!(!c.irq());
        c.scanline();
        assert!(c.irq());
        c.select(0xe000, 0).unwrap();
        assert!(!c.irq());
        c.select(0xc000, 0).unwrap();
        c.select(0xe001, 0).unwrap();
        c.scanline();
        assert!(c.irq());
    }

    #[test]
    fn synthetic_mmc3_rom_delivers_irq_to_cpu() {
        let mut rom = vec![0; 16 + 32768 + 8192];
        rom[..7].copy_from_slice(&[78, 69, 83, 26, 2, 1, 64]);
        let last = 16 + 24576;
        let mut code = vec![0x78];
        for (addr, v) in [
            (0x2000u16, 8),
            (0x2001, 0x18),
            (0xc000, 3),
            (0xc001, 0),
            (0xe001, 0),
        ] {
            let [l, h] = addr.to_le_bytes();
            code.extend([0xa9, v, 0x8d, l, h]);
        }
        code.extend([0x58, 0x4c, 27, 0xe0]);
        rom[last..last + code.len()].copy_from_slice(&code);
        rom[last + 256..last + 262].copy_from_slice(&[0xe6, 9, 0x8d, 0, 0xe0, 0x40]);
        rom[last + 8188..last + 8192].copy_from_slice(&[0, 0xe0, 0, 0xe1]);
        let mut game = Nes::cold(load(&rom).unwrap());
        game.frame(0).unwrap();
        assert_eq!(game.ram()[9], 1);
    }
}
