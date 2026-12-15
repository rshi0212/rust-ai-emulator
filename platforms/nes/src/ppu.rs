//! NTSC registers and frame-boundary renderer. No raster splits or sprite hit timing.

use crate::Cartridge;
pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 240;

const FRAME: u32 = 341 * 262;
const START: u32 = 341 * 241 + 1;
const END: u32 = 341 * 261 + 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ppu {
    dot: u32,
    odd: bool,
    vblank: bool,
    nmi: bool,
    ctrl: u8,
    mask: u8,
    address: u16,
    high: u8,
    second: bool,
    buffer: u8,
    scroll: [u8; 2],
    nametable: [u8; 2048],
    palette: [u8; 32],
    oam_addr: u8,
    oam: [u8; 256],
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            dot: 0,
            odd: false,
            vblank: false,
            nmi: false,
            ctrl: 0,
            mask: 0,
            address: 0,
            high: 0,
            second: false,
            buffer: 0,
            scroll: [0; 2],
            nametable: [0; 2048],
            palette: [0; 32],
            oam_addr: 0,
            oam: [255; 256],
        }
    }

    pub fn take_nmi(&mut self) -> bool {
        std::mem::take(&mut self.nmi)
    }

    pub fn advance(&mut self, cycles: u16, cart: &mut Cartridge) -> bool {
        if cart.mapper() == crate::Mapper::Mmc3 && self.mask & 0x18 != 0 {
            let edge = match self.ctrl & 0x38 {
                8 => 260,
                16 => 324,
                _ => return self.tick(cycles),
            };
            let end = self.dot + u32::from(cycles) * 3;
            for line in self.dot / 341..=end / 341 {
                let at = line * 341 + edge;
                if (line < 240 || line == 261) && self.dot < at && at <= end {
                    cart.scanline();
                }
            }
        }
        self.tick(cycles)
    }

    pub fn tick(&mut self, cycles: u16) -> bool {
        let previous = self.dot;
        self.dot += u32::from(cycles) * 3;
        if previous < START && self.dot >= START {
            self.vblank = true;
            self.nmi |= self.ctrl & 0x80 != 0;
        }
        if previous < END && self.dot >= END {
            self.vblank = false;
        }
        let length = FRAME - u32::from(self.odd && self.mask & 0x18 != 0);
        if self.dot >= length {
            self.dot -= length;
            self.odd = !self.odd;
            return true;
        }
        false
    }

    fn nt(cart: &Cartridge, addr: usize) -> usize {
        use crate::mapper::Mirror;
        let page = match cart.mirroring() {
            Mirror::Lower => 0,
            Mirror::Upper => 1,
            Mirror::Vertical => addr >> 10,
            Mirror::Horizontal => addr >> 11,
        };
        ((page & 1) << 10) | (addr & 0x3ff)
    }

    fn pal(addr: usize) -> usize {
        if addr & 3 == 0 {
            addr & 0x0f
        } else {
            addr & 0x1f
        }
    }

    fn at(&self, cart: &Cartridge, addr: usize) -> u8 {
        match addr {
            0..=0x1fff => cart.chr()[addr],
            0x2000..=0x3eff => self.nametable[Self::nt(cart, addr)],
            _ => self.palette[Self::pal(addr)],
        }
    }

    fn increment(&mut self) -> usize {
        let old = self.address;
        self.address = (old + if self.ctrl & 4 != 0 { 32 } else { 1 }) & 0x3fff;
        old as usize
    }

    pub fn read(&mut self, reg: u16, cart: &Cartridge) -> u8 {
        match reg {
            2 => {
                self.second = false;
                u8::from(std::mem::take(&mut self.vblank)) << 7
            }
            4 => self.oam[self.oam_addr as usize],
            7 => {
                let addr = self.increment();
                if addr >= 0x3f00 {
                    self.buffer = self.at(cart, addr - 0x1000);
                    self.at(cart, addr)
                } else {
                    let value = self.at(cart, addr);
                    std::mem::replace(&mut self.buffer, value)
                }
            }
            _ => 0,
        }
    }

    pub fn write(&mut self, reg: u16, value: u8, cart: &mut Cartridge) {
        match reg {
            0 => {
                self.nmi |= self.vblank && self.ctrl & 0x80 == 0 && value & 0x80 != 0;
                self.ctrl = value;
            }
            1 => self.mask = value,
            3 => self.oam_addr = value,
            4 => {
                self.oam[self.oam_addr as usize] = value;
                self.oam_addr = self.oam_addr.wrapping_add(1);
            }
            5 => {
                self.scroll[self.second as usize] = value;
                self.second = !self.second;
            }
            6 => {
                if self.second {
                    self.address = u16::from_be_bytes([self.high, value]);
                } else {
                    self.high = value & 0x3f;
                }
                self.second = !self.second;
            }
            7 => {
                let addr = self.increment();
                match addr {
                    0..=0x1fff => cart.write_chr(addr, value),
                    0x2000..=0x3eff => self.nametable[Self::nt(cart, addr)] = value,
                    _ => self.palette[Self::pal(addr)] = value & 63,
                }
            }
            _ => {}
        }
    }

    fn pattern(cart: &Cartridge, tile: usize, x: usize, y: usize) -> usize {
        let base = tile * 16 + (y & 7);
        let shift = 7 - (x & 7);
        let lo = (cart.chr()[base] >> shift) & 1;
        let hi = (cart.chr()[base + 8] >> shift) & 1;
        usize::from(lo | (hi << 1))
    }

    fn background(&self, cart: &Cartridge, x: usize, y: usize) -> usize {
        if self.mask & 8 == 0 || (x < 8 && self.mask & 2 == 0) {
            return 0;
        }
        let sx = x + self.scroll[0] as usize;
        let sy = y + self.scroll[1] as usize;
        let page = (self.ctrl as usize & 3) ^ ((sx / WIDTH) & 1) ^ (((sy / HEIGHT) & 1) << 1);
        let base = Self::nt(cart, 0x2000 + page * 1024);
        let col = (sx % WIDTH) / 8;
        let row = (sy % HEIGHT) / 8;
        let tile =
            self.nametable[base + row * 32 + col] as usize + ((self.ctrl as usize & 16) << 4);
        let dot = Self::pattern(cart, tile, sx, sy);
        if dot == 0 {
            return 0;
        }
        let attr = self.nametable[base + 960 + (row / 4) * 8 + col / 4] as usize;
        let shift = (row & 2) * 2 + (col & 2);
        ((attr >> shift) & 3) * 4 + dot
    }

    /// A read-only snapshot, one six-bit palette index per pixel.
    pub fn render(&self, cart: &Cartridge) -> Vec<u8> {
        let mut pixels = vec![0; WIDTH * HEIGHT];
        let height = if self.ctrl & 32 != 0 { 16 } else { 8 };
        let filter = if self.mask & 1 != 0 { 0x30 } else { 0x3f };
        for (y, line) in pixels.chunks_exact_mut(WIDTH).enumerate() {
            let mut occupied = [false; WIDTH];
            for (x, slot) in line.iter_mut().enumerate() {
                *slot = self.background(cart, x, y) as u8;
            }
            if self.mask & 16 != 0 {
                let mut count = 0;
                for obj in self.oam.chunks_exact(4) {
                    let top = obj[0] as usize + 1;
                    if y < top || y >= top + height {
                        continue;
                    }
                    count += 1;
                    if count > 8 {
                        break;
                    }
                    let attr = obj[2];
                    let mut row = y - top;
                    if attr & 128 != 0 {
                        row = height - 1 - row;
                    }
                    let tile = obj[1] as usize;
                    let tile = if height == 16 {
                        (tile & 1) * 256 + (tile & 254) + row / 8
                    } else {
                        tile + ((self.ctrl as usize & 8) << 5)
                    };
                    for offset in 0..8 {
                        let x = obj[3] as usize + offset;
                        if x >= WIDTH || occupied[x] || (x < 8 && self.mask & 4 == 0) {
                            continue;
                        }
                        let col = if attr & 64 == 0 { offset } else { 7 - offset };
                        let dot = Self::pattern(cart, tile, col, row);
                        if dot == 0 {
                            continue;
                        }
                        occupied[x] = true;
                        if attr & 32 == 0 || line[x] == 0 {
                            line[x] = 16 + (attr & 3) * 4 + dot as u8;
                        }
                    }
                }
            }
            for pixel in line {
                *pixel = self.palette[*pixel as usize] & filter;
            }
        }
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostic_image, load};

    #[test]
    fn status_and_nmi_have_distinct_lifetimes() {
        let mut cart = load(&diagnostic_image()).unwrap();
        let mut p = Ppu::new();
        p.dot = START - 1;
        p.write(0, 128, &mut cart);
        assert!(!p.tick(2));
        assert!(p.take_nmi());
        assert!(!p.take_nmi());
        assert_eq!(p.read(2, &cart), 128);
        assert_eq!(p.read(2, &cart), 0);
        p.dot = FRAME - 2;
        assert!(p.tick(2));
        assert_eq!(p.dot, 4);
    }

    #[test]
    fn addressing_palette_alias_and_buffered_reads() {
        let mut rom = diagnostic_image();
        for vertical in [false, true] {
            rom[6] = u8::from(vertical);
            let mut cart = load(&rom).unwrap();
            let mut p = Ppu::new();
            let address = |p: &mut Ppu, cart: &mut Cartridge, a: u16| {
                p.write(6, (a >> 8) as u8, cart);
                p.write(6, a as u8, cart);
            };
            address(&mut p, &mut cart, 0x2000);
            p.write(7, 99, &mut cart);
            address(&mut p, &mut cart, if vertical { 0x2800 } else { 0x2400 });
            assert_eq!(p.read(7, &cart), 0);
            assert_eq!(p.read(7, &cart), 99);
            address(&mut p, &mut cart, 0x3f10);
            p.write(7, 0xff, &mut cart);
            address(&mut p, &mut cart, 0x3f00);
            assert_eq!(p.read(7, &cart), 63);
            p.write(0, 4, &mut cart);
            address(&mut p, &mut cart, 0x2400);
            p.write(7, 5, &mut cart);
            assert_eq!(p.address, 0x2420);
        }
    }

    #[test]
    fn transparent_flipped_and_behind_background_sprites() {
        let mut rom = diagnostic_image();
        let chr = 16 + 16384;
        rom[chr..chr + 48].fill(0);
        rom[chr + 16..chr + 24].fill(255);
        rom[chr + 32] = 0x80;
        let cart = load(&rom).unwrap();
        let mut p = Ppu::new();
        p.mask = 0x1e;
        p.palette[1] = 4;
        p.palette[17] = 33;
        p.nametable[1] = 1;
        p.oam[..4].copy_from_slice(&[0, 2, 0, 8]);
        let frame = p.render(&cart);
        assert_eq!(&frame[WIDTH + 8..WIDTH + 10], &[33, 4]);
        p.oam[2] = 64;
        assert_eq!(p.render(&cart)[WIDTH + 15], 33);
        p.oam[2] = 32;
        assert_eq!(p.render(&cart)[WIDTH + 8], 4);
    }
}
