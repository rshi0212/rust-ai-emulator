//! Local adapter for the diagnostic profile. Each process owns one session.

mod probes;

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

pub fn serve(console: Console, input: impl BufRead, output: impl Write) -> io::Result<()> {
    serve_mode(console, input, output, false)
}

/// Research snapshots live only in this process. A fork restores the machine,
/// input log and retry receipts together. The original slot stays immutable.
pub fn serve_mode(
    console: Console,
    mut input: impl BufRead,
    mut output: impl Write,
    research: bool,
) -> io::Result<()> {
    let mut session = Session::new(console);
    let mut slots: Vec<Session<Console>> = Vec::new();
    let mut branch = 0u64;
    let mut probes = probes::Probes::default();
    if research {
        writeln!(output, "RAE/1 RESEARCH RAM 2048")?;
    } else {
        writeln!(output, "{HELLO}")?;
    }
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
            ["EVENTS"] if !research => writeln!(output, "{}", events(&session))?,
            ["AUDIO"] => {
                if session.boundary() == 0 {
                    writeln!(output, "ERR NoFrame")?;
                    continue;
                }
                let pcm = session.current().0.audio();
                let mut hex = String::with_capacity(pcm.len() * 4);
                for sample in pcm {
                    write!(&mut hex, "{:04x}", *sample as u16).unwrap();
                }
                writeln!(
                    output,
                    "AUDIO {} {} {} {hex}",
                    session.boundary(),
                    rae_nes::apu::RATE,
                    pcm.len()
                )?;
            }
            ["VIDEO"] => {
                if session.boundary() == 0 {
                    writeln!(output, "ERR NoFrame")?;
                    continue;
                }
                // One printable character per palette index, not a base64 byte stream.
                let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
                let pixels = session.current().0.video();
                let encoded: String = pixels
                    .iter()
                    .map(|&v| alphabet[v as usize] as char)
                    .collect();
                writeln!(output, "VIDEO {} 256 240 {encoded}", session.boundary())?;
            }
            ["PROBE", args @ ..] if research => match probes.run(args, branch, &slots) {
                Ok((receipt, bytes)) => {
                    let mut hex = String::with_capacity(bytes.len() * 2);
                    for byte in bytes {
                        write!(hex, "{byte:02x}").unwrap();
                    }
                    writeln!(output, "{receipt} {hex}")?;
                }
                Err(reason) => writeln!(output, "ERR {reason}")?,
            },
            ["SAVE"] if research => {
                if slots.len() == 4 {
                    writeln!(output, "ERR Slots")?;
                } else {
                    let slot = slots.len();
                    slots.push(session.clone());
                    writeln!(output, "SAVED {slot} {}", session.boundary())?;
                }
            }
            ["FORK", id] if research => {
                let slot = id.parse::<usize>().ok().and_then(|i| slots.get(i));
                if let Some(saved) = slot {
                    branch += 1;
                    session = saved.clone();
                    writeln!(
                        output,
                        "BRANCH {branch} {} {}",
                        session.boundary(),
                        session.next_request()
                    )?;
                } else {
                    writeln!(output, "ERR Slot")?;
                }
            }
            ["ROUTE", ..] if !research => match route(&mut session, &words) {
                Some((id, end)) => writeln!(output, "ROUTED {id} {end}")?,
                None => writeln!(output, "ERR Route")?,
            },
            ["STEP", ..] if research => writeln!(output, "ERR BranchRequired")?,
            ["RSTEP", id, tail @ ..] if research => {
                if id.parse::<u64>().ok() != Some(branch) {
                    writeln!(output, "ERR StaleBranch")?;
                } else {
                    let mut request = vec!["STEP"];
                    request.extend_from_slice(tail);
                    respond(&mut session, &request, &mut output)?;
                }
            }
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
                    Ok(log) if research => writeln!(output, "RESEARCH {branch} {}", log.len())?,
                    Ok(log) => writeln!(output, "VERIFIED {}", log.len())?,
                    Err(boundary) => writeln!(output, "DIVERGED {boundary}")?,
                }
                return output.flush();
            }
            _ => respond(&mut session, &words, &mut output)?,
        }
    }
}

fn respond(
    session: &mut Session<Console>,
    words: &[&str],
    output: &mut impl Write,
) -> io::Result<()> {
    match parse_step(words) {
        Some(step) => match session.advance(step) {
            Ok(end) => writeln!(output, "OK {} {end}", step.id),
            Err(e) => writeln!(output, "ERR {e:?}"),
        },
        None => writeln!(output, "ERR Syntax"),
    }
}

#[test]
fn audio_is_observational_and_replays_in_a_fork() {
    let cart = rae_nes::load(&rae_nes::lab_image(37)).unwrap();
    let script =
        b"AUDIO\nSAVE\nRSTEP 0 0 0 16 1 1\nAUDIO\nAUDIO\nFORK 0\nRSTEP 1 0 0 16 1 1\nAUDIO\nSEAL\n";
    let mut out = Vec::new();
    serve_mode(
        Console(rae_nes::Nes::cold(cart)),
        script.as_slice(),
        &mut out,
        true,
    )
    .unwrap();
    let output = String::from_utf8(out).unwrap();
    let rows: Vec<_> = output.lines().collect();
    assert_eq!(rows[1], "ERR NoFrame");
    assert!(rows[4].starts_with("AUDIO 1 48000 "));
    assert_eq!(rows[4], rows[5]);
    assert_eq!(rows[4], rows[8]);
    assert_eq!(rows[9], "RESEARCH 1 1");
}

fn route(session: &mut Session<Console>, words: &[&str]) -> Option<(u32, u32)> {
    let ["ROUTE", id, start, raw] = words else {
        return None;
    };
    let keys = decode(raw)?;
    let id = id.parse().ok()?;
    let end = session.route(id, start.parse().ok()?, &keys).ok()?;
    Some((id, end))
}

fn decode(raw: &str) -> Option<Vec<u8>> {
    if raw.is_empty()
        || raw.len() > 96
        || raw.len() % 2 != 0
        || !raw.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let keys = (0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .ok()?;
    if keys.iter().any(|k| k & 0x30 == 0x30 || k & 0xc0 == 0xc0) {
        return None;
    }
    Some(keys)
}

#[test]
fn a_route_is_atomic_and_matches_individual_steps() {
    let cart = rae_nes::load(&rae_nes::field::Game::Dock.image(37)).unwrap();
    let run = |script: &str| {
        let mut output = Vec::new();
        serve(
            Console(rae_nes::Nes::cold(cart.clone())),
            script.as_bytes(),
            &mut output,
        )
        .unwrap();
        String::from_utf8(output).unwrap()
    };
    let batch = run("ROUTE 0 0 4030\nROUTE 0 0 +1\nROUTE 0 0 4040\nROUTE 0 0 4040\nROUTE 2 2 4080202040\nOBS\nVIDEO\nSEAL\n");
    assert!(batch.contains("ERR Route\nERR Route\nROUTED 0 2\nERR Route\nROUTED 2 7\n"));
    let mut single = String::new();
    for (i, key) in [64, 64, 64, 128, 32, 32, 64].iter().enumerate() {
        writeln!(single, "STEP {i} {i} {key} 1 1").unwrap();
    }
    single.push_str("OBS\nVIDEO\nSEAL\n");
    let individual = run(&single);
    assert_eq!(
        batch.split_once("RAM 7 ").unwrap().1,
        individual.split_once("RAM 7 ").unwrap().1
    );
    assert!(batch.ends_with("VERIFIED 7\n"));
}

fn changes(before: &[u8], after: &[u8]) -> usize {
    before.iter().zip(after).filter(|(a, b)| a != b).count()
}

fn events(session: &Session<Console>) -> String {
    let n = session.boundary();
    if n == 0 {
        return "ERR NoFrame".into();
    }
    if n > 64 {
        return "ERR Window".into();
    }
    let mut result = format!("EVENTS {n}");
    let mut previous: Option<(Vec<u8>, Vec<u8>)> = None;
    let checked = session.inspect(|machine| {
        let now = (machine.ram().to_vec(), machine.0.video());
        if let Some((ram, pixels)) = &previous {
            let active = machine.0.audio().iter().filter(|&&s| s != 0).count();
            let bytes = changes(ram, &now.0);
            let dots = changes(pixels, &now.1);
            write!(result, " {bytes},{dots},{active}").unwrap();
        }
        previous = Some(now);
    });
    match checked {
        Ok(()) => result,
        Err(i) => format!("DIVERGED {i}"),
    }
}

#[test]
fn events_are_bounded_read_only_and_exclude_research() {
    let run = |script: &str, research| {
        let cart = rae_nes::load(&rae_nes::field::Game::Dock.image(37)).unwrap();
        let mut out = Vec::new();
        serve_mode(
            Console(rae_nes::Nes::cold(cart)),
            script.as_bytes(),
            &mut out,
            research,
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    };
    let script = "EVENTS\nROUTE 0 0 4040\nEVENTS\nEVENTS\nSTEP 2 2 0 1 62\nEVENTS\nSTEP 3 64 0 1 1\nEVENTS\nSEAL\n";
    let s = run(script, false);
    let rows: Vec<_> = s.lines().collect();
    assert_eq!(rows[1], "ERR NoFrame");
    assert_eq!(rows[3], rows[4]);
    assert!(rows[3].starts_with("EVENTS 2 "));
    assert_eq!(rows[6].split_whitespace().count(), 66);
    assert_eq!(&rows[8..], &["ERR Window", "VERIFIED 65"]);
    assert!(run("EVENTS\nSEAL\n", true).contains("ERR Syntax"));
}
