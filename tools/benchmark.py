#!/usr/bin/env python3
"""Measure a fixed CLI workload on macOS or Linux. No third-party modules."""
import argparse
import datetime
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import signal
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
VERIFIED = ROOT / "examples/verified"
BANK = ROOT / "examples/bank"
SCALE = "".join(f"fn item{i}(n: Int) -> Int {{ return n + {i}; }}\n" for i in range(1000))
EXPECTED = "80.25\n80.25\n80.00\n5.25\n80.00\n9223372036854.77\n"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def command(*args):
    return subprocess.check_output(args, text=True, timeout=30).strip()


def host():
    if sys.platform == "darwin":
        cpu = command("/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string")
        memory = int(command("/usr/sbin/sysctl", "-n", "hw.memsize"))
    elif sys.platform.startswith("linux"):
        cpu = next((line.split(":", 1)[1].strip()
                    for line in Path("/proc/cpuinfo").read_text().splitlines()
                    if line.startswith("model name")), platform.machine())
        memory = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    else:
        raise ValueError("This benchmark requires Linux or macOS")
    return dict(os=platform.system(), kernel=platform.release(), arch=platform.machine(),
                cpu=cpu, logicalCpus=os.cpu_count(), memoryBytes=memory,
                rustc=command("rustc", "--version"), z3=command("z3", "--version"),
                python=platform.python_version())


def inputs():
    digest = hashlib.sha256(SCALE.encode())
    for project in [BANK, VERIFIED]:
        for file in sorted([project / "axioven.toml", *project.glob("src/**/*.axv"),
                            *project.glob("specs/**/*.axv")]):
            digest.update(str(file.relative_to(ROOT)).encode() + b"\0")
            digest.update(hashlib.sha256(file.read_bytes()).digest())
    return digest.hexdigest()


def expired(*_):
    raise TimeoutError("Command exceeded 120 seconds")


def measure(cwd, args):
    # A real file avoids pipe backpressure. wait4 observes this child only.
    with tempfile.TemporaryFile() as output, tempfile.TemporaryFile() as errors:
        start = time.perf_counter_ns()
        with subprocess.Popen(args, cwd=cwd, stdin=subprocess.DEVNULL,
                              stdout=output, stderr=errors) as child:
            signal.alarm(120)
            try:
                _, status, usage = os.wait4(child.pid, 0)
                child.returncode = os.waitstatus_to_exitcode(status)
            except BaseException:
                child.kill()
                raise
            finally:
                signal.alarm(0)
            elapsed = time.perf_counter_ns() - start
        errors.seek(0)
        error = errors.read(1000).decode(errors="replace")
        require(child.returncode == 0 and not error, f"{args} failed: {error}")
        output.seek(0)
        rss = usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
        require(rss > 0 and elapsed > 0, "Missing process metrics")
        return {"ms": round(elapsed / 1e6, 6), "rssBytes": rss}, output.read().decode()


def summary(samples):
    repeated = sorted(r["ms"] for r in samples["repeated"])
    require(repeated and all(math.isfinite(x) and x > 0 for x in [samples["first"]["ms"], *repeated]),
            "Invalid timing samples")
    peaks = [s["rssBytes"] for s in [samples["first"], *samples["repeated"]]]
    require(all(isinstance(x, int) and x > 0 for x in peaks), "Invalid RSS")
    return dict(medianMs=statistics.median(repeated),
                p95Ms=repeated[math.ceil(0.95 * len(repeated)) - 1], peakBytes=max(peaks))


def compare(old, new):
    for field in ("suiteVersion", "inputsSha256", "host", "profile", "repetitions"):
        require(old[field] == new[field], f"Incompatible {field}")
    require(new["profile"] == "release" and new["repetitions"] >= 7,
            "Comparisons require at least seven release repetitions")
    require(old["workloads"].keys() == new["workloads"].keys() and new["workloads"],
            "Workload set changed")
    failures = []
    for name in new["workloads"]:
        pair = [r["workloads"][name] for r in (old, new)]
        require(all(len(s["repeated"]) == new["repetitions"] for s in pair),
                f"{name} sample count mismatch")
        before, after = map(summary, pair)
        if after["medianMs"] > before["medianMs"] * 1.5 + 5:
            failures.append(name + " median time")
        if after["peakBytes"] > before["peakBytes"] * 1.25 + 4 * 1024 * 1024:
            failures.append(name + " peak RSS")
    return failures


def run(binary, repetitions, smoke):
    result = dict(suiteVersion=1, inputsSha256=inputs(), host=host(),
                  profile="smoke" if smoke else "release", repetitions=repetitions,
                  executableSha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                  version=command(binary, "--version"), workloads={},
                  measuredAt=datetime.datetime.now(datetime.timezone.utc).isoformat())
    with tempfile.TemporaryDirectory(prefix="axioven-bench-") as tmp:
        scale = Path(tmp)
        (scale / "src").mkdir()
        (scale / "axioven.toml").write_text("")
        (scale / "src/scale.axv").write_text(SCALE)
        symbols = json.loads(command_in(scale, binary, "agent", "graph"))["symbols"]
        require(len(symbols) == 1000, "Invalid generated workload")

        def bench(name, cwd, args, valid):
            samples = []
            for n in range(repetitions + 1):
                cmd = args(n) if callable(args) else [binary, *args]
                sample, text = measure(cwd, cmd)
                require(valid(text), f"Unexpected result for {name}")
                samples.append(sample)
            row = dict(first=samples[0], repeated=samples[1:])
            row.update(summary(row))
            result["workloads"][name] = row

        for name, folder in (("checkBank", VERIFIED), ("check1000", scale)):
            bench(name, folder, ["check", "--format", "json"],
                  lambda s: json.loads(s)["status"] == "StaticChecked")
        bench("context", VERIFIED, ["agent", "context", "--symbol", "bank.api.Transfer"],
              lambda s: len(json.loads(s)["requirements"]) == 19)
        bench("impact", VERIFIED, ["agent", "impact", "--symbol", "bank.api.Withdraw"],
              lambda s: {x["id"] for x in json.loads(s)["dependents"]} ==
              {"app.main", "app.tryTransfer", "app.tryWithdraw", "bank.api.Transfer"})
        bench("diff", VERIFIED, ["spec", "diff", "--against", "."],
              lambda s: json.loads(s)["status"] == "Unchanged")
        bench("interpret", VERIFIED, ["run"], lambda s: s == EXPECTED)
        bench("prove", VERIFIED, ["verify", "--solver", "z3", "--strict", "--format", "json"],
              lambda s: json.loads(s)["proven"] == 19 and json.loads(s)["missingProofs"] == 0)
        bench("buildNative", BANK,
              lambda n: [binary, "build", "--output", scale / f"bank{n}", "--format", "json"],
              lambda s: json.loads(s)["status"] == "Built")
        for n in range(repetitions + 1):
            require(command_in(scale, scale / f"bank{n}") == "80\n", "Invalid native output")
        bench("runNative", scale, lambda _: [scale / "bank0"], lambda s: s == "80\n")
    return result


def command_in(cwd, *args):
    return subprocess.check_output(args, cwd=cwd, text=True, timeout=30)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/axioven")
    parser.add_argument("--samples", type=int, default=9)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    require(7 <= args.samples <= 100, "Use 7 to 100 repeated samples")
    require(not (args.smoke and args.compare), "Smoke runs are not comparable")
    require(not args.output or not args.output.exists(), "Use a new report path")
    require(args.smoke or args.binary.resolve().parent != ROOT / "target/debug",
            "Use the optimized binary for a release comparison")
    baseline = json.loads(args.compare.read_text()) if args.compare else None
    signal.signal(signal.SIGALRM, expired)
    data = run(args.binary.resolve(), 1 if args.smoke else args.samples, args.smoke)
    failures = compare(baseline, data) if baseline is not None else []
    if baseline is not None:
        data["comparison"] = dict(baselineSha256=baseline["executableSha256"], failures=failures)
    payload = json.dumps(data, indent=2, allow_nan=False) + "\n"
    if args.output:
        with args.output.open("x") as f:
            f.write(payload)
        for name, row in data["workloads"].items():
            print(f"{name:14s} {row['medianMs']:9.3f} ms  {row['peakBytes']/1048576:7.2f} MiB")
    else:
        print(payload, end="")
    if failures:
        raise SystemExit("Investigate regressions in " + ", ".join(failures))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as err:
        raise SystemExit(str(err)) from err
