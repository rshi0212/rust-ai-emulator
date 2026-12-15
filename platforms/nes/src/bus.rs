//! CPU transactions, PPU register mirrors and OAM DMA.
use crate::{controller::Pad, ppu::Ppu, Error, Nrom};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bus {
    pub cart: Nrom,
    pub ram: [u8; 2048],
    pub pad: Pad,
    pub ppu: Ppu,
    pub dma: bool,
}

impl Bus {
    pub fn new(cart: Nrom) -> Self {
        Self {
            cart,
            ram: [0; 2048],
            pad: Pad::default(),
            ppu: Ppu::new(),
            dma: false,
        }
    }

    pub fn read(&mut self, addr: u16) -> Result<u8, Error> {
        match addr {
            0..=0x1fff => Ok(self.ram[usize::from(addr & 0x7ff)]),
            0x2000..=0x3fff => Ok(self.ppu.read(addr & 7, &self.cart)),
            0x4016 => Ok(self.pad.read()),
            0x4015 | 0x4017 => Ok(0),
            0x8000..=0xffff => Ok(self.cart.byte(addr)),
            _ => Err(Error::Read(addr)),
        }
    }

    pub fn write(&mut self, addr: u16, value: u8) -> Result<(), Error> {
        match addr {
            0..=0x1fff => self.ram[usize::from(addr & 0x7ff)] = value,
            0x2000..=0x3fff => self.ppu.write(addr & 7, value, &self.cart),
            0x4014 => {
                for i in 0..256 {
                    let byte = self.read((u16::from(value) << 8) | i)?;
                    self.ppu.write(4, byte, &self.cart);
                }
                self.dma = true;
            }
            0x4016 => self.pad.write(value),
            0x4000..=0x4013 | 0x4015 | 0x4017 => {} // APU is not implemented.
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
