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
        self.bus.second = None;
        self.advance(buttons, None)
    }

    /// Advance one frame with both serial controllers connected. Both bytes
    /// use A, B, Select, Start, Up, Down, Left, Right from bit 0 to bit 7.
    /// Use consistently for a two-player run. Calling frame disconnects P2.
    pub fn frame_with_pads(&mut self, first: u8, second: u8) -> Result<(), Error> {
        self.bus.second.get_or_insert_default().buttons = second;
        self.advance(first, None)
    }

    /// Advance exactly as [`Self::frame_with_pads`] and return a 256 × 240
    /// palette-index image sampled at the start of each visible scanline.
    /// Register writes take effect at instruction granularity. Changes within
    /// a line and the PPU's internal scroll reloads are not simulated here.
    pub fn frame_with_scanlines(&mut self, first: u8, second: u8) -> Result<Vec<u8>, Error> {
        self.bus.second.get_or_insert_default().buttons = second;
        let mut pixels = vec![0; crate::ppu::WIDTH * crate::ppu::HEIGHT];
        self.advance(first, Some(&mut pixels))?;
        Ok(pixels)
    }

    fn advance(&mut self, buttons: u8, mut capture: Option<&mut [u8]>) -> Result<(), Error> {
        let mut next = 0;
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
            if let Some(pixels) = capture.as_deref_mut() {
                self.bus.ppu.capture(cart, cycles, &mut next, pixels);
            }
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

#[test]
fn second_controller_survives_forks_and_disconnects_on_single_input() {
    let mut nes = Nes::cold(crate::load(&crate::diagnostic_image()).unwrap());
    nes.frame_with_pads(1, 2).unwrap();
    nes.bus.write(0x4016, 1).unwrap();
    nes.bus.write(0x4016, 0).unwrap();
    assert_eq!(nes.bus.read(0x4017), Ok(0));
    let mut fork = nes.clone();
    fork.frame_with_pads(0, 0).unwrap();
    nes.frame_with_pads(0, 0).unwrap();
    assert_eq!(nes, fork);
    assert_eq!(fork.bus.read(0x4017), nes.bus.read(0x4017));
    nes.frame(0).unwrap();
    assert!(nes.bus.second.is_none());
    assert!(fork.bus.second.is_some());
}

#[test]
fn scanline_capture_and_plain_frames_have_identical_machine_state() {
    let mut n = Nes::cold(crate::load(&crate::diagnostic_image()).unwrap());
    let mut other = n.clone();
    for (first, second) in [(0, 0), (1, 2), (32, 16), (0, 128), (255, 0)] {
        let view = n.frame_with_scanlines(first, second).unwrap();
        other.frame_with_pads(first, second).unwrap();
        assert_eq!(view.len(), 256 * 240);
        assert!(view.iter().all(|p| *p < 64));
        assert_eq!(n, other);
        assert_eq!(n.video(), other.video());
    }
}
