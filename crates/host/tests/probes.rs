use rae_host::{serve_mode, Console};
use rae_nes::{diagnostic_image, load, Nes};
use std::fmt::Write;

fn run(script: &str, research: bool) -> Vec<String> {
    let cart = load(&diagnostic_image()).unwrap();
    let mut bytes = vec![];
    serve_mode(
        Console(Nes::cold(cart)),
        script.as_bytes(),
        &mut bytes,
        research,
    )
    .unwrap();
    String::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn ram(line: &str) -> &str {
    let field = line.split_ascii_whitespace().last().unwrap();
    assert_eq!(field.len(), 4096);
    field
}

#[test]
fn slot_prefix_and_live_session_are_isolated() {
    let rows = run(
        concat!(
            "SAVE\nRSTEP 0 0 0 128 2 2\nSAVE\nOBS\nVIDEO\nAUDIO\n",
            "PROBE 0 0 0 1 808000\nPROBE 0 1 0 1 808001\n",
            "PROBE 0 2 1 1 808001\nPROBE 0 3 0 0 808001\n",
            "OBS\nVIDEO\nAUDIO\nFORK 0\nPROBE 0 4 0 1 808000\n",
            "PROBE 1 4 0 1 808000\nRSTEP 1 0 0 128 2 3\nOBS\nSEAL\n"
        ),
        true,
    );
    assert!(rows[7].starts_with("SAMPLE 0 0 0 0 3 "));
    assert!(rows[8].starts_with("SAMPLE 0 1 0 2 3 "));
    assert!(rows[9].starts_with("SAMPLE 0 2 1 0 5 "));
    assert!(rows[10].starts_with("SAMPLE 0 3 0 0 3 "));
    assert_eq!(ram(&rows[8]), ram(&rows[10]));
    assert_ne!(ram(&rows[8]), ram(&rows[9]));
    assert_eq!(rows[4..7], rows[11..14]);
    assert_eq!(rows[14], "BRANCH 1 0 0");
    assert_eq!(rows[15], "ERR StaleBranch");
    assert!(rows[16].starts_with("SAMPLE 1 4 0 2 3 "));
    assert_eq!(ram(&rows[7]), ram(&rows[16]));
    assert_eq!(ram(&rows[7]), ram(&rows[18]));
    assert_eq!(rows[19], "RESEARCH 1 3");
}

#[test]
fn rejected_probes_preserve_the_id_and_do_not_prime_the_cache() {
    let cmd = "PROBE 0 0 0 1 8001\n";
    assert_eq!(run(cmd, false)[1], "ERR Syntax");
    let result = run(
        concat!(
            "PROBE 0 0 0 1 8001\nSAVE\nPROBE 0 1 0 1 8001\n",
            "PROBE 0 0 0 1 8030\nPROBE 0 0 0 1 8\nPROBE 0 0 0 1 +1\n",
            "PROBE 0 0 0 2 8001\nPROBE 0 0 0 1 8001\nPROBE 0 0 0 1 8001\n",
            "PROBE 0 1 0 1 80\nSEAL\n"
        ),
        true,
    );
    assert_eq!(result[1], "ERR Slot");
    assert_eq!(result[3], "ERR Sequence");
    assert_eq!(result[4..7], ["ERR Route", "ERR Route", "ERR Route"]);
    assert_eq!(result[7], "ERR Syntax");
    assert!(result[8].starts_with("SAMPLE 0 0 0 0 2 "));
    assert_eq!(result[9], "ERR Sequence");
    assert!(result[10].starts_with("SAMPLE 0 1 0 0 1 "));
    assert_eq!(result[11], "RESEARCH 0 0");
}

#[test]
fn fifo_eviction_recomputes_without_changing_the_sample() {
    let mut script = "SAVE\n".to_string();
    for i in 0..33 {
        writeln!(script, "PROBE 0 {i} 0 1 {i:02x}00").unwrap();
    }
    script.push_str("PROBE 0 33 0 1 0000\nPROBE 0 34 0 1 000001\nSEAL\n");
    let rows = run(&script, true);
    assert!(rows[35].starts_with("SAMPLE 0 33 0 0 2 "));
    assert_eq!(ram(&rows[2]), ram(&rows[35]));
    assert!(rows[36].starts_with("SAMPLE 0 34 0 1 3 "));
    assert_eq!(rows[37], "RESEARCH 0 0");
}
