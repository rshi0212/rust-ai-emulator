//! One NTSC instance, with all mutable state private to the instance.

use crate::{bus::Bus, cpu::Cpu, Error, Nrom};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nes {
    cpu: Cpu,
    bus: Bus,
}

impl Nes {
    pub fn cold(cart: Nrom) -> Self {
        Self {
            cpu: Cpu {
                pc: cart.reset(),
                a: 0,
                x: 0,
                nz: 0,
            },
            bus: Bus {
                cart,
                ram: [0; 2048],
                pad: Default::default(),
                clock: Default::default(),
            },
        }
    }

    pub fn ram(&self) -> &[u8; 2048] {
        &self.bus.ram
    }

    pub fn frame(&mut self, buttons: u8) -> Result<(), Error> {
        self.bus.pad.buttons = buttons;
        loop {
            let cycles = self.cpu.step(&mut self.bus)?;
            if self.bus.clock.tick(cycles) {
                return Ok(());
            }
        }
    }
}
