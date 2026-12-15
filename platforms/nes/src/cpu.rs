//! Ricoh 2A03. All documented NMOS 6502 instructions, binary arithmetic only.
//! Timing is instruction-level; dummy reads and bus conflicts are not modeled.

use crate::{bus::Bus, Error};

const C: u8 = 1;
const Z: u8 = 2;
const I: u8 = 4;
const D: u8 = 8;
const B: u8 = 16;
const U: u8 = 32;
const V: u8 = 64;
const N: u8 = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cpu {
    pc: u16,
    a: u8,
    x: u8,
    y: u8,
    s: u8,
    p: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    Izx,
    Izy,
    Acc,
}

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Ora,
    And,
    Eor,
    Adc,
    Sta,
    Lda,
    Cmp,
    Sbc,
    Ldx,
    Ldy,
    Stx,
    Sty,
    Cpx,
    Cpy,
    Bit,
    Asl,
    Rol,
    Lsr,
    Ror,
    Dec,
    Inc,
}

use Mode::*;
use Op::*;

// For indexed reads the final field enables an extra cycle on a page crossing.
#[rustfmt::skip]
fn decode(code: u8) -> Option<(Op, Mode, u8, bool)> {
    if code & 3 == 1 && code != 0x89 {
        let op = [Ora, And, Eor, Adc, Sta, Lda, Cmp, Sbc][usize::from(code >> 5)];
        let index = usize::from((code >> 2) & 7);
        let mode = [Izx, Zp, Imm, Abs, Izy, Zpx, Aby, Abx][index];
        let cycles = [6, 3, 2, 4, 5, 4, 4, 4][index];
        let indexed = matches!(mode, Izy | Aby | Abx);
        let fixed = indexed && op == Sta;
        return Some((op, mode, cycles + u8::from(fixed), indexed && !fixed));
    }
    if code & 3 == 2 && !matches!(code >> 5, 4 | 5) {
        let op = [Asl, Rol, Lsr, Ror, Stx, Ldx, Dec, Inc][usize::from(code >> 5)];
        let (mode, cycles) = match code & 0x1f {
            0x06 => (Zp, 5),
            0x0a if code < 0x80 => (Acc, 2),
            0x0e => (Abs, 6),
            0x16 => (Zpx, 6),
            0x1e => (Abx, 7),
            _ => return None,
        };
        return Some((op, mode, cycles, false));
    }
    Some(match code {
        0x24 => (Bit, Zp, 3, false), 0x2c => (Bit, Abs, 4, false),
        0x84 => (Sty, Zp, 3, false), 0x94 => (Sty, Zpx, 4, false),
        0x8c => (Sty, Abs, 4, false),
        0x86 => (Stx, Zp, 3, false), 0x96 => (Stx, Zpy, 4, false),
        0x8e => (Stx, Abs, 4, false),
        0xa0 => (Ldy, Imm, 2, false), 0xa4 => (Ldy, Zp, 3, false),
        0xb4 => (Ldy, Zpx, 4, false), 0xac => (Ldy, Abs, 4, false),
        0xbc => (Ldy, Abx, 4, true),
        0xa2 => (Ldx, Imm, 2, false), 0xa6 => (Ldx, Zp, 3, false),
        0xb6 => (Ldx, Zpy, 4, false), 0xae => (Ldx, Abs, 4, false),
        0xbe => (Ldx, Aby, 4, true),
        0xc0 => (Cpy, Imm, 2, false), 0xc4 => (Cpy, Zp, 3, false),
        0xcc => (Cpy, Abs, 4, false),
        0xe0 => (Cpx, Imm, 2, false), 0xe4 => (Cpx, Zp, 3, false),
        0xec => (Cpx, Abs, 4, false),
        _ => return None,
    })
}

impl Cpu {
    pub fn new(pc: u16) -> Self {
        Self {
            pc,
            a: 0,
            x: 0,
            y: 0,
            s: 0xfd,
            p: U | I,
        }
    }

    fn flag(&mut self, flag: u8, value: bool) {
        if value {
            self.p |= flag;
        } else {
            self.p &= !flag;
        }
    }

    fn nz(&mut self, value: u8) -> u8 {
        self.flag(N, value & N != 0);
        self.flag(Z, value == 0);
        value
    }

    fn fetch(&mut self, bus: &mut Bus) -> Result<u8, Error> {
        let v = bus.read(self.pc)?;
        self.pc = self.pc.wrapping_add(1);
        Ok(v)
    }

    fn word(&mut self, bus: &mut Bus) -> Result<u16, Error> {
        Ok(u16::from_le_bytes([self.fetch(bus)?, self.fetch(bus)?]))
    }

    // Zero-page indirect addressing and JMP (indirect) both wrap within a page.
    fn indirect(bus: &mut Bus, address: u16) -> Result<u16, Error> {
        let high = (address & 0xff00) | (address.wrapping_add(1) & 0xff);
        Ok(u16::from_le_bytes([bus.read(address)?, bus.read(high)?]))
    }

    fn address(&mut self, bus: &mut Bus, mode: Mode) -> Result<(u16, bool), Error> {
        let (base, offset) = match mode {
            Acc => return Ok((0, false)),
            Imm => {
                let addr = self.pc;
                self.pc = self.pc.wrapping_add(1);
                return Ok((addr, false));
            }
            Zp | Zpx | Zpy => {
                let delta = match mode {
                    Zpx => self.x,
                    Zpy => self.y,
                    _ => 0,
                };
                return Ok((u16::from(self.fetch(bus)?.wrapping_add(delta)), false));
            }
            Abs => (self.word(bus)?, 0),
            Abx => (self.word(bus)?, self.x),
            Aby => (self.word(bus)?, self.y),
            Izx | Izy => {
                let zp = self.fetch(bus)?;
                let ptr = if mode == Izx {
                    zp.wrapping_add(self.x)
                } else {
                    zp
                };
                let offset = if mode == Izy { self.y } else { 0 };
                (Self::indirect(bus, u16::from(ptr))?, offset)
            }
        };
        let addr = base.wrapping_add(u16::from(offset));
        Ok((addr, addr >> 8 != base >> 8))
    }

    fn push(&mut self, bus: &mut Bus, value: u8) {
        bus.ram[0x100 + usize::from(self.s)] = value;
        self.s = self.s.wrapping_sub(1);
    }

    fn pop(&mut self, bus: &Bus) -> u8 {
        self.s = self.s.wrapping_add(1);
        bus.ram[0x100 + usize::from(self.s)]
    }

    fn push_word(&mut self, bus: &mut Bus, value: u16) {
        let [lo, hi] = value.to_le_bytes();
        self.push(bus, hi);
        self.push(bus, lo);
    }

    fn pop_word(&mut self, bus: &Bus) -> u16 {
        u16::from_le_bytes([self.pop(bus), self.pop(bus)])
    }

    pub fn accepts_irq(&self) -> bool {
        self.p & I == 0
    }

    pub fn interrupt(&mut self, bus: &mut Bus, vector: u16, software: bool) -> Result<(), Error> {
        self.push_word(bus, self.pc);
        self.push(bus, self.p | U | if software { B } else { 0 });
        self.p |= I;
        self.pc = Self::indirect(bus, vector)?;
        Ok(())
    }

    fn adc(&mut self, rhs: u8) {
        // On 2A03 the D flag is stored, but never changes the arithmetic.
        let sum = u16::from(self.a) + u16::from(rhs) + u16::from(self.p & C);
        let result = sum as u8;
        self.flag(C, sum > 255);
        self.flag(V, (!(self.a ^ rhs) & (self.a ^ result)) & N != 0);
        self.a = self.nz(result);
    }

    fn modify(&mut self, op: Op, v: u8) -> u8 {
        let carry = self.p & C;
        let out = match op {
            Asl | Rol => {
                self.flag(C, v & N != 0);
                (v << 1) | if op == Rol { carry } else { 0 }
            }
            Lsr | Ror => {
                self.flag(C, v & 1 != 0);
                (v >> 1) | if op == Ror { carry << 7 } else { 0 }
            }
            Inc => v.wrapping_add(1),
            Dec => v.wrapping_sub(1),
            _ => unreachable!(),
        };
        self.nz(out)
    }

    fn execute(&mut self, bus: &mut Bus, op: Op, mode: Mode, addr: u16) -> Result<(), Error> {
        match op {
            Sta => return bus.write(addr, self.a),
            Stx => return bus.write(addr, self.x),
            Sty => return bus.write(addr, self.y),
            _ => {}
        }
        let v = if mode == Acc { self.a } else { bus.read(addr)? };
        match op {
            Ora => self.a = self.nz(self.a | v),
            And => self.a = self.nz(self.a & v),
            Eor => self.a = self.nz(self.a ^ v),
            Adc => self.adc(v),
            Sbc => self.adc(!v),
            Lda => self.a = self.nz(v),
            Ldx => self.x = self.nz(v),
            Ldy => self.y = self.nz(v),
            Cmp | Cpx | Cpy => {
                let reg = match op {
                    Cpx => self.x,
                    Cpy => self.y,
                    _ => self.a,
                };
                self.flag(C, reg >= v);
                self.nz(reg.wrapping_sub(v));
            }
            Bit => {
                self.flag(Z, self.a & v == 0);
                self.p = (self.p & !(N | V)) | (v & (N | V));
            }
            Asl | Lsr | Rol | Ror | Dec | Inc => {
                let out = self.modify(op, v);
                if mode == Acc {
                    self.a = out;
                } else {
                    bus.write(addr, out)?;
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub fn step(&mut self, bus: &mut Bus) -> Result<u8, Error> {
        let pc = self.pc;
        let code = self.fetch(bus)?;
        if let Some((op, mode, cycles, penalty)) = decode(code) {
            let (addr, crossed) = self.address(bus, mode)?;
            self.execute(bus, op, mode, addr)?;
            return Ok(cycles + u8::from(crossed && penalty));
        }
        if code & 0x1f == 0x10 {
            let delta = self.fetch(bus)? as i8;
            let flag = [N, V, C, Z][usize::from(code >> 6)];
            if (self.p & flag != 0) != (code & 0x20 != 0) {
                return Ok(2);
            }
            let old = self.pc;
            self.pc = old.wrapping_add_signed(i16::from(delta));
            return Ok(3 + u8::from(old >> 8 != self.pc >> 8));
        }
        match code {
            0x00 => {
                self.pc = self.pc.wrapping_add(1);
                self.interrupt(bus, 0xfffe, true)?;
                return Ok(7);
            }
            0x20 => {
                let dst = self.word(bus)?;
                self.push_word(bus, self.pc.wrapping_sub(1));
                self.pc = dst;
                return Ok(6);
            }
            0x40 => {
                self.p = (self.pop(bus) & !B) | U;
                self.pc = self.pop_word(bus);
                return Ok(6);
            }
            0x60 => {
                self.pc = self.pop_word(bus).wrapping_add(1);
                return Ok(6);
            }
            0x4c => {
                self.pc = self.word(bus)?;
                return Ok(3);
            }
            0x6c => {
                let pointer = self.word(bus)?;
                self.pc = Self::indirect(bus, pointer)?;
                return Ok(5);
            }
            0x08 | 0x48 => {
                self.push(bus, if code == 8 { self.p | U | B } else { self.a });
                return Ok(3);
            }
            0x28 | 0x68 => {
                let value = self.pop(bus);
                if code == 0x28 {
                    self.p = (value & !B) | U;
                } else {
                    self.a = self.nz(value);
                }
                return Ok(4);
            }
            0x18 => self.p &= !C,
            0x38 => self.p |= C,
            0x58 => self.p &= !I,
            0x78 => self.p |= I,
            0xb8 => self.p &= !V,
            0xd8 => self.p &= !D,
            0xf8 => self.p |= D,
            0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
            0xc8 => self.y = self.nz(self.y.wrapping_add(1)),
            0xca => self.x = self.nz(self.x.wrapping_sub(1)),
            0xe8 => self.x = self.nz(self.x.wrapping_add(1)),
            0x8a => self.a = self.nz(self.x),
            0x98 => self.a = self.nz(self.y),
            0xaa => self.x = self.nz(self.a),
            0xa8 => self.y = self.nz(self.a),
            0xba => self.x = self.nz(self.s),
            0x9a => self.s = self.x,
            0xea => {}
            _ => return Err(Error::Opcode { pc, opcode: code }),
        }
        Ok(2)
    }
}

#[cfg(test)]
mod tests;
