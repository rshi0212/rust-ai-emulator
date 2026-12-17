//! A deliberately strict NTSC iNES subset. Never guess a board on invalid input.
use crate::{Cartridge, Error, Mapper};

pub const MAX_BYTES: usize = 16 + 32 * 16384 + 32 * 8192;

pub fn load(bytes: &[u8]) -> Result<Cartridge, Error> {
    parse(bytes, false)
}

/// Like [`load`], also accepting two battery layouts for isolated trials.
/// Each load starts with zeroed 8 KiB PRG RAM. No save is read or written.
/// NROM assumes legacy iNES byte 8 = 0 or 1. MMC1 requires NES 2.0,
/// submapper 0, exactly 8 KiB PRG NVRAM, CHR ROM and NTSC timing.
pub fn load_volatile(bytes: &[u8]) -> Result<Cartridge, Error> {
    parse(bytes, true)
}

fn parse(bytes: &[u8], volatile: bool) -> Result<Cartridge, Error> {
    let header = bytes.get(..16).ok_or(Error::Header)?;
    if &header[..4] != b"NES\x1a" {
        return Err(Error::Header);
    }
    let battery = volatile
        && match (header[6] & !1, &header[7..]) {
            (0x02, [0, 0 | 1, 0, 0, 0, 0, 0, 0, 0]) => true,
            (0x12, [8, 0, 0, 0x70, 0, 0, 0, 0, 0]) => header[5] != 0,
            _ => false,
        };
    if !battery && (header[6] & 0x0e != 0 || header[7..].iter().any(|&b| b != 0)) {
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
    let mut cart = Cartridge::new(board, &bytes[16..end], &bytes[end..], header[6] & 1 != 0);
    if battery && board == Mapper::Nrom {
        cart.enable_nrom_ram();
    }
    if cart.reset() < 0x8000 {
        return Err(Error::ResetVector(cart.reset()));
    }
    Ok(cart)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(mmc1: bool) -> Vec<u8> {
        let mut image = crate::diagnostic_image();
        if mmc1 {
            image.splice(16..16, vec![0; 16384]);
            image[4..11].copy_from_slice(&[2, 1, 0x13, 8, 0, 0, 0x70]);
        } else {
            image[6] = 3;
        }
        image
    }

    #[test]
    fn volatile_ram_is_opt_in_and_private_after_fork() {
        for mmc1 in [false, true] {
            let bytes = image(mmc1);
            assert_eq!(load(&bytes), Err(Error::UnsupportedBoard));
            let mut cart = load_volatile(&bytes).unwrap();
            cart.write_ram(0x6000, 5).unwrap();
            cart.write_ram(0x7fff, 9).unwrap();
            let snapshot = cart.clone();
            cart.write_ram(0x6000, 8).unwrap();
            assert_eq!(snapshot.read_ram(0x6000), Ok(5));
            assert_eq!(cart.read_ram(0x6000), Ok(8));
            assert_eq!(cart.read_ram(0x7fff), Ok(9));
            assert_eq!(load_volatile(&bytes).unwrap().read_ram(0x6000), Ok(0));
        }
        let bytes = crate::diagnostic_image();
        let mut plain = load_volatile(&bytes).unwrap();
        assert_eq!(plain, load(&bytes).unwrap());
        assert_eq!(plain.write_ram(0x6000, 0), Err(Error::Write(0x6000)));
        assert_eq!(plain.read_ram(0x6000), Err(Error::Read(0x6000)));
    }

    #[test]
    fn volatile_loader_still_rejects_ambiguous_boards_and_bad_sizes() {
        for mmc1 in [false, true] {
            for (i, bit) in [
                (6, 4),
                (6, 8),
                (7, 1),
                (8, 2),
                (9, 1),
                (10, 1),
                (11, 7),
                (12, 1),
                (15, 1),
            ] {
                let mut bytes = image(mmc1);
                bytes[i] |= bit;
                assert_eq!(load_volatile(&bytes), Err(Error::UnsupportedBoard));
            }
            let mut bytes = image(mmc1);
            bytes.pop();
            assert_eq!(load_volatile(&bytes), Err(Error::Length));
        }
        let mut bytes = image(true);
        bytes[10] = 0x90;
        assert_eq!(load_volatile(&bytes), Err(Error::UnsupportedBoard));
        bytes[10] = 0x70;
        bytes[5] = 0;
        assert_eq!(load_volatile(&bytes), Err(Error::UnsupportedBoard));
        let mut bytes = image(false);
        bytes[8] = 1;
        assert!(load_volatile(&bytes).is_ok());
    }
}
