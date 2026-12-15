"""Optional black-box regression against two pinned third-party test cartridges."""
import hashlib
from pathlib import Path
import subprocess
import sys

HOST = Path("target/release/rae-host")
HASHES = {
    "Square": "a9193cf7ffa0d0efbaab298cf618f3f506c8e3c4b46b2b81a2e1cf19391819a6",
    "Noise": "8dadfd29f0b2a90b82ef346ac0c52f1a32630b462297c7b7a3ab7ee60019a66e",
}

def capture(rom, keys):
    scripts = ["ROUTE 0 0 " + "00"*40, "OBS", "VIDEO"]
    for i, mask in enumerate(keys, 40):
        scripts.extend([f"ROUTE {i} {i} {mask:02x}", "OBS", "VIDEO", "AUDIO"])
    scripts.extend(["EVENTS", "EVENTS", "SEAL"])
    result = subprocess.run([HOST, "--rom", rom], input="\n".join(scripts)+"\n",
                            capture_output=True, text=True, timeout=20)
    lines = result.stdout.splitlines()
    assert result.returncode == 0 and lines[-1] == f"VERIFIED {40+len(keys)}", (result.stderr, [s[:50] for s in lines[-5:]])
    ram = [bytes.fromhex(line.split()[-1]) for line in lines if line.startswith("RAM ")]
    screen = [line.split()[-1] for line in lines if line.startswith("VIDEO ")]
    audio = [bytes.fromhex(line.split()[-1]) for line in lines if line.startswith("AUDIO ")]
    assert len(ram) == len(screen) == len(keys)+1 and len(audio) == len(keys)
    assert lines[-3] == lines[-2]
    tag, n, *rows = lines[-2].split()
    assert tag == "EVENTS" and int(n) == len(rows) == 40 + len(keys)
    for i, row in enumerate(rows[40:]):
        changed = lambda v: sum(a != b for a, b in zip(v[i], v[i+1]))
        active = sum(audio[i][j:j+2] != bytes(2) for j in range(0, len(audio[i]), 2))
        assert row == f"{changed(ram)},{changed(screen)},{active}"
    return ram, screen, audio

for name, sha in HASHES.items():
    rom = Path(sys.argv[1]) / "players" / f"NES_APUTest_{name}Player.nes"
    assert hashlib.sha256(rom.read_bytes()).hexdigest() == sha
    controls = [128,0,0,0,16,0,0,0,0,0,0,0,32,0,0,0]
    idle = capture(rom, [0]*len(controls))
    actual = capture(rom, controls)
    assert capture(rom, controls) == actual
    ram, screen, audio = actual
    changes = [sum(a != b for a, b in zip(r, s)) for r, s in zip(idle, actual)]
    assert len(set(screen[0])) > 1 and all(changes)
    assert all(not any(row) for row in audio[:4] + audio[-3:])
    assert all(any(row) for row in audio[5:12])
    print("External passed:", name, "RAM, video, audio differences", changes,
          "and repeated observations match")
