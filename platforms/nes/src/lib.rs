//! Original, deliberately small NTSC NROM execution core.
//! Only the instruction and I/O subset documented in docs/first-round.md is supported.

pub mod bus;
pub mod controller;
pub mod cpu;
pub mod ines;
pub mod machine;
pub mod nrom;
pub mod ppu;
pub mod apu {}

pub use ines::load;
pub use machine::Nes;
pub use nrom::Nrom;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Header,
    UnsupportedBoard,
    Length,
    ResetVector(u16),
    Opcode { pc: u16, opcode: u8 },
    Read(u16),
    Write(u16),
}

/// Original controller diagnostic. The program itself polls vblank, strobes
/// controller 1, reads its eight serial bits, and maintains two RAM counters.
pub fn diagnostic_image() -> Vec<u8> {
    let mut image = vec![0; 16 + 16384 + 8192];
    image[..6].copy_from_slice(b"NES\x1a\x01\x01");
    let code = [
        0xad, 0x02, 0x20, // $8000 LDA $2002
        0x10, 0xfb, // BPL $8000
        0xa9, 0x01, 0x8d, 0x16, 0x40, // latch on
        0xa9, 0x00, 0x8d, 0x16, 0x40, // latch off
        0xa2, 0x08, // LDX #8
        0xad, 0x16, 0x40, // $8011 LDA $4016
        0xca, 0xd0, 0xfa, // DEX / BNE $8011
        0x29, 0x01, 0xf0, 0x02, // AND #1 / BEQ $801d
        0xe6, 0x42, // INC $42
        0xe6, 0x21, // INC $21
        0x4c, 0x00, 0x80, // JMP $8000
    ];
    image[16..16 + code.len()].copy_from_slice(&code);
    image[16 + 0x3ffc..16 + 0x3ffe].copy_from_slice(&0x8000u16.to_le_bytes());
    image
}
