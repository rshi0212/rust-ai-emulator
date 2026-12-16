//! Disposable branches from immutable SAVE slots. Neither the live session
//! nor the saved session receives input, receipts or a new frame boundary.
use super::{decode, Console};
use rae_protocol::MAX_FRAMES;
use rae_session::{Machine, Session};
use std::collections::VecDeque;

const CAPACITY: usize = 32;
const MAX_PROBES: usize = 4096;

struct Entry {
    slot: usize,
    path: Vec<u8>,
    state: Console,
}

#[derive(Default)]
pub(super) struct Probes {
    next: usize,
    cache: VecDeque<Entry>,
}

impl Probes {
    pub(super) fn run(
        &mut self,
        args: &[&str],
        branch: u64,
        slots: &[Session<Console>],
    ) -> Result<(String, Vec<u8>), &'static str> {
        let [tag, id, slot, reuse, raw] = args else {
            return Err("Syntax");
        };
        if tag.parse::<u64>().ok() != Some(branch) {
            return Err("StaleBranch");
        }
        if id.parse::<usize>().ok() != Some(self.next) {
            return Err("Sequence");
        }
        if self.next == MAX_PROBES {
            return Err("Budget");
        }
        let slot: usize = slot.parse().map_err(|_| "Slot")?;
        let base = slots.get(slot).ok_or("Slot")?;
        let reuse = match *reuse {
            "0" => false,
            "1" => true,
            _ => return Err("Syntax"),
        };
        let keys = decode(raw).ok_or("Route")?;
        let end = base.boundary() + keys.len() as u32;
        if end > MAX_FRAMES {
            return Err("Budget");
        }
        // Never shortcut the actual tested frame, even on a repeated route.
        let prefix = &keys[..keys.len() - 1];
        let hit = self
            .cache
            .iter()
            .filter(|e| reuse && e.slot == slot && prefix.starts_with(&e.path))
            .max_by_key(|e| e.path.len());
        let (used, start) = match hit {
            Some(e) => (e.path.len(), &e.state),
            None => (0, base.current()),
        };
        let mut left = start.clone();
        let mut right = start.clone();
        let mut pending = None;
        for (i, &mask) in keys.iter().enumerate().skip(used) {
            left.frame(mask).map_err(|_| "Fault")?;
            right.frame(mask).map_err(|_| "Fault")?;
            if left != right {
                return Err("Diverged");
            }
            if reuse && i + 1 == prefix.len() {
                pending = Some(Entry {
                    slot,
                    path: prefix.to_vec(),
                    state: left.clone(),
                });
            }
        }
        // Commit only after the entire suffix passed. Entries are keyed by
        // exact input histories, never by RAM, game IDs or a model prediction.
        if let Some(entry) = pending {
            if self.cache.len() == CAPACITY {
                self.cache.pop_front();
            }
            self.cache.push_back(entry);
        }
        let receipt = format!("SAMPLE {branch} {} {slot} {used} {end}", self.next);
        self.next += 1;
        Ok((receipt, left.ram().to_vec()))
    }
}
