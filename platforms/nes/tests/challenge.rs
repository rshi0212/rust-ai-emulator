use rae_nes::{challenge_image, load, Nes};

#[test]
fn all_variants_move_the_correct_sprite_and_preserve_the_noise_clock() {
    for id in 0..=u8::MAX {
        let image = challenge_image(id);
        let offset = 0x80 + 3 * usize::from(id >> 3);
        let mask: u8 = [8, 1, 32, 4, 128, 16, 2, 64][usize::from(id & 7)];
        let mut game = Nes::cold(load(&image).unwrap());
        game.frame(0).unwrap();
        game.frame(mask.rotate_left(1)).unwrap();
        assert_eq!(game.ram()[0x35], 1);
        assert_eq!(game.ram()[offset], 0);
        game.frame(mask).unwrap();
        assert_eq!(game.ram()[offset], 1);
        assert_eq!(game.ram()[0x42], 0);
        if id < 8 || id == 255 {
            assert_eq!(game.video()[128 * 256 + 56], 0x30);
        }
    }
}
