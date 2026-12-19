"""Run the real S3 diagnostic and validate native CLI PNG captures. Requires ImageMagick."""
from pathlib import Path
import argparse
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
FW = Path(__file__).resolve().parent / ".pio/build/dongle"
EVIDENCE = ROOT / "docs/evidence/dongle-m2"


def expected(x, y, w, h):
    if x in (0, w-1) or y in (0, h-1):
        return 0xffff
    if min(x, w-1-x) <= 8 and min(y, h-1-y) <= 8:
        return ((0xf800, 0x07e0), (0xffe0, 0x001f))[y >= h//2][x >= w//2]
    if 3 <= y <= 10 and abs(x-w//2) <= y-3 or 11 <= y <= 15 and abs(x-w//2) <= 1:
        return 0xffff
    if 5 <= x < w-5:
        if h//4 <= y < 2*h//3:
            return (0xf800, 0xffe0, 0x07e0, 0x07ff, 0x001f, 0xf81f, 0xffff, 0)[8*(x-5)//(w-10)]
        if 2*h//3+3 <= y < h-12:
            g = 31*(x-5)//(w-11)
            return g*2049 + (g*63//31)*32
    return 0x1084


def verify(path, q, light):
    rgb = subprocess.check_output(["convert", str(path), "-depth", "8", "rgb:-"])
    if len(rgb) != 480*240*3:
        raise ValueError("Expected the CLI's 3x screenshot")
    for y in range(80):
        row = bytearray()
        for x in range(160):
            # Inverse physical rotation, independent of MADCTL and controller offsets.
            u, v = ((x,y), (y,159-x), (159-x,79-y), (79-y,x))[q]
            c = expected(u, v, 80 if q%2 else 160, 160 if q%2 else 80)
            pixel = bytes(((value*light+32767)//65535)*255//limit for value,limit in
                          ((c>>11,31), ((c>>5)&63,63), (c&31,31)))
            row.extend(pixel*3)
        if rgb[y*4320:(y+1)*4320] != row*3:
            raise ValueError(f"{path.name} differs at native row {y}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", default=ROOT/"target/release/lilygo-dongle-sim")
    parser.add_argument("--capture", action="store_true", help="refresh verified orientation screenshots")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        frames = []
        for sec, marker in enumerate(["FRAME 0", "FRAME 90", "FRAME 180", "FRAME 270",
                                      "HALF", "DARK", "RESTORED", "RESET"], 1):
            path = Path(temp)/f"{sec}.png"
            result = subprocess.run([args.bin, "--board", "t-dongle-s3", "--boot", "rom",
                "--bootloader", FW/"bootloader.bin", "--ptable", FW/"partitions.bin",
                "--app", FW/"firmware.bin", "--console", "uart0", "--no-dump", "--pwm", "38",
                "--tft-png", path, "--max-seconds", str(sec)], capture_output=True, check=True)
            if marker.encode() not in result.stdout.splitlines() or b"GPIO38: 1000.000 Hz" not in result.stderr:
                raise ValueError(f"Missing firmware or LEDC marker for {marker}")
            verify(path, min(3, sec-1), {5:32767, 6:0, 8:0}.get(sec,65535))
            print(marker, "PASS")
            if sec <= 4:
                frames.append(path.read_bytes())
        if args.capture:
            EVIDENCE.mkdir(parents=True, exist_ok=True)
            for i, data in enumerate(frames):
                (EVIDENCE/f"rotation-{90*i}.png").write_bytes(data)


if __name__ == "__main__":
    main()
