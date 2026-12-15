//! The accepted iNES subset is explicit. No silent fallback to mapper zero.

use crate::{Error, Nrom};
use std::sync::Arc;

pub const MAX_BYTES: usize = 16 + 32768 + 8192;

pub fn load(bytes: &[u8]) -> Result<Nrom, Error> {
    let header = bytes.get(..16).ok_or(Error::Header)?;
    if &header[..4] != b"NES\x1a" {
        return Err(Error::Header);
    }
    if !matches!(header[4], 1 | 2)
        || header[5] != 1
        || header[6] & !1 != 0
        || header[7..].iter().any(|&b| b != 0)
    {
        return Err(Error::UnsupportedBoard);
    }
    let end = 16 + usize::from(header[4]) * 16384;
    if bytes.len() != end + 8192 {
        return Err(Error::Length);
    }
    let cart = Nrom {
        prg: Arc::from(&bytes[16..end]),
        chr: Arc::from(&bytes[end..]),
        vertical: header[6] & 1 != 0,
    };
    if cart.reset() < 0x8000 {
        return Err(Error::ResetVector(cart.reset()));
    }
    Ok(cart)
}
