//! Timing bench of the changed-guest multi-run flow (measurement only,
//! `#[ignore]`): per-run wall time of the iso-agents scaling guests —
//! flat `const` lines and the `total = v0+...+vN` operator chains —
//! natively. Run alone:
//! `cargo test -p ts_wasm --release --features soak --lib -- --ignored bench --nocapture --test-threads=1`
//!
//! The guests mirror `iso-agents/scripts/verify-scaling.mjs` so the numbers
//! line up with the HTTP benchmark's warm changed-guest leg.

use std::fmt::Write as _;
use std::time::Instant;

use crate::host;
use crate::{FLAG_DIAGNOSTICS_JSON, run};

/// The scaling guest of `verify-scaling.mjs`: `size` flat `const` lines,
/// a function whose array literal lists them, and a `total` sum chain of
/// every `v` name (`size` terms).
fn scaling_guest(seed: usize, size: usize) -> String {
    let mut names = Vec::new();
    for i in 0..size {
        names.push(format!("v{i}_{seed}"));
        if i % 3 == 0 {
            names.push(format!("f{i}_{seed}({i}, \"{seed}\")"));
        }
    }
    let mut lines = String::new();
    for i in 0..size {
        let _ = writeln!(
            lines,
            "export const v{i}_{seed}: number = {i} * {};",
            seed + 1
        );
    }
    let vs: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with('v'))
        .cloned()
        .collect();
    let _ = write!(
        lines,
        "export function f{seed}(a: number, b: string): number {{\n  const parts: number[] = [{}];\n  let t: number = a;\n  for (const p of parts) t += p;\n  return b.length > 0 ? t : -t;\n}}\n",
        vs.join(",")
    );
    let _ = writeln!(
        lines,
        "export const total{seed}: number = {};",
        vs.join("+")
    );
    lines
}

fn tsconfig() -> String {
    // singleThreaded: the wasm host serves runs on one thread; a 4-checker
    // pool costs ~2 ms of Checker::new per run for checkers that never get
    // a file (the pool's Go semantics are unchanged: same diagnostics).
    r#"{"compilerOptions":{"strict":true,"target":"es2022","lib":["es2022"],"singleThreaded":true},"files":["/p/a.ts"]}"#.into()
}

fn world(seed: usize, size: usize) {
    host::test_host::set_files([
        ("/p/tsconfig.json".into(), tsconfig()),
        ("/p/a.ts".into(), scaling_guest(seed, size)),
    ]);
}

fn timed(label: &str, runs: usize, size: usize) {
    // Two warmups (instance + parse cache shape) that do not count.
    world(usize::MAX, size);
    let (_, reply) = run(&format!("/p\0{FLAG_DIAGNOSTICS_JSON}\0-p\0."));
    assert!(
        reply == "[]" || reply.contains("\"category\""),
        "warmup: {reply}"
    );
    let mut samples = Vec::with_capacity(runs);
    for i in 0..runs {
        world(i, size);
        let start = Instant::now();
        let (status, reply) = run(&format!("/p\0{FLAG_DIAGNOSTICS_JSON}\0-p\0."));
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(status == 0 || status == 2, "run {i}: {status} {reply}");
        samples.push(ms);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = samples[samples.len() / 2];
    println!(
        "BENCH {label}: median {median:.2} ms (min {:.2}, max {:.2}) of {runs} changed-guest runs",
        samples[0],
        samples[samples.len() - 1],
    );
}

#[test]
#[ignore = "timing bench; run alone"]
fn bench_flat30() {
    timed("flat 30 lines, no chain", 25, 30);
}

#[test]
#[ignore = "timing bench; run alone"]
fn bench_scaling30() {
    timed("scaling guest 30 (30-term chain)", 25, 30);
}

#[test]
#[ignore = "timing bench; run alone"]
fn bench_scaling300() {
    timed("scaling guest 300 (300-term chain)", 10, 300);
}

#[test]
#[ignore = "timing bench; run alone"]
fn bench_chain3000() {
    timed("scaling guest 3000 (3000-term chain)", 3, 3000);
}
