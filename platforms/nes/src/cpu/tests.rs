use super::*;
use crate::{diagnostic_image, load};

fn setup(code: &[u8]) -> (Cpu, Bus) {
    let mut rom = diagnostic_image();
    rom[16..16 + code.len()].copy_from_slice(code);
    rom[16 + 0x3ffa..16 + 0x4000].copy_from_slice(&[0x22, 0x80, 0, 0x80, 0x20, 0x80]);
    (Cpu::new(0x8000), Bus::new(load(&rom).unwrap()))
}

#[test]
fn exactly_the_151_documented_opcodes_execute() {
    // Legal low nibbles, ordered by high nibble. Independent of decode().
    let rows = [
        "015689ADE",
        "015689DE",
        "0145689ACDE",
        "015689DE",
        "015689ACDE",
        "015689DE",
        "015689ACDE",
        "015689DE",
        "14568ACDE",
        "0145689AD",
        "01245689ACDE",
        "0145689ACDE",
        "0145689ACDE",
        "015689DE",
        "0145689ACDE",
        "015689DE",
    ];
    let mut count = 0;
    for code in 0..=255u8 {
        let (mut cpu, mut bus) = setup(&[code, 0, 0]);
        let actual = cpu.step(&mut bus);
        let documented = rows[usize::from(code >> 4)].contains(&format!("{:X}", code & 15));
        if documented {
            assert!(matches!(actual, Ok(2..=7)), "opcode {code:02X} {actual:?}");
            count += 1;
        } else {
            assert_eq!(
                actual,
                Err(Error::Opcode {
                    pc: 0x8000,
                    opcode: code
                })
            );
        }
    }
    assert_eq!(count, 151);
}

#[test]
fn binary_adc_and_sbc_for_every_byte_and_carry() {
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            for carry in 0..=1u8 {
                for sub in [false, true] {
                    let mut cpu = Cpu::new(0);
                    cpu.a = a;
                    cpu.p |= carry | D;
                    cpu.adc(if sub { !b } else { b });
                    let calc = |lhs: i16, rhs: i16| {
                        if sub {
                            lhs - rhs - 1 + i16::from(carry)
                        } else {
                            lhs + rhs + i16::from(carry)
                        }
                    };
                    let unsigned = calc(i16::from(a), i16::from(b));
                    let signed = calc(i16::from(a as i8), i16::from(b as i8));
                    assert_eq!(cpu.a, unsigned as u8);
                    assert_eq!(
                        cpu.p & C != 0,
                        if sub { unsigned >= 0 } else { unsigned > 255 }
                    );
                    assert_eq!(cpu.p & V != 0, !(-128..=127).contains(&signed));
                    assert_eq!(cpu.p & Z != 0, cpu.a == 0);
                    assert_eq!(cpu.p & N, cpu.a & N);
                }
            }
        }
    }
}

#[test]
fn stack_jsr_rts_brk_rti_and_nmi() {
    let mut code = vec![0xea; 36];
    code[..6].copy_from_slice(&[0x20, 0x10, 0x80, 0, 0, 0xea]);
    code[16] = 0x60;
    code[32] = 0x40;
    code[34] = 0x40;
    let (mut cpu, mut bus) = setup(&code);
    cpu.step(&mut bus).unwrap();
    assert_eq!((cpu.pc, cpu.s), (0x8010, 0xfb));
    cpu.step(&mut bus).unwrap();
    assert_eq!(cpu.pc, 0x8003);
    cpu.step(&mut bus).unwrap();
    assert_eq!(cpu.pc, 0x8020);
    assert_ne!(bus.ram[0x1fb] & B, 0);
    cpu.step(&mut bus).unwrap();
    assert_eq!(cpu.pc, 0x8005);
    cpu.interrupt(&mut bus, 0xfffa, false).unwrap();
    assert_eq!(cpu.pc, 0x8022);
    assert_eq!(bus.ram[0x1fb] & B, 0);
    cpu.step(&mut bus).unwrap();
    assert_eq!((cpu.s, cpu.pc), (0xfd, 0x8005));
}

#[test]
fn wrapping_pointers_and_indexed_page_penalties() {
    let (mut cpu, mut bus) = setup(&[0xb1, 0xff, 0x91, 0xff, 0x6c, 0xff, 0x03]);
    cpu.y = 1;
    bus.ram[255] = 255;
    bus.ram[0] = 1;
    bus.ram[0x200] = 42;
    assert_eq!(cpu.step(&mut bus), Ok(6));
    assert_eq!(cpu.a, 42);
    assert_eq!(cpu.step(&mut bus), Ok(6));
    bus.ram[0x3ff] = 0x34;
    bus.ram[0x300] = 0x12;
    cpu.step(&mut bus).unwrap();
    assert_eq!(cpu.pc, 0x1234);
}

#[test]
fn branches_charge_for_taken_and_page_crossing() {
    let mut code = vec![0; 256];
    code[0xfe..].copy_from_slice(&[0xd0, 0xfe]);
    let (mut cpu, mut bus) = setup(&code);
    cpu.pc = 0x80fe;
    assert_eq!(cpu.step(&mut bus), Ok(4));
    assert_eq!(cpu.pc, 0x80fe);
    cpu.p |= Z;
    assert_eq!(cpu.step(&mut bus), Ok(2));
    assert_eq!(cpu.pc, 0x8100);
}
