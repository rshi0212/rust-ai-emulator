//! Original instruction-level NTSC core. See docs/seventh-round.md for limits.

pub mod apu;
pub mod bus;
pub mod controller;
pub mod cpu;
mod diagnostic;
mod echo;
pub mod field;
pub mod ines;
mod lab;
pub mod machine;
pub mod mapper;
pub mod nrom;
pub mod ppu;
mod quest;
pub use echo::echo_image;
pub use lab::lab_image;
pub use quest::quest_image;

pub use ines::load;
pub use machine::Nes;
pub use mapper::{Cartridge, Mapper};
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
    diagnostic::add_scene(&mut image);
    image
}

/// Generate a public research variant. The CPU program changes its read count,
/// progress operand, drawing operand and clock noise. No host-side movement.
pub fn challenge_image(id: u8) -> Vec<u8> {
    let mut image = diagnostic_image();
    let program = &mut image[16..16 + 16384];
    let offset = 0x80 + 3 * (id >> 3);
    program[16] = 1 + (id.wrapping_mul(5).wrapping_add(3) & 7);
    program[28] = offset;
    program[0x186] = offset;
    // Every other frame changes $35 even when no action is taken. This
    // defeats a single-frame idle baseline. Continue at the sprite routine.
    let noise = [0xa5, 0x21, 0x29, 1, 0xd0, 2, 0xe6, 0x35, 0x4c, 0x80, 0x81];
    program[31..31 + noise.len()].copy_from_slice(&noise);
    image
}
