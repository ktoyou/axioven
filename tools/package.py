#!/usr/bin/env python3
"""Assemble the host CLI and optional VSIX. Never fetch, sign or publish."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import subprocess
import tarfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = re.search(r'^version = "([^"]+)"$', (ROOT / "Cargo.toml").read_text(), re.M)[1]
HOSTS = {("Darwin", "arm64"): "macos-arm64", ("Linux", "x86_64"): "linux-x86_64"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def safe(name):
    parts = name.split("/")
    return "\\" not in name and ":" not in name and all(
        p not in {"", ".", "..", ".git"} and p.isprintable() for p in parts)


def samples():
    listing = subprocess.check_output(["git", "ls-files", "-z", "--", "examples"], cwd=ROOT)
    files = {}
    for entry in listing.split(b"\0"):
        if not entry:
            continue
        name = entry.decode()
        path = ROOT / name
        require(safe(name) and path.resolve() == path and path.is_file(), "Invalid example path")
        relative = PurePosixPath(name)
        prose = (len(relative.parts) >= 4 and relative.parts[2] == "specs"
                 and relative.name.endswith(".spec.md"))
        if path.suffix == ".axv" or path.name == "axioven.toml" or prose:
            files[name] = path.read_bytes()
    require("examples/verified/axioven.toml" in files, "Missing verification example")
    return files


def contents(binary):
    host = HOSTS.get((platform.system(), platform.machine()))
    require(host, "Unqualified host platform")
    program = binary.read_bytes()
    require(not any(os.fsencode(str(p) + "/") in program for p in (ROOT, Path.home(), binary.parent)),
            "Build with tools/build_release.py to remove local paths")
    version = json.loads(subprocess.check_output(
        [binary, "--version", "--format", "json"], timeout=15))
    require(version["name"] == "axioven" and version["version"] == VERSION
            and version["languageVersion"] == version["reportVersion"] == 1,
            "Unexpected CLI version or report schema")
    release = dict(version, host=host, executableSha256=sha(program),
                   lockSha256=sha((ROOT / "Cargo.lock").read_bytes()))
    files = samples()
    files["bin/axioven"] = program
    files["LICENSE"] = (ROOT / "LICENSE").read_bytes()
    files["release.json"] = (json.dumps(release, indent=2, sort_keys=True) + "\n").encode()
    files["README.md"] = (f"# Axioven {VERSION} for {host}\n\n"
        "Verify SHA256SUMS before extracting. Run these commands from this directory.\n\n"
        "```sh\nbin/axioven --version\ncd examples/verified\n"
        "../../bin/axioven check --with-markdown\n../../bin/axioven test\n../../bin/axioven run\n```\n\n"
        "For a local task API, start from the extracted root.\n\n"
        "```sh\ncd examples/rest\n../../bin/axioven rest check\n"
        "../../bin/axioven rest serve 127.0.0.1:8080\n```\n\n"
        "Z3 on PATH enables optional proofs. Native builds require rustc and a host linker. "
        "Only run trusted applications. Only web serve supports local cookie sessions. Other demo listeners have no authentication.\n\n"
        "[Language and tools](https://github.com/ktoyou/axioven)\n").encode()
    return f"axioven-{VERSION}-{host}", files


def archive(root, files):
    result = io.BytesIO()
    with gzip.GzipFile(fileobj=result, mode="wb", filename="", mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode="w", format=tarfile.PAX_FORMAT) as tar:
            for name, data in sorted(files.items()):
                require(safe(name) and safe(root), "Invalid archive member")
                info = tarfile.TarInfo(f"{root}/{name}")
                info.mode = 0o755 if name == "bin/axioven" else 0o644
                info.size = len(data)
                info.mtime = 0
                tar.addfile(info, io.BytesIO(data))
    return result.getvalue()


def verify(payload, root, files):
    with tarfile.open(fileobj=io.BytesIO(payload), mode="r:gz") as tar:
        require(tar.getnames() == [f"{root}/{n}" for n in sorted(files)], "Unexpected file list")
        for entry in tar:
            name = entry.name.split("/", 1)[1]
            require(entry.isfile() and entry.mode == (0o755 if name == "bin/axioven" else 0o644),
                    "Unexpected mode or link")
            require(tar.extractfile(entry).read() == files[name], "Archive contents changed")


def editor(source):
    """Normalize our unsigned local VSIX while preserving all extension bytes."""
    output = io.BytesIO()
    with zipfile.ZipFile(source) as bundle, zipfile.ZipFile(output, "w") as dest:
        names = bundle.namelist()
        require(len(set(names)) == len(names), "Repeated VSIX entry")
        for name in names:
            path = PurePosixPath(name)
            require(safe(name) and (name.startswith("extension/") or
                    name in {"extension.vsixmanifest", "[Content_Types].xml"})
                    and name not in ("extension/test", "extension/target")
                    and not name.startswith(("extension/test/", "extension/target/", "extension/.vscode/"))
                    and path.name not in {"axioven", "axioven.exe", ".DS_Store"}
                    and path.suffix not in {".axv", ".vsix", ".node", ".dylib", ".so", ".exe"},
                    "Unexpected VSIX member")
        required = {"extension.vsixmanifest", "[Content_Types].xml", "extension/package.json",
                    "extension/extension.cjs", "extension/node_modules/vscode-languageclient/node.js"}
        require(required <= set(names), "Incomplete VSIX")
        package = json.loads(bundle.read("extension/package.json"))
        ident = ET.fromstring(bundle.read("extension.vsixmanifest")).find(".//{*}Identity")
        require(ident is not None and ident.get("Version") == package["version"] == VERSION
                and ident.get("Id") == package["name"] == "axioven"
                and ident.get("Publisher") == package["publisher"] == "ktoyou",
                "VSIX version or identity mismatch")
        for name in sorted(names):
            meta = zipfile.ZipInfo(name)
            meta.create_system = 3
            meta.external_attr = 0o100644 << 16
            dest.writestr(meta, bundle.read(name), compress_type=zipfile.ZIP_DEFLATED)
    return output.getvalue()


def assemble(binary, vsix, target):
    root, files = contents(binary)
    data = archive(root, files)
    verify(data, root, files)
    items = {root + ".tar.gz": data}
    if vsix:
        items[f"axioven-{VERSION}.vsix"] = editor(vsix)
    target.mkdir(parents=True, exist_ok=False)
    for name, payload in items.items():
        with (target / name).open("xb") as file:
            file.write(payload)
    checksums = "".join(f"{sha(v)}  {k}\n" for k, v in items.items())
    with (target / "SHA256SUMS").open("x") as file:
        file.write(checksums)
    print(checksums, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/distribution/release/axioven")
    parser.add_argument("--vsix", type=Path)
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    assemble(args.binary.resolve(), args.vsix, args.output_dir)
