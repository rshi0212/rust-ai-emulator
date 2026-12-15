use rae_nes::{diagnostic_image, load, Error, Nes};

#[test]
fn rejects_truncation_extra_bytes_and_unsupported_boards() {
    let image = diagnostic_image();
    for len in [0, 3, 15, 16, 2000, image.len() - 1] {
        assert!(load(&image[..len]).is_err());
    }
    let mut extra = image.clone();
    extra.push(0);
    assert_eq!(load(&extra), Err(Error::Length));
    for (at, value) in [(4, 0), (5, 2), (6, 4), (6, 16), (7, 8), (9, 1)] {
        let mut other = image.clone();
        other[at] = value;
        assert_eq!(load(&other), Err(Error::UnsupportedBoard));
    }
    let mut bad_pc = image;
    bad_pc[16 + 0x3ffd] = 0;
    assert_eq!(load(&bad_pc), Err(Error::ResetVector(0)));
}

#[test]
fn nrom_256_maps_both_banks_and_mirrors_work_ram() {
    let mut image = vec![0; 16 + 32768 + 8192];
    image[..7].copy_from_slice(b"NES\x1a\x02\x01\x01");
    // LDA $8000 / STA $1801 / JMP $c006
    image[16] = 0x5a;
    let code = [0xad, 0, 0x80, 0x8d, 1, 0x18, 0x4c, 6, 0xc0];
    image[16 + 16384..16 + 16384 + code.len()].copy_from_slice(&code);
    image[16 + 0x7ffd] = 0xc0;
    let cart = load(&image).unwrap();
    assert!(cart.vertical_mirroring());
    assert_eq!(cart.prg_size(), 32768);
    assert_eq!(cart.chr().len(), 8192);
    let mut nes = Nes::cold(cart);
    nes.frame(0).unwrap();
    assert_eq!(nes.ram()[1], 0x5a);
}

#[test]
fn unsupported_instruction_or_rom_write_stops() {
    for (code, expected) in [
        (
            [0x02, 0, 0],
            Error::Opcode {
                pc: 0x8000,
                opcode: 2,
            },
        ),
        ([0x8d, 0, 0x80], Error::Write(0x8000)),
        ([0xad, 0, 0x40], Error::Read(0x4000)),
    ] {
        let mut image = diagnostic_image();
        image[16..19].copy_from_slice(&code);
        assert_eq!(Nes::cold(load(&image).unwrap()).frame(0), Err(expected));
    }
}

#[test]
fn diagnostic_is_driven_by_game_code_not_host_rules() {
    let mut image = diagnostic_image();
    image[16 + 28] = 0x57; // change the program's INC operand
    let mut nes = Nes::cold(load(&image).unwrap());
    for mask in [1, 2, 4, 8, 16, 32, 64, 128, 129, 0] {
        nes.frame(mask).unwrap();
    }
    assert_eq!(nes.ram()[0x21], 10);
    assert_eq!(nes.ram()[0x42], 0);
    assert_eq!(nes.ram()[0x57], 2);
}

#[test]
fn cold_starts_and_observation_are_deterministic() {
    let cart = load(&diagnostic_image()).unwrap();
    assert_eq!(cart.prg_size(), 16384);
    let mut a = Nes::cold(cart.clone());
    let mut b = Nes::cold(cart.clone());
    let mut c = Nes::cold(cart);
    for i in 1..=3600 {
        let mask = if i % 5 == 0 { 128 } else { 0 };
        a.frame(mask).unwrap();
        b.frame(mask).unwrap();
        c.frame(mask).unwrap();
        assert_eq!(a.ram()[0x21], i as u8);
        assert_eq!(a.ram()[0x42], (i / 5) as u8);
        if i % 60 == 0 {
            assert!(a == b && a == c, "diverged at {i}");
        }
    }
}

#[test]
fn video_is_read_only_and_moves_with_the_program() {
    let mut machine = Nes::cold(load(&diagnostic_image()).unwrap());
    machine.frame(0).unwrap();
    let frozen = machine.clone();
    let first = machine.video();
    assert!(machine == frozen);
    assert_eq!(first.len(), 256 * 240);
    assert_eq!(first[128 * 256 + 24], 0x30);
    machine.frame(128).unwrap();
    let second = machine.video();
    assert_eq!(second[128 * 256 + 56], 0x30);
    assert_ne!(second[128 * 256 + 24], 0x30);
    assert_eq!(machine.ram()[0x42], 1);
    assert_ne!(first, second);
}
