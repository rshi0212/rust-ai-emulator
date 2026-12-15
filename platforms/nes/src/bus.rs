//! CPU transactions may have side effects. Observation never goes through read().

use crate::{controller::Pad, ppu::Clock, Error, Nrom};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bus {
    pub cart: Nrom,
    pub ram: [u8; 2048],
    pub pad: Pad,
    pub clock: Clock,
}

impl Bus {
    pub fn read(&mut self, addr: u16) -> Result<u8, Error> {
        match addr {
            0..=0x1fff => Ok(self.ram[usize::from(addr & 0x7ff)]),
            0x2000..=0x3fff if addr & 7 == 2 => Ok(self.clock.status()),
            0x4016 => Ok(self.pad.read()),
            0x8000..=0xffff => Ok(self.cart.byte(addr)),
            _ => Err(Error::Read(addr)),
        }
    }

    pub fn write(&mut self, addr: u16, value: u8) -> Result<(), Error> {
        match addr {
            0..=0x1fff => self.ram[usize::from(addr & 0x7ff)] = value,
            0x4016 => self.pad.write(value),
            _ => return Err(Error::Write(addr)),
        }
        Ok(())
    }
}
