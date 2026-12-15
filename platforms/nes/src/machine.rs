//! One NTSC instance with all mutable state private to the instance.

use crate::{bus::Bus, cpu::Cpu, Cartridge, Error};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nes {
    cpu: Cpu,
    bus: Bus,
    odd_cycle: bool,
}

impl Nes {
    pub fn cold(cart: Cartridge) -> Self {
        Self {
            cpu: Cpu::new(cart.reset()),
            bus: Bus::new(cart),
            odd_cycle: false,
        }
    }

    pub fn ram(&self) -> &[u8; 2048] {
        &self.bus.ram
    }

    pub fn video(&self) -> Vec<u8> {
        self.bus.ppu.render(&self.bus.cart)
    }

    pub fn audio(&self) -> &[i16] {
        &self.bus.apu.pcm
    }

    pub fn frame(&mut self, buttons: u8) -> Result<(), Error> {
        self.bus.apu.pcm.clear();
        self.bus.pad.buttons = buttons;
        loop {
            let mut cycles = if self.bus.ppu.take_nmi() {
                self.cpu.interrupt(&mut self.bus, 0xfffa, false)?;
                7
            } else if (self.bus.cart.irq() || self.bus.apu.irq) && self.cpu.accepts_irq() {
                self.cpu.interrupt(&mut self.bus, 0xfffe, false)?;
                7
            } else {
                u16::from(self.cpu.step(&mut self.bus)?)
            };
            self.odd_cycle ^= cycles & 1 != 0;
            if std::mem::take(&mut self.bus.dma) {
                let stall = 513 + u16::from(self.odd_cycle);
                cycles += stall;
                self.odd_cycle ^= stall & 1 != 0;
            }
            self.bus.apu.tick(cycles);
            if self.bus.ppu.advance(cycles, &mut self.bus.cart) {
                return Ok(());
            }
        }
    }
}
