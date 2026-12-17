//! `cargo xtask bench`: the docs/08 §9 budget gate (NFR-PERF-002, docs/20
//! M2, method in docs/19 §2.7).
//!
//! Runs `crates/oosst-core/benches/budgets.rs` in release, reads its JSON
//! report and checks every stage's p50/p95 against the docs/08 §9 budget
//! scaled by the calibration factor `f = t_calib / T_REF_CALIB_US`, where
//! `t_calib` is the median time of the fixed calibration kernel measured
//! interleaved with the stages on this machine. The p50 check allows
//! [`P50_MARGIN_PERCENT`] above the scaled budget; the p95 check allows no margin.
//!
//! Environment:
//! - `OOSST_BENCH_FACTOR`: use this factor instead of measuring it.
//! - `OOSST_BENCH_REF_CALIB_US`: override [`T_REF_CALIB_US`].
//! - `OOSST_BENCH_ROUNDS`: measurement rounds (default 10).
//! - `OOSST_BENCH_CPU`: pin the run to one CPU with `taskset` (Linux), which
//!   avoids migrations between core types on hybrid CPUs.

use serde_json::Value;
use std::path::Path;

/// Calibration-kernel time (p50, µs) on the docs/08 §9 reference laptop
/// (Intel i5-8250U). **Estimate** (docs/21 A-PERF-1): 195 µs measured on
/// an Intel Core Ultra 7 155H P-core, times 1.85, the approximate
/// single-thread performance ratio of the two CPUs in public aggregates
/// (Geekbench 6, Cinebench R23, PassMark single thread). Replace with a
/// measurement on the reference laptop.
pub const T_REF_CALIB_US: f64 = 360.0;

/// Margin of the p50 check above the scaled budget (NFR-PERF-002,
/// docs/19 §2.7). The ratio of a stage to the calibration kernel changes
/// with the CPU type: on the Nightly runners the p50 of a stage was up to
/// 13.6 % above its scaled budget (`track_detection` on an AMD EPYC 9V45,
/// `luma_mjpeg` on an Intel Xeon Platinum 8573C). The project owner chose
/// 15 % on 2026-12-17.
pub const P50_MARGIN_PERCENT: f64 = 15.0;

pub fn run(root: &Path) -> Result<(), String> {
    let out = root.join("target/oosst-bench/budgets.json");
    let rounds = std::env::var("OOSST_BENCH_ROUNDS").unwrap_or_else(|_| "10".into());
    let out_arg = out.to_string_lossy().into_owned();
    let bench_args = [
        "bench",
        "-p",
        "oosst-core",
        "--bench",
        "budgets",
        "--",
        "--out",
        out_arg.as_str(),
        "--rounds",
        rounds.as_str(),
    ];
    match std::env::var("OOSST_BENCH_CPU") {
        Ok(cpu) => {
            // Build first so only the measurement is pinned.
            crate::run(
                root,
                "cargo",
                &[
                    "bench",
                    "-p",
                    "oosst-core",
                    "--bench",
                    "budgets",
                    "--no-run",
                ],
            )?;
            let mut args = vec!["-c", cpu.as_str(), "cargo"];
            args.extend(bench_args);
            crate::run(root, "taskset", &args)?;
        }
        Err(_) => crate::run(root, "cargo", &bench_args)?,
    }
    let text =
        std::fs::read_to_string(&out).map_err(|e| format!("cannot read {}: {e}", out.display()))?;
    let report: Value =
        serde_json::from_str(&text).map_err(|e| format!("invalid bench report: {e}"))?;
    check(&report)
}

fn env_f64(name: &str) -> Result<Option<f64>, String> {
    match std::env::var(name) {
        Ok(value) => value
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(Some)
            .ok_or_else(|| format!("{name} must be a positive number, got {value:?}")),
        Err(_) => Ok(None),
    }
}

fn number(value: &Value, key: &str) -> Result<f64, String> {
    value[key]
        .as_f64()
        .ok_or_else(|| format!("bench report: missing number `{key}`"))
}

/// Checks the report; prints a table and returns an error naming every
/// stage over its scaled budget. The p50 budget includes [`P50_MARGIN_PERCENT`].
pub fn check(report: &Value) -> Result<(), String> {
    let calib = number(&report["calibration"], "p50_us")?;
    let reference = env_f64("OOSST_BENCH_REF_CALIB_US")?.unwrap_or(T_REF_CALIB_US);
    let (factor, source) = match env_f64("OOSST_BENCH_FACTOR")? {
        Some(f) => (f, "OOSST_BENCH_FACTOR".to_owned()),
        None => (
            calib / reference,
            format!("calibration {calib:.1} µs / reference {reference:.1} µs"),
        ),
    };
    let stages = report["stages"]
        .as_array()
        .ok_or("bench report: missing `stages`")?;
    eprintln!(
        "xtask bench: CPU {}; factor f = {factor:.3} ({source})",
        report["cpu"].as_str().unwrap_or("unknown")
    );
    eprintln!(
        "{:<32} {:>9} {:>9} {:>9} {:>9}  result",
        "stage", "p50 µs", "≤ m·f·b50", "p95 µs", "≤ f·b95"
    );
    let mut failures = Vec::new();
    for stage in stages {
        let id = stage["id"].as_str().unwrap_or("?");
        let (p50, p95) = (number(stage, "p50_us")?, number(stage, "p95_us")?);
        let (b50, b95) = (
            number(stage, "budget_p50_us")? * factor * (100.0 + P50_MARGIN_PERCENT) / 100.0,
            number(stage, "budget_p95_us")? * factor,
        );
        let ok50 = p50 <= b50;
        let ok95 = p95 <= b95;
        eprintln!(
            "{id:<32} {p50:>9.1} {b50:>9.1} {p95:>9.1} {b95:>9.1}  {}",
            match (ok50, ok95) {
                (true, true) => "ok",
                (false, true) => "OVER p50",
                (true, false) => "OVER p95",
                (false, false) => "OVER p50+p95",
            }
        );
        if !ok50 {
            failures.push(format!("{id} p50 {p50:.1} µs > {b50:.1} µs"));
        }
        if !ok95 {
            failures.push(format!("{id} p95 {p95:.1} µs > {b95:.1} µs"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "docs/08 §9 budgets exceeded (×{factor:.3}): {}",
            failures.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn report(calib: f64, p50: f64, p95: f64) -> Value {
        json!({
            "cpu": "test",
            "calibration": {"p50_us": calib},
            "stages": [{"id": "s", "budget_p50_us": 100.0, "budget_p95_us": 200.0,
                        "p50_us": p50, "p95_us": p95}]
        })
    }

    #[test]
    fn nfr_perf_002_budgets_scale_with_the_calibration_factor() {
        // Half the reference calibration time: budgets halve. The p50
        // budget 50 µs gets the 15 % margin: 57.5 µs.
        let half = T_REF_CALIB_US / 2.0;
        assert!(check(&report(half, 57.4, 100.0)).is_ok());
        let err = check(&report(half, 57.6, 100.0)).unwrap_err();
        assert!(err.contains("s p50"), "{err}");
        let err = check(&report(half, 10.0, 100.1)).unwrap_err();
        assert!(err.contains("s p95"), "{err}");
        // Twice the reference time: budgets double.
        assert!(check(&report(T_REF_CALIB_US * 2.0, 229.0, 399.0)).is_ok());
        assert!(check(&report(T_REF_CALIB_US * 2.0, 230.1, 399.0)).is_err());
        assert!(check(&json!({})).is_err());
    }

    #[test]
    fn nfr_perf_002_p50_has_the_margin_and_p95_has_none() {
        // Factor 1: the p50 budget 100 µs gets 15 %; the p95 budget 200 µs
        // gets no margin.
        let calib = T_REF_CALIB_US;
        assert!(check(&report(calib, 114.9, 200.0)).is_ok());
        let err = check(&report(calib, 115.1, 200.0)).unwrap_err();
        assert!(err.contains("s p50 115.1 µs > 115.0 µs"), "{err}");
        let err = check(&report(calib, 100.0, 200.1)).unwrap_err();
        assert!(err.contains("s p95 200.1 µs > 200.0 µs"), "{err}");
    }
}
