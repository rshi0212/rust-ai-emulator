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
            } else if (self.bus.cart.irq() || self.bus.apu.irq_pending()) && self.cpu.accepts_irq()
            {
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
            let cart = &self.bus.cart;
            cycles += self.bus.apu.advance(cycles, |addr| cart.byte(addr));
            if self.bus.ppu.advance(cycles, &mut self.bus.cart) {
                return Ok(());
            }
        }
    }
}

#[test]
fn cpu_hears_sample_end_irq_and_acknowledges_it() {
    let mut image = crate::diagnostic_image();
    let prg = &mut image[16..16 + 16384];
    let program = [
        0x78, 0xa9, 0x40, 0x8d, 0x17, 0x40, // inhibit frame IRQ
        0xa9, 0x8f, 0x8d, 0x10, 0x40, // sample IRQ, fastest rate
        0xa9, 0x20, 0x8d, 0x12, 0x40, // sample at $c800
        0xa9, 0x10, 0x8d, 0x15, 0x40, // start one byte
        0x58, 0x4c, 0x16, 0x80, // CLI and wait at $8016
    ];
    let handler = [
        0xad, 0x15, 0x40, 0x85, 0x03, 0xa9, 0, 0x8d, 0x15, 0x40, 0xe6, 4, 0x40,
    ];
    prg[..program.len()].copy_from_slice(&program);
    prg[0x100..0x100 + handler.len()].copy_from_slice(&handler);
    prg[0x800] = 0xff;
    prg[0x3ffc..].copy_from_slice(&[0, 0x80, 0, 0x81]);
    let mut nes = Nes::cold(crate::load(&image).unwrap());
    nes.frame(0).unwrap();
    assert_eq!(&nes.ram()[3..5], &[128, 1]);
    assert!(nes.audio().contains(&(16 * 72)));
}
