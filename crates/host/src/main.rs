use rae_host::{serve_mode, Console};
use rae_nes::{diagnostic_image, ines, load, Nes};
use std::io::{self, Read};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let research = args.first().is_some_and(|arg| arg == "--research");
    let image = match &args[usize::from(research)..] {
        [mode] if mode == "--demo" => diagnostic_image(),
        [mode, path] if mode == "--rom" => {
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(ines::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            bytes
        }
        _ => return Err("usage: rae-host [--research] --demo | --rom <path>".into()),
    };
    let cart = load(&image).map_err(|e| format!("iNES: {e:?}"))?;
    serve_mode(
        Console(Nes::cold(cart)),
        io::stdin().lock(),
        io::stdout().lock(),
        research,
    )
    .map_err(|e| e.to_string())
}
