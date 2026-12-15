//! Single-episode step mode. Invalid input never mutates the machine.

use rae_observation::Snapshot;
use rae_protocol::{Step, MAX_FRAMES};
use rae_replay::Frame;

pub trait Machine: Clone + Eq {
    type Fault;
    fn ram(&self) -> &[u8];
    fn frame(&mut self, buttons: u8) -> Result<(), Self::Fault>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    InvalidStep,
    Sequence,
    Conflict,
    Stale,
    Budget,
    Fault(E),
}

#[derive(Clone)]
pub struct Session<M> {
    initial: M,
    live: M,
    requests: Vec<Step>,
    frames: Vec<Frame>,
}

impl<M: Machine> Session<M> {
    pub fn new(initial: M) -> Self {
        Self {
            live: initial.clone(),
            initial,
            requests: Vec::new(),
            frames: Vec::new(),
        }
    }

    /// Trusted host view. Only immutable observation data may cross the wire.
    pub fn current(&self) -> &M {
        &self.live
    }

    pub fn boundary(&self) -> u32 {
        self.frames.len() as u32
    }

    pub fn next_request(&self) -> usize {
        self.requests.len()
    }

    pub fn observe(&self) -> Snapshot {
        Snapshot::freeze(self.frames.len() as u32, self.live.ram())
    }

    pub fn advance(&mut self, req: Step) -> Result<u32, Error<M::Fault>> {
        let id = req.id as usize;
        if let Some(old) = self.requests.get(id) {
            return if *old == req {
                Ok(old.start + old.span)
            } else {
                Err(Error::Conflict)
            };
        }
        if id != self.requests.len() {
            return Err(Error::Sequence);
        }
        if req.start != self.frames.len() as u32 {
            return Err(Error::Stale);
        }
        if !req.valid() {
            return Err(Error::InvalidStep);
        }
        if req.span > MAX_FRAMES - req.start {
            return Err(Error::Budget);
        }

        // One bounded transaction. Failed execution leaves no half-applied batch.
        let mut next = self.live.clone();
        let mut rows = Vec::with_capacity(req.span as usize);
        for i in 0..req.span {
            let buttons = if i < req.hold { req.buttons } else { 0 };
            next.frame(buttons).map_err(Error::Fault)?;
            rows.push(Frame {
                buttons,
                ram: next.ram().into(),
            });
        }
        self.live = next;
        self.frames.extend(rows);
        self.requests.push(req);
        Ok(req.start + req.span)
    }

    /// Consumes the session. No further input is possible after sealing.
    pub fn seal(self) -> Result<Vec<Frame>, u32> {
        let mut replay = self.initial;
        rae_replay::verify(&self.frames, |mask| {
            replay.frame(mask)?;
            Ok::<_, M::Fault>(replay.ram().into())
        })?;
        if replay != self.live {
            return Err(self.frames.len() as u32);
        }
        Ok(self.frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, PartialEq, Eq)]
    struct Counter([u8; 1]);

    impl Machine for Counter {
        type Fault = ();

        fn ram(&self) -> &[u8] {
            &self.0
        }

        fn frame(&mut self, buttons: u8) -> Result<(), ()> {
            self.0[0] = self.0[0].wrapping_add(buttons & 1);
            if buttons == 2 {
                return Err(());
            }
            Ok(())
        }
    }

    fn step(id: u32, start: u32, buttons: u8, hold: u32, span: u32) -> Step {
        Step {
            id,
            start,
            buttons,
            hold,
            span,
        }
    }

    #[test]
    fn right_three_advance_five_and_retry() {
        let mut s = Session::new(Counter([0]));
        let first = step(0, 0, 0, 120, 120);
        assert_eq!(s.advance(first), Ok(120));
        let move_right = step(1, 120, 128, 3, 5);
        assert_eq!(s.advance(move_right), Ok(125));
        assert_eq!(s.advance(move_right), Ok(125));
        assert_eq!(s.advance(first), Ok(120));
        assert_eq!(s.observe().boundary(), 125);
        let log = s.seal().unwrap();
        let inputs: Vec<_> = log[120..].iter().map(|r| r.buttons).collect();
        assert_eq!(inputs, [128, 128, 128, 0, 0]);
    }

    #[test]
    fn rejection_is_atomic() {
        let mut s = Session::new(Counter([0]));
        assert_eq!(s.advance(step(1, 0, 0, 1, 1)), Err(Error::Sequence));
        assert_eq!(s.advance(step(0, 1, 0, 1, 1)), Err(Error::Stale));
        for mask in [0xc0, 0x30] {
            assert_eq!(s.advance(step(0, 0, mask, 1, 1)), Err(Error::InvalidStep));
        }
        for (hold, span) in [(0, 1), (2, 1), (1, 241), (0, 0)] {
            assert_eq!(
                s.advance(step(0, 0, 1, hold, span)),
                Err(Error::InvalidStep)
            );
        }
        assert_eq!(s.advance(step(0, 0, 2, 1, 1)), Err(Error::Fault(())));
        assert_eq!(s.observe().bytes(), &[0]);
        assert_eq!(s.advance(step(0, 0, 1, 1, 1)), Ok(1));
        assert_eq!(s.advance(step(0, 0, 0, 1, 1)), Err(Error::Conflict));
    }

    #[test]
    fn episode_limit_is_exact() {
        let mut s = Session::new(Counter([0]));
        for i in 0..15 {
            assert_eq!(s.advance(step(i, i * 240, 1, 240, 240)), Ok((i + 1) * 240));
        }
        assert_eq!(s.advance(step(15, 3600, 0, 1, 1)), Err(Error::Budget));
        assert_eq!(s.seal().unwrap().len(), 3600);
    }
}

/// Authorize the entire controller sequence before exposing any new frame.
/// Each byte still creates an ordinary one-frame replay record and receipt.
impl<M: Machine> Session<M> {
    pub fn route(&mut self, id: u32, start: u32, keys: &[u8]) -> Result<u32, Error<M::Fault>> {
        if keys.is_empty() || keys.len() > 48 {
            return Err(Error::InvalidStep);
        }
        if id as usize != self.next_request() || start != self.boundary() {
            return Err(Error::Stale);
        }
        let mut staged = self.clone();
        for (n, &buttons) in keys.iter().enumerate() {
            let index = n as u32;
            staged.advance(Step {
                id: id + index,
                start: start + index,
                buttons,
                hold: 1,
                span: 1,
            })?;
        }
        *self = staged;
        Ok(self.boundary())
    }
}
