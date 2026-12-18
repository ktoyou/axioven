#!/usr/bin/env python3
"""Build a distributable host executable without embedding local source paths."""
import argparse
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def prefixes(target):
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME", home / ".cargo")).resolve()
    # rustc applies the last matching prefix. Put nested paths last.
    return sorted([(home, "/build/home"), (cargo, "/build/cargo"),
                   (ROOT, "/build/axioven"), (target, "/build/target")],
                  key=lambda p: len(p[0].parts))


def build(target):
    mapping = prefixes(target)
    flags = [f"--remap-path-prefix={src}={dest}" for src, dest in mapping]
    env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    subprocess.run(["cargo", "build", "--release", "--locked", "--target-dir", target,
                    "-p", "axioven-cli"], cwd=ROOT, env=env, check=True)
    binary = target / "release/axioven"
    data = binary.read_bytes()
    if any(os.fsencode(str(src) + "/") in data for src, _ in mapping):
        raise SystemExit("Local build path in release executable")
    subprocess.run([binary, "--version", "--format", "json"], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, default=ROOT / "target/distribution")
    build(parser.parse_args().target_dir.resolve())
