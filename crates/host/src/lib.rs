//! Local adapter for the diagnostic profile. Each process owns one session.

use rae_protocol::{Step, HELLO};
use rae_session::{Machine, Session};
use std::fmt::Write as _;
use std::io::{self, BufRead, Read, Write};

#[derive(Clone, PartialEq, Eq)]
pub struct Console(pub rae_nes::Nes);

impl Machine for Console {
    type Fault = rae_nes::Error;

    fn ram(&self) -> &[u8] {
        self.0.ram()
    }

    fn frame(&mut self, buttons: u8) -> Result<(), Self::Fault> {
        self.0.frame(buttons)
    }
}

fn parse_step(words: &[&str]) -> Option<Step> {
    let ["STEP", id, start, buttons, hold, span] = words else {
        return None;
    };
    Some(Step {
        id: id.parse().ok()?,
        start: start.parse().ok()?,
        buttons: buttons.parse().ok()?,
        hold: hold.parse().ok()?,
        span: span.parse().ok()?,
    })
}

pub fn serve(
    console: Console,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut session = Session::new(console);
    writeln!(output, "{HELLO}")?;
    loop {
        output.flush()?;
        let mut line = String::new();
        if input.by_ref().take(129).read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.len() > 128 || !line.ends_with('\n') {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad line"));
        }
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["OBS"] => {
                let view = session.observe();
                let mut hex = String::with_capacity(view.bytes().len() * 2);
                for byte in view.bytes() {
                    write!(hex, "{byte:02x}").unwrap();
                }
                writeln!(output, "RAM {} {hex}", view.boundary())?;
            }
            ["SEAL"] => {
                match session.seal() {
                    Ok(log) => writeln!(output, "VERIFIED {}", log.len())?,
                    Err(boundary) => writeln!(output, "DIVERGED {boundary}")?,
                }
                return output.flush();
            }
            _ => match parse_step(&words) {
                Some(step) => match session.advance(step) {
                    Ok(end) => writeln!(output, "OK {} {end}", step.id)?,
                    Err(e) => writeln!(output, "ERR {e:?}")?,
                },
                None => writeln!(output, "ERR Syntax")?,
            },
        }
    }
}
