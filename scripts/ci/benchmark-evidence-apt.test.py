"""Exercise strict APT updates against a signed, loopback-only fixture."""

import argparse
import collections
import contextlib
import email.utils
import gzip
import hashlib
import http.server
import os
from pathlib import Path
import subprocess
import tempfile
import threading


def sign(home, suffix, release):
    home.mkdir(mode=0o700)
    name = f"Corten APT fixture {suffix} <fixture-{suffix}@example.invalid>"
    args = ["gpg", "--batch", "--homedir", str(home)]
    try:
        subprocess.run(args + ["--pinentry-mode", "loopback", "--passphrase", "", "--quick-generate-key",
                               name, "ed25519", "sign", "1d"], check=True, capture_output=True, timeout=30)
        public = subprocess.check_output(args + ["--export", name], timeout=10)
        signed = subprocess.check_output(args + ["--clearsign"], input=release, timeout=10)
        return public, signed
    finally:
        subprocess.run(["gpgconf", "--homedir", str(home), "--kill", "gpg-agent"], check=True, timeout=10)


INDEX = "main/binary-amd64/Packages"
IN_RELEASE = "/dists/fixture/InRelease"
COMPRESSED_INDEX = f"/dists/fixture/{INDEX}.gz"


def repository(root):
    packages = (b"Package: corten-ci-apt-fixture\nVersion: 1\nArchitecture: amd64\n"
                b"Filename: pool/corten-ci-apt-fixture_1_amd64.deb\nSize: 1\n"
                b"Description: Coherent signed index fixture\n\n")
    compressed = gzip.compress(packages, mtime=0)
    date = email.utils.formatdate(usegmt=True)
    release = (f"Origin: Corten CI fixture\nLabel: Corten CI fixture\nSuite: fixture\nCodename: fixture\n"
               f"Date: {date}\nArchitectures: amd64\nComponents: main\nSHA256:\n").encode()
    for name, data in [(INDEX, packages), (f"{INDEX}.gz", compressed)]:
        release += f" {hashlib.sha256(data).hexdigest()} {len(data)} {name}\n".encode()
    public, valid = sign(root / "trusted-signing", "trusted", release)
    _, untrusted = sign(root / "other-signing", "other", release)
    keyring = root / "fixture.gpg"
    keyring.write_bytes(public)
    return keyring, valid, untrusted, packages, compressed


def run_case(root, scenario, repo, update):
    keyring, valid, untrusted, packages, compressed = repo
    hits = collections.Counter()
    stop = threading.Event()

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            hits[self.path] += 1
            if self.path == IN_RELEASE:
                if scenario == "deadline":
                    stop.wait(10)
                body = untrusted if scenario == "untrusted" else valid
            elif self.path in (COMPRESSED_INDEX, f"/dists/fixture/{INDEX}"):
                good = compressed if self.path == COMPRESSED_INDEX else packages
                bad = scenario == "persistent" or (scenario == "transient" and hits[IN_RELEASE] == 1)
                body = good + b"Wrong size" if bad else good
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            with contextlib.suppress(BrokenPipeError, ConnectionResetError):
                self.wfile.write(body)

        def log_message(self, *_):
            pass

    work = root / scenario
    for sub in ("lists/partial", "cache/archives/partial", "conf.d", "sources.d", "trusted.d"):
        (work / sub).mkdir(parents=True, exist_ok=True)
    (work / "status").touch()
    with http.server.HTTPServer(("127.0.0.1", 0), Handler) as server:
        sources = work / "sources.list"
        sources.write_text(f"deb [arch=amd64 signed-by={keyring}] http://127.0.0.1:{server.server_port} fixture main\n")
        config = work / "apt.conf"
        config.write_text(f'''Dir::Etc::parts "{work}/conf.d";
Dir::Etc::main "/dev/null";
Dir::Etc::sourcelist "{sources}";
Dir::Etc::sourceparts "{work}/sources.d";
Dir::Etc::trusted "/dev/null";
Dir::Etc::trustedparts "{work}/trusted.d";
Dir::State::status "{work}/status";
Dir::State::lists "{work}/lists";
Dir::Cache "{work}/cache";
APT::Architecture "amd64";
Acquire::Languages "none";
Acquire::http::Proxy::127.0.0.1 "DIRECT";
Acquire::https::Proxy::127.0.0.1 "DIRECT";
''')
        env = {**os.environ, "APT_CONFIG": str(config), "LC_ALL": "C"}
        if scenario == "deadline":
            # Use the real GNU timeout with a shorter deadline, but require the production argv.
            wrapper = work / "timeout"
            wrapper.write_text('''#!/bin/sh
test "$*" = "-k 5s 90s apt-get -o Acquire::Retries=5 update -qq --error-on=any" || exit 125
shift 3
exec /usr/bin/timeout -k 1s 2s "$@"
''')
            wrapper.chmod(0o700)
            env["PATH"] = f"{work}:{env['PATH']}"
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            result = subprocess.run(update, env=env, text=True, capture_output=True, timeout=30)
        finally:
            stop.set()
            server.shutdown()
            thread.join(timeout=5)
    # The index is data only. Do not fetch or install a package. Only an accepted list belongs here.
    accepted = any(file.is_file() and "_Packages" in file.name for file in (work / "lists").iterdir())
    log = result.stdout + result.stderr
    print(f"{scenario}: exit={result.returncode}, releases={hits[IN_RELEASE]}, indexes="
          f"{hits[COMPRESSED_INDEX] + hits[f'/dists/fixture/{INDEX}']}, accepted={accepted}")
    return result.returncode, accepted, hits[IN_RELEASE], log


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--helper", type=Path)
    args = options.parse_args()
    with tempfile.TemporaryDirectory(prefix="corten-signed-index-") as temp:
        root = Path(temp)
        repo = repository(root)
        update = ["sh", str(args.helper.resolve())] if args.helper else [
            "apt-get", "-o", "Acquire::Retries=5", "update", "-qq", "--error-on=any"]
        scenarios = ("transient", "persistent", "untrusted", "coherent")
        if args.helper:
            scenarios += ("deadline",)
        for scenario in scenarios:
            code, accepted, releases, log = run_case(root, scenario, repo, update)
            expect_success = scenario == "coherent" or (args.helper and scenario == "transient")
            expected_code = 0 if expect_success else 124 if scenario == "deadline" else 100
            expected_attempts = 2 if args.helper and scenario in ("transient", "persistent") else 1
            if code != expected_code or accepted != bool(expect_success) or releases != expected_attempts:
                raise AssertionError(log)
            if scenario in ("transient", "persistent") and "File has unexpected size" not in log:
                raise AssertionError("did not exercise the APT size mismatch\n" + log)
            if scenario == "untrusted" and not any(s in log for s in ("NO_PUBKEY", "Missing key", "is not signed")):
                raise AssertionError("did not exercise the archive signature check\n" + log)


if __name__ == "__main__":
    main()
