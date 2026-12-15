//! Discrete board profiles. Bank selection belongs to one machine. A snapshot
//! may share ROM and unchanged CHR RAM, but never a mutable bank register.
use crate::Error;
use std::sync::Arc;

const PRG: usize = 16 * 1024;
const CHR: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapper {
    Nrom,
    Uxrom,
    Cnrom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cartridge {
    prg: Arc<[u8]>,
    chr: Arc<[u8]>,
    writable: bool,
    vertical: bool,
    board: Mapper,
    bank: usize,
}

impl Cartridge {
    pub(crate) fn new(board: Mapper, prg: &[u8], chr: &[u8], vertical: bool) -> Self {
        Self {
            prg: Arc::from(prg),
            chr: if chr.is_empty() {
                vec![0; CHR].into()
            } else {
                Arc::from(chr)
            },
            writable: chr.is_empty(),
            vertical,
            board,
            bank: 0,
        }
    }

    pub fn mapper(&self) -> Mapper {
        self.board
    }

    pub fn prg_size(&self) -> usize {
        self.prg.len()
    }

    pub fn chr_ram(&self) -> bool {
        self.writable
    }

    /// The current 8 KiB PPU window, including any CHR RAM writes.
    pub fn chr(&self) -> &[u8] {
        let start = if self.board == Mapper::Cnrom {
            self.bank * CHR
        } else {
            0
        };
        &self.chr[start..start + CHR]
    }

    pub fn vertical_mirroring(&self) -> bool {
        self.vertical
    }

    pub(crate) fn byte(&self, addr: u16) -> u8 {
        let i = usize::from(addr - 0x8000);
        let physical = match self.board {
            Mapper::Uxrom if i < PRG => self.bank * PRG + i,
            Mapper::Uxrom => self.prg.len() - PRG + (i - PRG),
            Mapper::Nrom | Mapper::Cnrom => i % self.prg.len(),
        };
        self.prg[physical]
    }

    pub(crate) fn select(&mut self, addr: u16, value: u8) -> Result<(), Error> {
        let count = match self.board {
            Mapper::Nrom => return Err(Error::Write(addr)),
            Mapper::Uxrom => self.prg.len() / PRG,
            Mapper::Cnrom => self.chr.len() / CHR,
        };
        // Explicit AND-conflict profile. Read the currently mapped ROM byte
        // *before* changing the register. The loader only accepts powers of two.
        self.bank = usize::from(value & self.byte(addr)) & (count - 1);
        Ok(())
    }

    pub(crate) fn write_chr(&mut self, index: usize, value: u8) {
        if self.writable {
            Arc::make_mut(&mut self.chr)[index] = value;
        }
    }

    pub(crate) fn reset(&self) -> u16 {
        u16::from_le_bytes([self.byte(0xfffc), self.byte(0xfffd)])
    }
}
