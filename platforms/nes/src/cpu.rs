//! Small 2A03 instruction subset. Unknown instructions stop execution at their PC.

use crate::{bus::Bus, Error};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cpu {
    pub pc: u16,
    pub a: u8,
    pub x: u8,
    // The supported instructions only consume the N and Z flags.
    pub nz: u8,
}

impl Cpu {
    fn fetch(&mut self, bus: &mut Bus) -> Result<u8, Error> {
        let v = bus.read(self.pc)?;
        self.pc = self.pc.wrapping_add(1);
        Ok(v)
    }

    fn word(&mut self, bus: &mut Bus) -> Result<u16, Error> {
        Ok(u16::from_le_bytes([self.fetch(bus)?, self.fetch(bus)?]))
    }

    fn branch(&mut self, bus: &mut Bus, take: bool) -> Result<u8, Error> {
        let offset = self.fetch(bus)? as i8;
        if !take {
            return Ok(2);
        }
        let old = self.pc;
        self.pc = old.wrapping_add_signed(i16::from(offset));
        Ok(3 + u8::from(old >> 8 != self.pc >> 8))
    }

    pub fn step(&mut self, bus: &mut Bus) -> Result<u8, Error> {
        let pc = self.pc;
        let opcode = self.fetch(bus)?;
        let cycles = match opcode {
            0xa9 | 0xa5 | 0xad => {
                let (value, cost) = match opcode {
                    0xa9 => (self.fetch(bus)?, 2),
                    0xa5 => {
                        let addr = self.fetch(bus)?;
                        (bus.read(u16::from(addr))?, 3)
                    }
                    _ => {
                        let addr = self.word(bus)?;
                        (bus.read(addr)?, 4)
                    }
                };
                self.a = value;
                self.nz = value;
                cost
            }
            0xa2 => {
                self.x = self.fetch(bus)?;
                self.nz = self.x;
                2
            }
            0x85 => {
                let addr = self.fetch(bus)?;
                bus.write(u16::from(addr), self.a)?;
                3
            }
            0x8d => {
                let addr = self.word(bus)?;
                bus.write(addr, self.a)?;
                4
            }
            0x29 => {
                let mask = self.fetch(bus)?;
                self.a &= mask;
                self.nz = self.a;
                2
            }
            0xe6 | 0xc6 => {
                let addr = u16::from(self.fetch(bus)?);
                let delta = if opcode == 0xe6 { 1 } else { 255 };
                self.nz = bus.read(addr)?.wrapping_add(delta);
                bus.write(addr, self.nz)?;
                5
            }
            0xca => {
                self.x = self.x.wrapping_sub(1);
                self.nz = self.x;
                2
            }
            0x10 => self.branch(bus, self.nz & 0x80 == 0)?,
            0x30 => self.branch(bus, self.nz & 0x80 != 0)?,
            0xf0 => self.branch(bus, self.nz == 0)?,
            0xd0 => self.branch(bus, self.nz != 0)?,
            0x4c => {
                self.pc = self.word(bus)?;
                3
            }
            0xea => 2,
            _ => return Err(Error::Opcode { pc, opcode }),
        };
        Ok(cycles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostic_image, load};

    #[test]
    fn branches_charge_for_taken_and_page_crossing() {
        let mut image = diagnostic_image();
        image[16 + 0xfe..16 + 0x100].copy_from_slice(&[0xd0, 0xfe]);
        let mut bus = Bus {
            cart: load(&image).unwrap(),
            ram: [0; 2048],
            pad: Default::default(),
            clock: Default::default(),
        };
        let mut cpu = Cpu {
            pc: 0x80fe,
            a: 0,
            x: 0,
            nz: 1,
        };
        assert_eq!(cpu.step(&mut bus), Ok(4));
        assert_eq!(cpu.pc, 0x80fe);
        cpu.nz = 0;
        assert_eq!(cpu.step(&mut bus), Ok(2));
        assert_eq!(cpu.pc, 0x8100);
        cpu.pc = 0x8003;
        assert_eq!(cpu.step(&mut bus), Ok(3));
        assert_eq!(cpu.pc, 0x8000);
    }
}
