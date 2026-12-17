//! NTSC registers and frame-boundary renderer. Approximate sprite zero timing at instruction boundaries.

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
    hit: bool,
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
            hit: false,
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
        if !self.hit && self.mask & 0x18 == 0x18 {
            self.check_sprite_zero(cart, self.dot + u32::from(cycles) * 3);
        }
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
            self.hit = false;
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
                (u8::from(std::mem::take(&mut self.vblank)) << 7) | (u8::from(self.hit) << 6)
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

    fn sprite_tile(&self, obj: &[u8], height: usize, mut row: usize) -> (usize, usize) {
        if obj[2] & 128 != 0 {
            row = height - 1 - row;
        }
        let tile = obj[1] as usize;
        let tile = if height == 16 {
            (tile & 1) * 256 + (tile & 254) + row / 8
        } else {
            tile + ((self.ctrl as usize & 8) << 5)
        };
        (tile, row)
    }

    // Check only the portion of sprite zero swept by this instruction or DMA.
    // A visible dot is x + 1. Priority and palette colour are immaterial.
    fn check_sprite_zero(&mut self, cart: &Cartridge, end: u32) {
        let obj = &self.oam[..4];
        let top = u32::from(obj[0]) + 1;
        let height = if self.ctrl & 32 != 0 { 16 } else { 8 };
        let end_line = (top + height).min(240);
        if end < top * 341 || self.dot >= end_line * 341 {
            return;
        }
        let left = u32::from(obj[3]);
        for line in top.max(self.dot / 341)..end_line.min(end / 341 + 1) {
            let start = line * 341 + 1;
            let first = left.max((self.dot + 1).saturating_sub(start));
            let limit = (left + 8).min(255).min((end + 1).saturating_sub(start));
            if first >= limit {
                continue;
            }
            let (tile, row) = self.sprite_tile(obj, height as usize, (line - top) as usize);
            for x in first..limit {
                if x < 8 && self.mask & 6 != 6 {
                    continue;
                }
                let offset = (x - left) as usize;
                let col = if obj[2] & 64 == 0 { offset } else { 7 - offset };
                if Self::pattern(cart, tile, col, row) != 0
                    && self.background(cart, x as usize, line as usize) != 0
                {
                    self.hit = true;
                    return;
                }
            }
        }
    }

    /// A read-only snapshot, one six-bit palette index per pixel.
    pub fn render(&self, cart: &Cartridge) -> Vec<u8> {
        let mut pixels = vec![0; WIDTH * HEIGHT];
        for (y, line) in pixels.chunks_exact_mut(WIDTH).enumerate() {
            self.render_line(cart, y, line);
        }
        pixels
    }

    /// Approximate the visible registers once per row. The CPU instruction
    /// (possibly including DMA) may span several lines, or the frame end.
    pub(crate) fn capture(
        &self,
        cart: &Cartridge,
        cycles: u16,
        next: &mut usize,
        pixels: &mut [u8],
    ) {
        let end = self.dot + u32::from(cycles) * 3;
        while *next < HEIGHT && (*next as u32 * 341 + 1) <= end {
            let i = *next * WIDTH;
            self.render_line(cart, *next, &mut pixels[i..i + WIDTH]);
            *next += 1;
        }
    }

    fn render_line(&self, cart: &Cartridge, y: usize, line: &mut [u8]) {
        let height = if self.ctrl & 32 != 0 { 16 } else { 8 };
        let filter = if self.mask & 1 != 0 { 0x30 } else { 0x3f };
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
                let (tile, row) = self.sprite_tile(obj, height, y - top);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diagnostic_image, load};

    #[test]
    fn captured_rows_retain_scroll_at_their_own_start() {
        let mut rom = diagnostic_image();
        // Tile 0 is blank, tile 1 is solid colour 1.
        rom[16 + 16384..].fill(0);
        rom[16 + 16384 + 16..16 + 16384 + 24].fill(255);
        let mut cart = load(&rom).unwrap();
        let mut p = Ppu::new();
        p.mask = 10;
        p.nametable[1] = 1;
        p.palette[1] = 42;
        let mut pixels = vec![99; WIDTH * HEIGHT];
        let mut next = 0;
        p.capture(&cart, 1, &mut next, &mut pixels);
        assert_eq!(next, 1);
        p.tick(1);
        p.write(5, 8, &mut cart);
        p.write(5, 0, &mut cart);
        p.capture(&cart, 513, &mut next, &mut pixels);
        assert_eq!(next, 5);
        assert_eq!(
            &pixels[..16],
            &[0, 0, 0, 0, 0, 0, 0, 0, 42, 42, 42, 42, 42, 42, 42, 42]
        );
        for y in 1..5 {
            assert_eq!(&pixels[y * WIDTH..y * WIDTH + 8], &[42; 8]);
        }
        assert_eq!(pixels[5 * WIDTH], 99);
        p.dot = FRAME - 3;
        next = HEIGHT;
        p.capture(&cart, 5, &mut next, &mut pixels);
        assert_eq!(next, HEIGHT);
        assert_eq!(pixels[0], 0);
    }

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

    fn collision_fixture(x: u8, attr: u8) -> (Ppu, Cartridge) {
        let mut rom = diagnostic_image();
        let chr = 16 + 16384;
        rom[chr..chr + 48].fill(0);
        rom[chr + 16..chr + 24].fill(255);
        rom[chr + 32] = 0x80;
        let mut p = Ppu::new();
        p.mask = 0x1e;
        p.nametable.fill(1);
        p.oam[..4].copy_from_slice(&[0, 2, attr, x]);
        (p, load(&rom).unwrap())
    }

    #[test]
    fn sprite_zero_is_sticky_until_prerender() {
        let (mut p, mut cart) = collision_fixture(9, 32);
        p.advance(116, &mut cart);
        assert_eq!(p.read(2, &cart), 0);
        p.advance(1, &mut cart);
        assert_eq!(p.read(2, &cart), 0x40);
        p.vblank = true;
        assert_eq!(p.read(2, &cart), 0xc0);
        assert_eq!(p.read(2, &cart), 0x40);
        p.dot = END - 2;
        p.advance(1, &mut cart);
        assert_eq!(p.read(2, &cart), 0);
    }

    #[test]
    fn collision_respects_masks_transparency_and_last_column() {
        for (x, mask, expected) in [
            (0, 0x1e, true),
            (0, 0x1a, false),
            (0, 0x1c, false),
            (8, 0x18, true),
            (8, 8, false),
            (8, 16, false),
            (254, 0x1e, true),
            (255, 0x1e, false),
        ] {
            let (mut p, mut cart) = collision_fixture(x, 0);
            p.mask = mask;
            p.advance(514, &mut cart);
            assert_eq!(p.hit, expected);
        }
        let (mut p, mut cart) = collision_fixture(8, 0);
        p.nametable.fill(0);
        p.advance(514, &mut cart);
        assert!(!p.hit);
    }

    #[test]
    fn flipped_tall_sprite_hits_only_its_last_row() {
        let (mut p, mut cart) = collision_fixture(8, 0xc0);
        p.ctrl = 32;
        p.dot = 16 * 341;
        p.advance(5, &mut cart);
        assert!(!p.hit);
        p.advance(1, &mut cart);
        assert!(p.hit);
    }
}
