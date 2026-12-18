# Measuring Axioven 1.0

Use the [benchmark driver](../../tools/benchmark.py) on Linux or macOS with Python 3.9 or later, Rust, a host linker and Z3 on PATH. The tool uses real compiler processes. It needs permission to read the CPU model and memory size on macOS. Run on an idle machine with a stable power policy. Select a new output file for every run.

```sh
cargo build --locked --release -p axioven-cli
python3 -B tools/test_benchmark.py
python3 -B tools/benchmark.py --output target/first.json
python3 -B tools/benchmark.py --compare target/first.json --output target/repeat.json
```

An installed binary can be selected with `--binary`. Supply an optimized executable for full comparisons. A smoke run uses one repeat and checks command correctness only. Use `python3 -B tools/benchmark.py --smoke --binary target/debug/axioven` after a debug build.

## Workload definitions

| Name | Operation checked after timing |
| --- | --- |
| checkBank | Static checking of the verified bank |
| check1000 | Static checking of 1000 generated integer functions |
| context | Transfer context with 19 linked requirements |
| impact | Four direct or indirect dependents of Withdraw |
| diff | Two independently checked identical project directories |
| interpret | All six expected output lines of the verified bank |
| prove | Strict Z3 verification of 19 obligations, zero missing |
| buildNative | Full compiler and rustc invocation for the scalar bank, then an independent output check |
| runNative | Start the standalone native command and check its output of 80 |

## Reading a report

The [0.9 comparison input](../../benchmarks/v1/macos-arm64-0.9.json) was measured with the old executable from bc27e08. The binary SHA-256, source fingerprint and tool identities travel with each report. A local comparison requires equal host configuration, workload version, repetitions, input digest and toolchain. Use a fresh reference on a different host.

The first sample includes process startup and can benefit from previous filesystem activity. The median and nearest-rank p95 use nine subsequent processes by default. With nine samples p95 is the slowest repeat. Peak bytes use the highest wait4 resident measurement including the first sample. The OS may include descendants in its peak accounting. This does not measure total concurrent memory. Subprocess validation and reading the output file happen after timing.

The [comparison policy](../../specs/1.0/performance.md) flags a median above 1.5 times the reference plus 5 ms, or a peak above 1.25 times the reference plus 4 MiB. The tool recomputes summaries from raw samples. It records a failed comparison and exits nonzero. Repeat under controlled load and investigate before accepting a new reference. CI checks the workloads without applying workstation thresholds.
