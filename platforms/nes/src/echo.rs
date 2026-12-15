//! Delayed controller response, generated in the guest program itself.
//! This image also exercises an original short DMC pattern.
pub fn echo_image(id: u8) -> Vec<u8> {
    let mut image = crate::lab::build(id, true);
    let prg = &mut image[16..16 + 16384];
    let progress = prg[28];
    let last = 0x30 + id % 3;
    // After AND #1, keep the sampled bit in X. Process the oldest entry.
    let mut queue = vec![0xaa, 0xa5, last, 0xf0, 2, 0xe6, progress];
    for slot in (0x31..=last).rev() {
        queue.extend([0xa5, slot - 1, 0x85, slot]);
    }
    queue.extend([0x86, 0x30, 0x4c, 0x1d, 0x80]); // enqueue, resume frame clock
    prg[25..28].copy_from_slice(&[0x4c, 0, 0x8b]);
    prg[0xb00..0xb00 + queue.len()].copy_from_slice(&queue);
    prg[0xc00..0xc11].copy_from_slice(&[
        255, 255, 0, 0, 255, 0, 255, 0, 15, 15, 15, 15, 51, 51, 51, 51, 0,
    ]);
    image
}

#[test]
fn single_input_is_delayed_inside_the_console() {
    for id in [0, 1, 2, 37, 255] {
        let image = echo_image(id);
        let mut nes = crate::Nes::cold(crate::load(&image).unwrap());
        let key = 1 << (image[16 + 16] - 1);
        let progress = 0x80 + 3 * usize::from(id >> 3);
        for i in 0..7 {
            nes.frame(if i == 0 { key } else { 0 }).unwrap();
            assert_eq!(nes.ram()[progress], u8::from(i > id % 3));
            assert_eq!(nes.ram()[0x21], i + 1);
            assert!(nes.audio().iter().any(|&x| x.abs() > 6 * 360));
        }
    }
}
