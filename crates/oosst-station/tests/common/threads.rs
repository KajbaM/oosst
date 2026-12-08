//! CPU time of each thread name of a process (NFR-PERF-009, Linux `/proc`).
//! The soak, the CPU test and the thread name test include this file with
//! `#[path]`, so the other integration tests do not compile it.
#![allow(dead_code)]

use std::collections::BTreeMap;

/// The clock ticks of one second for `utime` and `stime` (`USER_HZ`).
const CLOCK_TICKS: f64 = 100.0;

/// The kind of a thread: its name without a trailing number, so
/// `sim-render-0` to `sim-render-3` give `sim-render`.
pub fn kind(name: &str) -> String {
    let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if trimmed.len() < name.len() {
        trimmed.trim_end_matches('-').to_owned()
    } else {
        name.to_owned()
    }
}

/// User plus system CPU seconds of one `/proc/<pid>/task/<tid>/stat` text.
/// The name in parentheses can hold spaces and `)`, so the fields start
/// after the last `) `.
pub fn cpu_of_stat(stat: &str) -> f64 {
    let rest = stat.rsplit(") ").next().unwrap_or_default();
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // utime and stime are fields 14 and 15 of the full line (11 and 12 here).
    let ticks = |index: usize| {
        fields
            .get(index)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    (ticks(11) + ticks(12)) / CLOCK_TICKS
}

/// The names of the threads of a process (`/proc/<pid>/task/*/comm`).
pub fn thread_names(pid: u32) -> Vec<String> {
    tasks(pid).into_iter().map(|(name, _)| name).collect()
}

/// CPU seconds and thread count of each thread kind of a process.
pub fn thread_cpu(pid: u32) -> BTreeMap<String, (f64, usize)> {
    let mut kinds = BTreeMap::new();
    for (name, cpu) in tasks(pid) {
        let entry = kinds.entry(kind(&name)).or_insert((0.0, 0));
        entry.0 += cpu;
        entry.1 += 1;
    }
    kinds
}

/// The CPU of `after` minus `before`, for the kinds of `after`.
pub fn difference(
    before: &BTreeMap<String, (f64, usize)>,
    after: &BTreeMap<String, (f64, usize)>,
) -> BTreeMap<String, (f64, usize)> {
    after
        .iter()
        .map(|(kind, (cpu, count))| {
            let earlier = before.get(kind).map_or(0.0, |(cpu, _)| *cpu);
            (kind.clone(), ((cpu - earlier).max(0.0), *count))
        })
        .collect()
}

/// One line for each kind, largest CPU first: CPU seconds, share of one
/// core over `wall_s`, thread count. Then the total thread count.
pub fn table(kinds: &BTreeMap<String, (f64, usize)>, wall_s: f64) -> String {
    let mut rows: Vec<_> = kinds.iter().collect();
    rows.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0).then(a.0.cmp(b.0)));
    let mut text = String::new();
    for (kind, (cpu, count)) in rows {
        let share = if wall_s > 0.0 { cpu / wall_s } else { 0.0 };
        text.push_str(&format!(
            "  {kind:<16} {cpu:9.1} s  {share:5.2} core  {count:3} threads\n"
        ));
    }
    let threads: usize = kinds.values().map(|(_, count)| count).sum();
    text.push_str(&format!("  {threads} threads\n"));
    text
}

fn tasks(pid: u32) -> Vec<(String, f64)> {
    let Ok(entries) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    let mut tasks = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = std::fs::read_to_string(path.join("comm")).unwrap_or_default();
        let stat = std::fs::read_to_string(path.join("stat")).unwrap_or_default();
        tasks.push((name.trim_end().to_owned(), cpu_of_stat(&stat)));
    }
    tasks.sort_by(|a, b| a.0.cmp(&b.0));
    tasks
}
