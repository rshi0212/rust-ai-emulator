//! A frozen read-only copy. A view cannot invoke CPU bus reads.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    boundary: u32,
    bytes: Box<[u8]>,
}

impl Snapshot {
    pub fn freeze(boundary: u32, data: &[u8]) -> Self {
        Self {
            boundary,
            bytes: data.into(),
        }
    }

    pub fn boundary(&self) -> u32 {
        self.boundary
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn region(&self, offset: usize, len: usize) -> Option<&[u8]> {
        self.bytes.get(offset..offset.checked_add(len)?)
    }
}

#[test]
fn frozen_ranges_are_checked() {
    let mut data = [2, 3, 5];
    let copy = Snapshot::freeze(12, &data);
    data.fill(0);
    assert_eq!(copy.region(1, 2), Some(&[3, 5][..]));
    assert_eq!(copy.region(1, usize::MAX), None);
    assert_eq!(copy.region(3, 1), None);
}
