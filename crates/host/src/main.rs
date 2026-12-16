use rae_host::{serve_mode, Console};
use rae_nes::{challenge_image, diagnostic_image, ines, load, Nes};
use std::io::{self, Read};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [mode, game, id, output] = args.as_slice() {
        if mode == "--make-rom" {
            use rae_nes::field::Game;
            use std::io::Write;
            let game = match game.to_str() {
                Some("dock") => Game::Dock,
                Some("pulse") => Game::Pulse,
                Some("relay") => Game::Relay,
                Some("weave") => Game::Weave,
                Some("tempo") => Game::Tempo,
                Some("duet") => Game::Duet,
                _ => return Err("expected dock, pulse, relay, duet, tempo or weave".into()),
            };
            let id = id
                .to_str()
                .and_then(|v| v.parse().ok())
                .ok_or("expected id 0..255")?;
            return std::fs::File::create_new(output)
                .and_then(|mut file| file.write_all(&game.image(id)))
                .map_err(|e| e.to_string());
        }
    }
    let research = args.first().is_some_and(|arg| arg == "--research");
    let mut challenge = None;
    let image =
        match &args[usize::from(research)..] {
            [mode] if mode == "--demo" => diagnostic_image(),
            [mode, value] if mode == "--challenge" || mode == "--lab" || mode == "--echo" || mode == "--quest" => {
                let id = value
                    .to_str()
                    .and_then(|s| s.parse::<u8>().ok())
                    .ok_or("challenge id must be 0..255")?;
                let (profile, image) = if mode == "--quest" {
                    ("QUEST", rae_nes::quest_image(id))
                } else if mode == "--echo" {
                    ("ECHO", rae_nes::echo_image(id))
                } else if mode == "--lab" {
                    ("LAB", rae_nes::lab_image(id))
                } else {
                    ("CHALLENGE", challenge_image(id))
                };
                challenge = Some((id, profile));
                image
            }
            [mode, path] if mode == "--rom" => {
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .and_then(|f| f.take(ines::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
                    .map_err(|e| e.to_string())?;
                bytes
            }
            _ => return Err(
                "usage: rae-host [--research] (--demo | --challenge ID | --lab ID | --echo ID | --quest ID | --rom <path>)"
                    .into(),
            ),
        };
    let cart = load(&image).map_err(|e| format!("iNES: {e:?}"))?;
    if let Some((id, profile)) = challenge {
        println!("{profile}/1 {id}");
    }
    serve_mode(
        Console(Nes::cold(cart)),
        io::stdin().lock(),
        io::stdout().lock(),
        research,
    )
    .map_err(|e| e.to_string())
}
