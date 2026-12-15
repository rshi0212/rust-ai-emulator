//! Source compatibility with the original single-board API.
//! Use Cartridge::mapper() when a caller needs to identify the loaded board.
pub type Nrom = crate::mapper::Cartridge;
