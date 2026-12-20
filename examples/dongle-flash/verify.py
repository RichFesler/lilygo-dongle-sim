#!/usr/bin/env python3
## @file verify.py
## @brief Exercise disposable S3 snapshots using independent emulator processes.
"""Run from the repository root after building the release CLI and diagnostic."""
from pathlib import Path
import os
import signal
import subprocess
import tempfile
import time
import zlib

ROOT = Path(__file__).resolve().parents[2]
FW = Path(__file__).resolve().parent / ".pio/build/flash"
BASE = [ROOT / "target/release/lilygo-dongle-sim", "--board", "t-dongle-s3",
        "--boot", "rom", "--console", "uart0", "--no-dump"]
SEED = ["--bootloader", FW / "bootloader.bin", "--ptable", FW / "partitions.bin",
        "--app", FW / "firmware.bin"]
LIMIT = ["--max-seconds", "2"]


def run(args, expected=None, reject=False):
    """Check exit status and guest output without exposing any device contents."""
    result = subprocess.run(BASE + args, capture_output=True, timeout=30)
    if result.returncode != (2 if reject else 0):
        raise RuntimeError(result.stderr.decode(errors="replace")[-1000:])
    if expected and f"PASS nvs={expected[0]} tail={expected[1]}".encode() not in result.stdout:
        raise AssertionError(f"Missing diagnostic result {expected}")


def payload(path):
    """Independently verify the envelope and return all flash bytes."""
    data = path.read_bytes()
    assert data[:8] == b"LGS3F001" and len(data) == (16 << 20) + 12
    assert zlib.crc32(data[12:]) == int.from_bytes(data[8:12], "little")
    return data[12:]


def interrupt(args, marker, sig, log):
    """Wait for a committed guest write before interrupting the process."""
    with log.open("wb") as output, subprocess.Popen(
            BASE + args, stdout=output, stderr=subprocess.STDOUT) as child:
        try:
            deadline = time.monotonic() + 15
            while marker not in log.read_bytes():
                if child.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("Firmware failed to reach the signal checkpoint")
                time.sleep(0.02)
            run(args + ["--erase-flash"], reject=True)
            child.send_signal(sig)
            assert child.wait(timeout=10) == (-sig if sig == signal.SIGKILL else 0)
        finally:
            if child.poll() is None:
                child.kill()


def verify(root):
    """Test first boot, restart, isolation, maintenance and failure paths."""
    opts = ["--flash-store", root, "--instance"]
    # Seed and resume an address-dependent image without executing its data.
    # Each 4 KiB sector has a unique index and a repeating byte ramp.
    image = root / "pattern.bin"
    pattern = b"".join(i.to_bytes(4, "little") + (bytes(range(256)) * 16)[4:]
                       for i in range(4096))
    image.write_bytes(pattern)
    sweep = opts + ["sweep", "--max-insns", "0"]
    run(sweep + ["--flash-image", image])
    run(sweep)
    assert payload(root / "sweep/flash.lgs") == pattern == image.read_bytes()
    run(opts + ["sweep", "--factory-reset"], reject=True)
    assert payload(root / "sweep/flash.lgs") == pattern
    a, b = opts + ["a"], opts + ["b"]
    path = root / "a/flash.lgs"
    for _ in range(2):
        run(SEED + LIMIT, (1, 1))
    run(a + SEED + LIMIT, (1, 1))
    run(a + LIMIT, (2, 2))
    run(a + SEED + LIMIT, (3, 3))
    before = payload(path)
    run(b + SEED + LIMIT, (1, 1))
    assert before == payload(path)
    other = payload(root / "b/flash.lgs")
    run(a + ["--factory-reset"])
    assert payload(path) == before[:0x9000] + b"\xff" * 0x6000 + before[0xf000:]
    run(a + LIMIT, (1, 4))
    if os.name == "posix":
        for count, sig in enumerate((signal.SIGINT, signal.SIGTERM, signal.SIGKILL), 2):
            interrupt(a, f"PASS nvs={count} tail={count+3}".encode(), sig, root / "guest.log")
        run(a + LIMIT, (4, 7))
        assert path.stat().st_mode & 0o077 == 0
    saved = path.read_bytes()
    for flags in (["--instance", "b", "--erase-flash"], ["--flash-mb", "8"], ["--factory-reset", "--erase-flash"],
                  ["--erase-flash"] + SEED):
        run(a + flags + LIMIT, reject=True)
    run(opts + ["../bad", "--erase-flash"], reject=True)
    run(["--factory-reset"], reject=True)
    assert path.read_bytes() == saved
    for broken in (saved[:-1], saved[:-1] + bytes([saved[-1] ^ 1])):
        path.write_bytes(broken)
        run(a + LIMIT, reject=True)
        assert path.read_bytes() == broken
    path.write_bytes(saved)
    run(a + ["--erase-flash"])
    assert payload(path) == b"\xff" * (16 << 20)
    assert payload(root / "b/flash.lgs") == other
    run(a + SEED + LIMIT, (1, 1))
    print("PASS volatile boots, restarts, instance lock and isolation, NVS reset, erase and recovery")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with Python assertions enabled")
    with tempfile.TemporaryDirectory() as directory:
        verify(Path(directory))
