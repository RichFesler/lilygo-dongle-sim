#!/usr/bin/env python3
## @file verify.py
## @brief Boot real ESP32-S3 images against disposable loopback HTTP and TLS servers.
"""Run from the workspace root with ESP32SIM_ROM_DIR set and the CLI built."""
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import os
import shutil
import socket
import ssl
import struct
import subprocess
import tempfile
import threading
import zlib

HERE = Path(__file__).resolve().parent
BIN = HERE.parents[1] / "target/release/lilygo-dongle-sim"


def prepare(work, port):
    """Keep signing material, firmware, generated trust anchors and flash outside Git."""
    shutil.copytree(HERE / "src", work / "src")
    shutil.copy(HERE / "platformio.ini", work)

    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=work, check=True, capture_output=True)

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
            "-keyout", "ca.key", "-out", "ca.pem", "-subj", "/CN=Diagnostic CA",
            "-addext", "basicConstraints=critical,CA:TRUE")
    for name, host in (("server", "10.0.2.2"), ("wrong", "10.0.2.9")):
        openssl("req", "-newkey", "rsa:2048", "-nodes", "-keyout", name + ".key",
                "-out", "leaf.csr", "-subj", "/CN=" + host)
        (work / "ext").write_text(f"subjectAltName=IP:{host},DNS:{host}\nextendedKeyUsage=serverAuth\n")
        openssl("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
                "-CAcreateserial", "-out", name + ".pem", "-days", "1", "-extfile", "ext")
    ca = (work / "ca.pem").read_text()
    (work / "src/fixture.h").write_text(
        f'#define ENDPOINT "10.0.2.2:{port}"\nstatic const char ROOT_CA[] = R"ca({ca})ca";\n')
    subprocess.run(["pio", "run", "-d", work, "-s"], check=True)


class Handler(BaseHTTPRequestHandler):
    """Serve only the current in-memory test image. Never expose the working tree."""

    def do_GET(self):
        if self.path != "/update.bin":
            self.send_error(404)
            return
        self.server.requests += 1
        data = self.server.data
        self.send_response(200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data[:32768] if self.server.cut else data)
        except (ConnectionError, ssl.SSLError):
            pass


def boot(work, port, device, markers, image=None, tls=None, cut=False, corrupt=False,
         seed=None, size=16):
    """Stop on guest UART markers, retaining real bootloader decisions in flash."""
    fw = work / ".pio/build"
    print(f"Boot {device}, {size} MiB, payload {image}", flush=True)
    script = work / "stop.txt"
    script.write_text("".join(f"0 waituart0 50 {m}\n" for m in markers) + "0.02 stop\n")
    cmd = [BIN, "--board", "t-dongle-s3", "--boot", "rom", "--console", "uart0",
           "--flash-store", work / "devices", "--instance", device, "--flash-mb", str(size),
           "--wifi", "ssid=OtaFixture", "--net", f"nat,loopback={port}",
           "--script", script, "--max-seconds", "55", "--no-dump"]
    if seed:
        cmd += ["--bootloader", fw / seed / "bootloader.bin",
                "--ptable", fw / seed / "partitions.bin", "--app", fw / seed / "firmware.bin"]
    with HTTPServer(("127.0.0.1", port), Handler) as server:
        server.requests = 0
        server.data = bytearray((fw / image / "firmware.bin").read_bytes()) if image else bytearray()
        if corrupt:
            server.data[8192] ^= 1
        server.cut = cut
        if tls:
            ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx.load_cert_chain(work / (tls + ".pem"), work / (tls + ".key"))
            server.socket = ctx.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            result = subprocess.run(cmd, capture_output=True, timeout=180)
        finally:
            server.shutdown()
            thread.join()
        text = result.stdout.decode(errors="replace")
        print("\n".join(line for line in text.splitlines() if line.startswith(
            ("READY", "BOOT", "SELECT", "SELFTEST", "RESET", "HTTPS", "UPDATE"))), flush=True)
        if result.returncode or any(m not in text for m in markers) or b"timeout after" in result.stderr:
            raise AssertionError(text[-1500:] + result.stderr.decode(errors="replace")[-1500:])
        assert server.requests == int(bool(image) and tls != "wrong")
    return text


def read_flash(work, name, size=16):
    """Check the envelope and extract the raw flash without logging NVS bytes."""
    path = work / "devices" / name / "flash.lgs"
    if os.name == "posix":
        assert path.stat().st_mode & 0o077 == 0
    raw = path.read_bytes()
    assert raw[:8] == b"LGS3F001" and len(raw) == (size << 20) + 12
    assert zlib.crc32(raw[12:]) == int.from_bytes(raw[8:12], "little")
    return raw[12:]


def layout(table, mib):
    """Parse actual PlatformIO output, checking subtype, alignment and capacity."""
    parts = {}
    end = 0x9000
    for offset in range(0, len(table), 32):
        magic, kind, sub, start, length, raw, _ = struct.unpack_from("<HBBII16sI", table, offset)
        if magic == 0xebeb:
            break
        label = raw.rstrip(b"\0").decode()
        assert magic == 0x50aa and start >= end and length and label not in parts
        assert start % (65536 if kind == 0 else 4096) == length % 4096 == 0
        end = start + length
        assert end <= mib << 20
        parts[label] = (kind, sub, start, length)
    assert parts["nvs"] == (1, 2, 0x9000, 0x5000)
    assert parts["otadata"] == (1, 0, 0xe000, 0x2000)
    slot = {4: 0x140000, 8: 0x330000, 16: 0x640000}[mib]
    assert parts["app0"] == (0, 16, 0x10000, slot)
    assert parts["app1"] == (0, 17, 0x10000 + slot, slot)
    return parts["app1"][2]


def states(data):
    """Read sequence and image state from both independent OTA select sectors."""
    return sorted((int.from_bytes(data[p:p+4], "little"),
                   int.from_bytes(data[p+24:p+28], "little"))
                  for p in (0xe000, 0xf000) if data[p:p+4] != b"\xff" * 4)


def verify(work, port):
    """Compare guest boot reports with firmware bytes and redundant OTA records."""
    fw = work / ".pio/build"
    devices = work / "devices"

    def installed(flash, offset, image):
        expected = (fw / image / "firmware.bin").read_bytes()
        assert flash[offset:offset + len(expected)] == expected

    for mib, source, target in [(4, "small", "small-good"), (8, "medium", "medium-good"),
                                (16, "source", "bridge")]:
        table = (fw / source / "partitions.bin").read_bytes()
        offset = layout(table, mib)
        rev = 2 if mib == 16 else 3
        ready = f"READY rev={rev} config=ok"
        text = boot(work, port, source, [ready], target, seed=source, size=mib)
        assert "BOOT rev=1 slot=app0" in text and "SELECT app1" in text
        assert f"BOOT rev={rev} slot=app1 state=1" in text
        data = read_flash(work, source, mib)
        assert data[0x8000:0x8000 + len(table)] == table
        installed(data, 0x10000, source)
        installed(data, offset, target)
        assert states(data) == [(1, 2), (2, 2)]
        text = boot(work, port, source, [ready], size=mib)
        assert f"BOOT rev={rev} slot=app1 state=2" in text
        print(f"PASS {mib} MiB Arduino HTTP, boot selection and restart", flush=True)

    # Fork the same confirmed app1 into private cases. The radio stack can
    # append DHCP records to NVS. The guest checks its own key on every boot.
    base = read_flash(work, "source")
    for name, image, mode in [
        ("confirmed", "good", "valid"),
        ("rejected", "reject", "invalid"),
        ("reset", "unconfirmed", "aborted"),
        ("interrupted", "good", "cut"),
        ("corrupted", "good", "corrupt"),
        ("mismatch", "good", "wrong"),
    ]:
        shutil.copytree(devices / "source", devices / name)
        rev = 3 if mode == "valid" else 2
        ready = f"READY rev={rev} config=ok"
        signals = {"valid": [ready], "invalid": ["SELFTEST FAILED", ready],
                   "aborted": ["RESET WITHOUT CONFIRM", ready]}
        text = boot(work, port, name, signals.get(mode, ["UPDATE REJECTED"]), image,
                    "wrong" if mode == "wrong" else "server",
                    cut=mode == "cut", corrupt=mode == "corrupt")
        data = read_flash(work, name)
        assert data[:0x9000] == base[:0x9000] and data[offset:] == base[offset:]
        if mode in signals:
            assert "HTTPS result=ESP_OK" in text and "SELECT app0" in text
            trial = {"valid": 3, "invalid": 4, "aborted": 5}[mode]
            assert f"BOOT rev={trial} slot=app0 state=1" in text
            installed(data, 0x10000, image)
            assert states(data) == [(2, 2), (3, trial - 1)]
            if mode != "valid":
                assert text.count("BOOT rev=2 slot=app1 state=2") == 2
        else:
            assert "SELECT " not in text and data[0xe000:0x10000] == base[0xe000:0x10000]
            if mode == "wrong":
                assert "mbedtls_ssl_handshake returned -0x2700" in text
                assert data[0x10000:] == base[0x10000:]
            elif mode == "corrupt":
                assert "ESP_ERR_OTA_VALIDATE_FAILED" in text
            else:
                assert data[0x10000:offset] != base[0x10000:offset]
        restarted = boot(work, port, name, [ready])
        slot = "app0" if rev == 3 else "app1"
        assert f"BOOT rev={rev} slot={slot} state=2" in restarted
        assert states(read_flash(work, name)) == states(data)
        print(f"PASS ESP-IDF HTTPS {name}, configuration and restart", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with Python assertions enabled")
    with tempfile.TemporaryDirectory(prefix="dongle-ota-") as directory:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        work = Path(directory)
        prepare(work, port)
        verify(work, port)
