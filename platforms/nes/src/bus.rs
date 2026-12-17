//! CPU transactions, PPU register mirrors and OAM DMA.
use crate::{controller::Pad, ppu::Ppu, Cartridge, Error};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bus {
    pub cart: Cartridge,
    pub ram: [u8; 2048],
    pub pad: Pad,
    pub second: Option<Pad>,
    pub ppu: Ppu,
    pub apu: crate::apu::Apu,
    pub dma: bool,
    pub nrom_writes: Option<Vec<(u16, u8)>>,
}

impl Bus {
    pub fn new(cart: Cartridge) -> Self {
        Self {
            cart,
            ram: [0; 2048],
            pad: Pad::default(),
            second: None,
            ppu: Ppu::new(),
            apu: crate::apu::Apu::new(),
            dma: false,
            nrom_writes: None,
        }
    }

    pub fn read(&mut self, addr: u16) -> Result<u8, Error> {
        match addr {
            0..=0x1fff => Ok(self.ram[usize::from(addr & 0x7ff)]),
            0x2000..=0x3fff => Ok(self.ppu.read(addr & 7, &self.cart)),
            0x4016 => Ok(self.pad.read()),
            0x4015 => Ok(self.apu.read_status()),
            0x4017 => Ok(self.second.as_mut().map_or(0, Pad::read)),
            0x6000..=0x7fff => self.cart.read_ram(addr),
            0x8000..=0xffff => Ok(self.cart.byte(addr)),
            _ => Err(Error::Read(addr)),
        }
    }

    pub fn write(&mut self, addr: u16, value: u8) -> Result<(), Error> {
        match addr {
            0..=0x1fff => self.ram[usize::from(addr & 0x7ff)] = value,
            0x2000..=0x3fff => self.ppu.write(addr & 7, value, &mut self.cart),
            0x4014 => {
                for i in 0..256 {
                    let byte = self.read((u16::from(value) << 8) | i)?;
                    self.ppu.write(4, byte, &mut self.cart);
                }
                self.dma = true;
            }
            0x4016 => {
                self.pad.write(value);
                if let Some(second) = &mut self.second {
                    second.write(value);
                }
            }
            0x4000..=0x4013 | 0x4015 | 0x4017 => self.apu.write(addr, value),
            0x6000..=0x7fff => self.cart.write_ram(addr, value)?,
            0x8000..=0xffff => {
                if let Some(writes) = &mut self.nrom_writes {
                    debug_assert_eq!(self.cart.mapper(), crate::Mapper::Nrom);
                    writes.push((addr, value));
                } else {
                    self.cart.select(addr, value)?;
                }
            }
            _ => return Err(Error::Write(addr)),
        }
        Ok(())
    }
}

#[test]
fn dma_wraps_oam_from_current_address() {
    let mut bus = Bus::new(crate::load(&crate::diagnostic_image()).unwrap());
    bus.ram[0x201] = 0xa5;
    bus.write(0x2003, 255).unwrap();
    bus.write(0x4014, 2).unwrap();
    assert!(bus.dma);
    bus.write(0x2003, 0).unwrap();
    assert_eq!(bus.read(0x2004), Ok(0xa5));
}

#[cfg(test)]
mod boards {
    use super::*;
    use crate::{load, Mapper, Nes};

    fn image(mapper: u8, prg: u8, chr: u8) -> Vec<u8> {
        let end = 16 + prg as usize * 16384;
        let mut bytes = vec![0; end + chr as usize * 8192];
        bytes[..7].copy_from_slice(&[78, 69, 83, 26, prg, chr, mapper << 4]);
        bytes[end - 3] = 0xc0;
        bytes
    }

    fn address(bus: &mut Bus, addr: u16) {
        for byte in addr.to_be_bytes() {
            bus.write(0x2006, byte).unwrap();
        }
    }

    #[test]
    fn uxrom_executes_from_fixed_bank_and_reads_switched_data() {
        let mut rom = image(2, 4, 0);
        let base = 16 + 3 * 16384;
        // LDA #2 / STA $c100 / LDA $8000 / STA $03 / JMP $c00a
        let program = [
            0xa9, 2, 0x8d, 0, 0xc1, 0xad, 0, 0x80, 0x85, 3, 0x4c, 10, 0xc0,
        ];
        rom[base..base + program.len()].copy_from_slice(&program);
        rom[base + 256] = 255;
        rom[16 + 2 * 16384] = 0xa5;
        let cart = load(&rom).unwrap();
        assert_eq!(cart.mapper(), Mapper::Uxrom);
        let mut nes = Nes::cold(cart);
        nes.frame(0).unwrap();
        assert_eq!(nes.ram()[3], 0xa5);
    }

    #[test]
    fn uxrom_conflict_uses_visible_bank_and_snapshot_is_independent() {
        let mut rom = image(2, 16, 0);
        for i in 0..16 {
            rom[16 + i * 16384] = i as u8;
            rom[17 + i * 16384] = if i == 0 { 0xf5 } else { 0x82 };
        }
        let mut bus = Bus::new(load(&rom).unwrap());
        assert_eq!(bus.read(0xc000), Ok(15));
        bus.write(0x8001, 255).unwrap();
        assert_eq!(bus.read(0x8000), Ok(5));
        let mut saved = bus.clone();
        bus.write(0x8001, 255).unwrap();
        assert_eq!(bus.read(0x8000), Ok(2));
        assert_eq!(saved.read(0x8000), Ok(5));
        assert_eq!(bus.read(0xc000), Ok(15));
    }

    #[test]
    fn chr_ram_through_ppudata_is_private_after_fork() {
        for (board, banks) in [(0, 1), (2, 4)] {
            let mut bus = Bus::new(load(&image(board, banks, 0)).unwrap());
            assert!(bus.cart.chr_ram());
            address(&mut bus, 0x1fff);
            bus.write(0x2007, 42).unwrap();
            let saved = bus.clone();
            address(&mut bus, 0x1fff);
            bus.write(0x2007, 7).unwrap();
            address(&mut bus, 0x1fff);
            bus.read(0x2007).unwrap();
            assert_eq!(bus.read(0x2007), Ok(7));
            assert_eq!(saved.cart.chr()[8191], 42);
        }
    }

    #[test]
    fn cnrom_switch_changes_pattern_pixels_without_mutating_rom() {
        let mut rom = image(3, 2, 4);
        rom[16] = 0x02;
        rom[16 + 32768 + 2 * 8192] = 0x80;
        let mut bus = Bus::new(load(&rom).unwrap());
        assert_eq!(bus.cart.mapper(), Mapper::Cnrom);
        address(&mut bus, 0x3f01);
        bus.write(0x2007, 33).unwrap();
        bus.write(0x2001, 10).unwrap();
        assert_eq!(bus.ppu.render(&bus.cart)[0], 0);
        bus.write(0x8000, 3).unwrap();
        address(&mut bus, 0);
        bus.write(0x2007, 0).unwrap();
        assert_eq!(bus.read(0x8000), Ok(2));
        assert_eq!(bus.ppu.render(&bus.cart)[0], 33);
        bus.write(0x8000, 0).unwrap();
        assert_eq!(bus.ppu.render(&bus.cart)[0], 0);
    }

    #[test]
    fn axrom_switches_whole_window_and_single_screen_independently() {
        let mut rom = image(7, 16, 0);
        rom[16 + 32765] = 128;
        for bank in 0..8 {
            rom[16 + bank * 32768] = bank as u8;
            rom[16 + bank * 32768 + 32767] = 0x80 + bank as u8;
        }
        let mut bus = Bus::new(load(&rom).unwrap());
        address(&mut bus, 0x2000);
        bus.write(0x2007, 47).unwrap();
        let mut original = bus.clone();
        bus.write(0x8000, 0x17).unwrap();
        assert_eq!(bus.read(0x8000), Ok(7));
        assert_eq!(bus.read(0xffff), Ok(0x87));
        assert_eq!(original.read(0xffff), Ok(0x80));
        address(&mut bus, 0x2400);
        bus.write(0x2007, 63).unwrap();
        for (reg, expected) in [(1, 47), (0x11, 63)] {
            bus.write(0xffff, reg).unwrap();
            address(&mut bus, 0x2c00);
            bus.read(0x2007).unwrap();
            assert_eq!(bus.read(0x2007), Ok(expected));
        }
    }

    #[test]
    fn invalid_board_sizes_are_rejected_before_mapping() {
        for (m, p, c) in [
            (7, 1, 0),
            (7, 2, 1),
            (2, 3, 0),
            (2, 4, 1),
            (3, 2, 3),
            (3, 1, 0),
            (4, 3, 1),
            (1, 3, 1),
            (0, 4, 1),
        ] {
            assert_eq!(load(&image(m, p, c)), Err(Error::UnsupportedBoard));
        }
        let mut extra = image(0, 2, 0);
        extra.push(42);
        assert_eq!(load(&extra), Err(Error::Length));
    }
}

#[test]
fn shared_latch_independent_shift_and_apu_write() {
    let mut bus = Bus::new(crate::load(&crate::diagnostic_image()).unwrap());
    assert_eq!(bus.read(0x4017), Ok(0));
    bus.pad.buttons = 0x69;
    bus.second.get_or_insert_default().buttons = 0x96;
    bus.write(0x4016, 1).unwrap();
    assert_eq!(bus.read(0x4016), Ok(1));
    assert_eq!(bus.read(0x4017), Ok(0));
    bus.write(0x4016, 0).unwrap();
    bus.pad.buttons = 0;
    bus.second.as_mut().unwrap().buttons = 0;
    bus.write(0x4017, 0x80).unwrap();
    for (port, expected) in [(0x4017, 0x96u8), (0x4016, 0x69)] {
        for bit in 0..8 {
            assert_eq!(bus.read(port), Ok((expected >> bit) & 1));
        }
        assert_eq!(bus.read(port), Ok(1));
    }
}
