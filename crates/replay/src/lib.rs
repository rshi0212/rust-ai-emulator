//! Trusted, in-memory evidence. A row contains the actual input and resulting RAM.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub buttons: u8,
    pub ram: Box<[u8]>,
}

pub fn verify<E>(
    frames: &[Frame],
    mut execute: impl FnMut(u8) -> Result<Box<[u8]>, E>,
) -> Result<(), u32> {
    for (index, frame) in frames.iter().enumerate() {
        match execute(frame.buttons) {
            Ok(ram) if ram == frame.ram => {}
            _ => return Err(index as u32 + 1),
        }
    }
    Ok(())
}

#[test]
fn first_corrupt_row_is_reported() {
    let row = |x| Frame {
        buttons: 3,
        ram: vec![x].into_boxed_slice(),
    };
    assert_eq!(
        verify(&[row(3), row(2)], |mask| Ok::<_, ()>(
            vec![mask].into_boxed_slice()
        )),
        Err(2)
    );
}
