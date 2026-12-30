use super::*;

#[test]
fn statistics_use_simultaneous_totals_decimal_mb_and_nearest_rank() {
    let mut samples = vec![vec![1_000_000, 14_000_000]; 20];
    samples[0] = vec![14_000_000, 1_000_000];
    samples[1] = vec![10_000_000, 10_000_001];
    samples[2] = vec![1_000_000, 15_000_000];
    let totals: Vec<u64> = samples.iter().map(|s| total(s).unwrap()).collect();
    let report = stats(&totals, 15_000_000).unwrap();
    assert_eq!(report.median, 15_000_000.);
    assert_eq!(report.p95, 16_000_000);
    assert_eq!(report.peak, 20_000_001);
    assert_eq!(report.over_count, 2);
    assert_eq!(stats(&totals, 20_000_000).unwrap().over_count, 1);
    assert_eq!(stats(&[10, 1], 20).unwrap().median, 5.5);
    assert!(stats(&[], 0).is_err());
    assert!(total(&[u64::MAX, 1]).is_err());
}

#[test]
fn reject_missing_ambiguous_or_recycled_processes() {
    assert!(pids(&["123", "123"]).is_err());
    for bad in ["0", "-1", "secret", "2.5"] {
        assert!(pids(&[bad]).is_err());
    }
    assert!(pids(&[]).is_err());
    assert!(same_process(Some(123), 124).is_err());
    assert!(same_process(None, 0).is_err());
    assert!(same_process(Some(123), 123).is_ok());
}

#[test]
fn paired_savings_use_deltas_and_require_five_pairs() {
    let pairs = [
        (110., 100.),
        (200., 180.),
        (-10., -20.),
        (50., 80.),
        (500., 400.),
    ];
    assert!(savings(&pairs[..4]).is_err());
    assert_eq!(savings(&pairs).unwrap(), 10.);
}

struct Fake(bool);
impl Source for Fake {
    fn process(&self, pid: i32) -> Result<Process> {
        if !self.0 {
            return Err("missing process");
        }
        Ok(Process {
            start: 1,
            footprint: pid as u64,
            cpu_ticks: 9,
        })
    }
    fn machine(&self) -> Result<Machine> {
        Ok(Machine {
            used_estimate: 4,
            compressed: 2,
            swap: 1,
            pressure: 0,
        })
    }
}
#[test]
fn sampler_writes_group_rows_without_pids_or_command_lines() {
    let mut out = Vec::new();
    collect(&Fake(true), "smoke", &[8, 10], &mut out).unwrap();
    let csv = String::from_utf8(out).unwrap();
    assert_eq!(csv.lines().count(), 11);
    assert!(csv
        .lines()
        .nth(1)
        .unwrap()
        .ends_with(",4,2,1,0,8,9,10,9,18"));
    assert!(csv.lines().nth(2).unwrap().ends_with(",,,,,8,9,10,9,18"));
    assert!(collect(&Fake(false), "view", &[2], Vec::new()).is_err());
    assert!(collect(&Fake(true), "blank", &[2], Vec::new()).is_err());
}
