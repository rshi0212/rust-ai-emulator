use rae_host::{serve, Console};
use rae_nes::{diagnostic_image, ines, load, Nes};
use std::io::{self, Read};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let image = match args.as_slice() {
        [mode] if mode == "--demo" => diagnostic_image(),
        [mode, path] if mode == "--rom" => {
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(ines::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            bytes
        }
        _ => return Err("usage: rae-host --demo | --rom <path>".into()),
    };
    let cart = load(&image).map_err(|e| format!("iNES: {e:?}"))?;
    serve(
        Console(Nes::cold(cart)),
        io::stdin().lock(),
        io::stdout().lock(),
    )
    .map_err(|e| e.to_string())
}
