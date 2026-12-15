use rae_host::{serve, Console};
use rae_nes::{diagnostic_image, load, Nes};

fn console() -> Console {
    Console(Nes::cold(load(&diagnostic_image()).unwrap()))
}

#[test]
fn wire_contract_checks_retries_release_and_seal() {
    let commands = concat!(
        "OBS\nOBS\nSTEP 0 0 0 120 120\nSTEP 1 120 128 3 5\n",
        "STEP 1 120 128 3 5\nSTEP 2 120 128 1 1\nWRITE 0 1\n",
        "OBS\nSEAL\nSTEP 2 125 128 1 1\n"
    );
    let mut bytes = Vec::new();
    serve(console(), commands.as_bytes(), &mut bytes).unwrap();
    let output = String::from_utf8(bytes).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines.len(), 10);
    assert_eq!(lines[0], "RAE/1 STEP RAM 2048");
    assert_eq!(lines[1], lines[2]);
    assert_eq!(&lines[3..6], &["OK 0 120", "OK 1 125", "OK 1 125"]);
    assert_eq!(lines[6], "ERR Stale");
    assert_eq!(lines[7], "ERR Syntax");
    let ram = lines[8].strip_prefix("RAM 125 ").unwrap();
    assert_eq!(ram.len(), 4096);
    assert_eq!(&ram[0x21 * 2..0x21 * 2 + 2], "7d");
    assert_eq!(&ram[0x42 * 2..0x42 * 2 + 2], "03");
    assert_eq!(lines[9], "VERIFIED 125");
}

#[test]
fn oversized_requests_stop_before_execution() {
    let bytes = [b'x'; 129];
    let mut reply = Vec::new();
    assert!(serve(console(), &bytes[..], &mut reply).is_err());
    assert_eq!(reply, b"RAE/1 STEP RAM 2048\n");
}

#[test]
fn read_only_video_and_no_forks_in_formal_mode() {
    let input = b"VIDEO\nSAVE\nFORK 0\nSTEP 0 0 1 1 1\nVIDEO\nVIDEO\nSEAL\n";
    let mut out = Vec::new();
    serve(console(), &input[..], &mut out).unwrap();
    let output = String::from_utf8(out).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines[1], "ERR NoFrame");
    assert_eq!(lines[2], "ERR Syntax");
    assert_eq!(lines[3], "ERR Syntax");
    assert_eq!(lines[5], lines[6]);
    assert_eq!(
        lines[5].strip_prefix("VIDEO 1 256 240 ").unwrap().len(),
        61440
    );
    assert_eq!(lines[7], "VERIFIED 1");
}

#[test]
fn forks_preserve_the_saved_prefix_and_reject_old_actions() {
    let input = concat!(
        "RSTEP 0 0 0 0 2 2\nSAVE\nRSTEP 0 1 2 128 3 3\nOBS\n",
        "FORK 0\nRSTEP 0 1 2 128 3 3\nRSTEP 1 1 2 0 3 3\nOBS\n",
        "FORK 0\nRSTEP 2 1 2 128 3 3\nOBS\nSEAL\n"
    );
    let mut out = Vec::new();
    rae_host::serve_mode(console(), input.as_bytes(), &mut out, true).unwrap();
    let output = String::from_utf8(out).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines[0], "RAE/1 RESEARCH RAM 2048");
    assert_eq!(lines[2], "SAVED 0 2");
    assert_eq!(lines[5], "BRANCH 1 2 1");
    assert_eq!(lines[6], "ERR StaleBranch");
    assert_ne!(lines[4], lines[8]);
    assert_eq!(lines[4], lines[11]);
    assert_eq!(lines[12], "RESEARCH 2 5");
}
