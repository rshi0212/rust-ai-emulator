//! A deliberately strict NTSC iNES subset. Never guess a board on invalid input.
use crate::{Cartridge, Error, Mapper};

pub const MAX_BYTES: usize = 16 + 32 * 16384 + 32 * 8192;

pub fn load(bytes: &[u8]) -> Result<Cartridge, Error> {
    let header = bytes.get(..16).ok_or(Error::Header)?;
    if &header[..4] != b"NES\x1a" {
        return Err(Error::Header);
    }
    if header[6] & 0x0e != 0 || header[7..].iter().any(|&b| b != 0) {
        return Err(Error::UnsupportedBoard);
    }
    let board = match (header[6] >> 4, header[4], header[5]) {
        (7, 2 | 4 | 8 | 16, 0) => Mapper::Axrom,
        (0, 1 | 2, 0 | 1) => Mapper::Nrom,
        (1, 2 | 4 | 8 | 16, 0 | 1 | 2 | 4 | 8 | 16) => Mapper::Mmc1,
        (4, 2 | 4 | 8 | 16 | 32, 0 | 1 | 2 | 4 | 8 | 16 | 32) => Mapper::Mmc3,
        (2, 2 | 4 | 8 | 16, 0) => Mapper::Uxrom,
        (3, 1 | 2, 1 | 2 | 4) => Mapper::Cnrom,
        _ => return Err(Error::UnsupportedBoard),
    };
    let end = 16 + usize::from(header[4]) * 16384;
    if bytes.len() != end + usize::from(header[5]) * 8192 {
        return Err(Error::Length);
    }
    let cart = Cartridge::new(board, &bytes[16..end], &bytes[end..], header[6] & 1 != 0);
    if cart.reset() < 0x8000 {
        return Err(Error::ResetVector(cart.reset()));
    }
    Ok(cart)
}
