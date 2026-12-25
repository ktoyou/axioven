# Measuring Axioven 1.x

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

## Axioven 1.3.0 on Linux x86_64

The 1.3.0 release candidate and verified 1.2.0 Linux download ran on the same WSL2 host with Rust 1.100.1, Z3 4.13.3 and nine repetitions. All nine workloads stayed within the review thresholds. Median check1000 time was 6.25 ms versus 6.14 ms. Median proof time was 2321 ms versus 2332 ms. These are local compiler measurements. They do not measure throughput or latency of the REST service.

## Axioven 1.2.0 on macOS arm64

The [1.2.0 measurements](../../benchmarks/v1/macos-arm64-1.2.json) use the extracted macOS release executable on the same Apple M4 host as the [1.1.0 baseline](../../benchmarks/v1/macos-arm64-1.1.json). All nine workloads stayed within the review thresholds. These local compiler measurements exclude password verification, HTTP latency and browser interaction.

| Workload | 1.1 median ms | 1.2 median ms | 1.2 p95 ms | 1.2 peak MiB |
| --- | ---: | ---: | ---: | ---: |
| checkBank | 5.65 | 5.57 | 5.92 | 4.34 |
| check1000 | 11.17 | 11.56 | 12.07 | 10.03 |
| context | 6.72 | 6.62 | 6.99 | 5.22 |
| impact | 6.83 | 6.40 | 6.76 | 5.08 |
| diff | 8.17 | 8.53 | 8.99 | 5.84 |
| interpret | 6.16 | 5.70 | 6.87 | 4.34 |
| prove | 3392.49 | 3245.74 | 3336.68 | 34.12 |
| buildNative | 248.44 | 245.06 | 246.52 | 118.42 |
| runNative | 3.67 | 3.74 | 6.47 | 1.52 |

## Axioven 1.1.0 on macOS arm64

The [raw 1.1.0 results](../../benchmarks/v1/macos-arm64-1.1.json) use the extracted macOS release executable. The [1.0.0 baseline](../../benchmarks/v1/macos-arm64-1.0.json) has the same Apple M4 host configuration, workload fingerprint, toolchain and nine repetitions. All nine workloads stayed within the review thresholds. These measurements cover the existing local workloads. They exclude model latency and network requests.

| Workload | 1.0 median ms | 1.1 median ms | 1.1 p95 ms | 1.1 peak MiB |
| --- | ---: | ---: | ---: | ---: |
| checkBank | 5.47 | 5.65 | 6.34 | 4.27 |
| check1000 | 11.49 | 11.17 | 11.48 | 10.02 |
| context | 6.54 | 6.72 | 7.34 | 5.17 |
| impact | 5.91 | 6.83 | 7.35 | 5.00 |
| diff | 8.15 | 8.17 | 8.54 | 5.88 |
| interpret | 5.36 | 6.16 | 6.78 | 4.31 |
| prove | 3227.24 | 3392.49 | 3483.36 | 34.12 |
| buildNative | 242.81 | 248.44 | 251.51 | 118.50 |
| runNative | 3.73 | 3.67 | 5.91 | 1.52 |

## Axioven 1.0.0 on macOS arm64

The [raw 1.0.0 report](../../benchmarks/v1/macos-arm64-1.0.json) and [0.9 measurements](../../benchmarks/v1/macos-arm64-0.9.json) use the same source fingerprint, an Apple M4 with 10 logical CPUs and 16 GiB RAM, Darwin 25.5.0, rustc 1.100.1, Z3 5.5.0 and Python 3.15.2. The measured release command came from the macOS distribution archive built with `python3 -B tools/build_release.py`. Each workload ran once and then nine times. Values are rounded for display.

| Workload | 0.9 median ms | 1.0 first ms | 1.0 median ms | 1.0 p95 ms | 1.0 peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| checkBank | 5.54 | 9.37 | 5.47 | 6.02 | 4.17 |
| check1000 | 12.04 | 10.89 | 11.49 | 11.85 | 9.95 |
| context | 7.20 | 7.15 | 6.54 | 6.88 | 4.94 |
| impact | 6.66 | 6.14 | 5.91 | 6.15 | 4.86 |
| diff | 8.80 | 8.31 | 8.15 | 8.63 | 5.58 |
| interpret | 5.85 | 5.64 | 5.36 | 5.58 | 4.19 |
| prove | 3390.92 | 3179.69 | 3227.24 | 3258.98 | 34.12 |
| buildNative | 252.19 | 618.08 | 242.81 | 243.95 | 118.41 |
| runNative | 4.35 | 7.74 | 3.73 | 7.05 | 1.52 |

No measured workload crossed a review threshold. The strict proof dominated elapsed time. The native compiler required the largest resident peak. Short runs include startup overhead, so these numbers should not be used to predict throughput or claim a speedup.
