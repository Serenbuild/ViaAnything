//! Standalone benchmark helper. Never linked into either prototype.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod darwin;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, &'static str>;

fn median(v: &[f64]) -> Result<f64> {
    if v.is_empty() || v.iter().any(|x| !x.is_finite()) {
        return Err("missing or invalid measurement");
    }
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    Ok(v[(v.len() - 1) / 2] * 0.5 + v[v.len() / 2] * 0.5)
}

fn savings(pairs: &[(f64, f64)]) -> Result<f64> {
    if pairs.len() < 5 {
        return Err("at least five alternating pairs required");
    }
    median(&pairs.iter().map(|(a, b)| a - b).collect::<Vec<_>>())
}

fn compare(args: &[&str]) -> Result<()> {
    let mut pairs = Vec::new();
    let mut noise = Vec::new();
    for arg in args {
        let fields: Vec<_> = arg.split(',').collect();
        let [control, candidate, blank] = fields.as_slice() else {
            return Err("expected control_delta,candidate_delta,blank_delta in MB");
        };
        let parse = |s: &str| s.parse::<f64>().map_err(|_| "invalid MB");
        pairs.push((parse(control)?, parse(candidate)?));
        noise.push(parse(blank)?.abs());
    }
    let difference = savings(&pairs)?;
    let blank = median(&noise)?;
    println!("paired_savings_MB={difference:.6} median_absolute_blank_MB={blank:.6}");
    if difference.abs() <= blank {
        println!("inconclusive: repeat");
    }
    Ok(())
}

fn pids(args: &[&str]) -> Result<Vec<i32>> {
    if args.is_empty() {
        return Err("expected one or more product PIDs");
    }
    let mut ids = Vec::new();
    for arg in args {
        let id = arg.parse().map_err(|_| "invalid PID")?;
        if id <= 0 || ids.contains(&id) {
            return Err("invalid or duplicate PID");
        }
        ids.push(id);
    }
    Ok(ids)
}

fn same_process(old: Option<u64>, current: u64) -> Result<()> {
    if current == 0 || old.is_some_and(|start| start != current) {
        Err("invalid or reused PID")
    } else {
        Ok(())
    }
}

fn total(values: &[u64]) -> Result<u64> {
    values
        .iter()
        .try_fold(0u64, |a, b| a.checked_add(*b).ok_or("byte count overflow"))
}

struct Stats {
    median: f64,
    p95: u64,
    peak: u64,
    over_count: usize,
}

fn stats(values: &[u64], limit: u64) -> Result<Stats> {
    let mut ordered = values.to_vec();
    ordered.sort_unstable();
    let n = ordered.len();
    let peak = *ordered.last().ok_or("no observations")?;
    Ok(Stats {
        median: (ordered[(n - 1) / 2] as f64 + ordered[n / 2] as f64) / 2.,
        p95: ordered[(n * 95).div_ceil(100) - 1],
        peak,
        over_count: values.iter().filter(|v| **v > limit).count(),
    })
}

struct Process {
    start: u64,
    footprint: u64,
    cpu_ticks: u64,
}

struct Machine {
    used_estimate: u64,
    compressed: u64,
    swap: u64,
    pressure: u32,
}

trait Source {
    fn process(&self, pid: i32) -> Result<Process>;
    fn machine(&self) -> Result<Machine>;
}

fn collect(
    source: &impl Source,
    mode: &str,
    ids: &[i32],
    mut out: impl std::io::Write,
) -> Result<()> {
    use std::time::{Duration, Instant};
    let (duration, interval, limit) = match mode {
        "blank" if ids.is_empty() => (180, 5000, None),
        "background" => (600, 100, Some(15_000_000u64)),
        "view" => (600, 100, Some(20_000_000)),
        "close" => (30, 100, Some(15_000_000)),
        "smoke" => (1, 100, None),
        _ => return Err("expected blank, background, view, close or smoke"),
    };
    let count = duration * 1000 / interval;
    let mut starts = vec![None; ids.len()];
    let mut totals = Vec::with_capacity(count);
    let mut used = Vec::new();
    write!(
        out,
        "elapsed_ms,used_estimate_B,compressed_B,swap_B,pressure"
    )
    .map_err(|_| "write failed")?;
    for i in 1..=ids.len() {
        write!(out, ",footprint_{i}_B,cpu_{i}_ticks").map_err(|_| "write failed")?;
    }
    writeln!(out, ",total_B").map_err(|_| "write failed")?;
    let start = Instant::now();
    for i in 0..count {
        let target = Duration::from_millis((i * interval) as u64);
        std::thread::sleep(target.saturating_sub(start.elapsed()));
        let elapsed = start.elapsed().as_millis();
        if elapsed >= target.as_millis() + interval as u128 {
            return Err("sampling gap; discard this run");
        }
        let mut row = elapsed.to_string();
        if i * interval % 5000 == 0 {
            let m = source.machine()?;
            used.push(m.used_estimate);
            row.push_str(&format!(
                ",{},{},{},{}",
                m.used_estimate, m.compressed, m.swap, m.pressure
            ));
        } else {
            row.push_str(",,,,");
        }
        let mut values = Vec::with_capacity(ids.len());
        for (pid, previous) in ids.iter().zip(&mut starts) {
            let p = source.process(*pid)?;
            same_process(*previous, p.start)?;
            *previous = Some(p.start);
            row.push_str(&format!(",{},{}", p.footprint, p.cpu_ticks));
            values.push(p.footprint);
        }
        let bytes = total(&values)?;
        totals.push(bytes);
        writeln!(out, "{row},{bytes}").map_err(|_| "write failed")?;
    }
    std::thread::sleep(Duration::from_secs(duration as u64).saturating_sub(start.elapsed()));
    out.flush().map_err(|_| "flush failed")?;
    let mb = 1_000_000.;
    if let Some(limit) = limit {
        let s = stats(&totals, limit)?;
        eprintln!(
            "median_MB={:.6} p95_MB={:.6} peak_MB={:.6} excess_MB={:.6} estimated_over_ms={}",
            s.median / mb,
            s.p95 as f64 / mb,
            s.peak as f64 / mb,
            s.peak.saturating_sub(limit) as f64 / mb,
            s.over_count * interval
        );
    }
    eprintln!(
        "complete mode={mode} samples={count} machine_samples={} machine_median_estimate_MB={:.6}",
        used.len(),
        stats(&used, 0)?.median / mb
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["compare", pairs @ ..] => compare(pairs),
        [mode, rest @ ..] => {
            let ids = if *mode == "blank" && rest.is_empty() {
                vec![]
            } else {
                pids(rest)?
            };
            let source = platform()?;
            collect(&source, mode, &ids, std::io::stdout().lock())
        }
        _ => Err("expected a measurement mode or compare"),
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn platform() -> Result<impl Source> {
    darwin::Sampler::new()
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn platform() -> Result<impl Source> {
    struct Unsupported;
    impl Source for Unsupported {
        fn process(&self, _: i32) -> Result<Process> {
            unreachable!()
        }
        fn machine(&self) -> Result<Machine> {
            unreachable!()
        }
    }
    Err::<Unsupported, _>("sampling requires native Apple Silicon macOS 14+")
}
