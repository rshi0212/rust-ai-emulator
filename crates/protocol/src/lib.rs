//! The RAE/1 diagnostic profile. One process owns one episode and one controller.

pub const HELLO: &str = "RAE/1 STEP RAM 2048";
pub const MAX_FRAMES: u32 = 3600;
pub const MAX_SPAN: u32 = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: u32,
    pub start: u32,
    pub buttons: u8,
    pub hold: u32,
    pub span: u32,
}

impl Step {
    pub fn valid(&self) -> bool {
        (1..=self.span).contains(&self.hold)
            && self.span <= MAX_SPAN
            && self.buttons & 0x30 != 0x30
            && self.buttons & 0xc0 != 0xc0
    }
}
