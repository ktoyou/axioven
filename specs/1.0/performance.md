# REL-PERF-003 · Performance qualification · 1.0 · Draft

## Purpose and terms

Measure whole commands in the 1.0 profile. The first run launches a fresh process for a workload. Repeated runs also use fresh processes and can benefit from a warm filesystem cache. Do not claim that a physical disk cache has been flushed. Store monotonic wall time in milliseconds and the operating system's per-child peak resident size in bytes.

## Requirements

Run static checking on the verified bank and a generated project of 1000 functions. Query context and reverse impact, compare identical checked projects, execute the verified program, request strict proofs, compile a native command and execute it independently. Check the result of every invocation outside the timed interval. Fail if the solver, toolchain, expected evidence or executable is missing.

Save raw first and repeated samples, median, nearest-rank p95 and peak resident size. Record host, toolchain, CPU, binary identity, source fingerprint and workload version. Require at least seven repeated samples for a comparison. Reject a different workload, sample count, platform, compiler profile, solver, host configuration or toolchain. Different Axioven binary identities are expected.

Flag a workload when median wall time exceeds 1.5 times the baseline plus 5 ms, or peak resident size exceeds 1.25 times the baseline plus 4 MiB. Fail the comparison, investigate on an idle, matching host and document any justified baseline replacement. These thresholds guide release review. They are not latency guarantees for arbitrary projects.

## Acceptance and limits

Use [the driver](../../tools/benchmark.py) and [comparison tests](../../tools/test_benchmark.py). A smoke run validates commands and metrics on CI without publishing performance claims. Keep the 1.0 reference run for a named host and include a reproduction command. Physical cold start, throughput under load, total process-tree memory and external network services require separate experiments.
