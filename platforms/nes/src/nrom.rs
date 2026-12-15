//! Immutable cartridge shared by cold-start instances.

use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nrom {
    pub(crate) prg: Arc<[u8]>,
    pub(crate) chr: Arc<[u8]>,
    pub(crate) vertical: bool,
}

impl Nrom {
    pub fn prg_size(&self) -> usize {
        self.prg.len()
    }

    pub fn chr(&self) -> &[u8] {
        &self.chr
    }

    pub fn vertical_mirroring(&self) -> bool {
        self.vertical
    }

    pub(crate) fn byte(&self, addr: u16) -> u8 {
        self.prg[usize::from(addr - 0x8000) % self.prg.len()]
    }

    pub(crate) fn reset(&self) -> u16 {
        u16::from_le_bytes([self.byte(0xfffc), self.byte(0xfffd)])
    }
}
