//! Optional in-order profiling shared by the numerical vector harnesses.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub struct VectorTimings {
    label: &'static str,
    enabled: bool,
    cases: Vec<(Duration, usize, &'static str)>,
}

impl VectorTimings {
    pub fn new(label: &'static str) -> Self {
        Self {
            label,
            enabled: std::env::var_os("BELA_MP_VECTOR_TIMINGS").is_some(),
            cases: Vec::new(),
        }
    }

    pub fn start(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }

    pub fn record(&mut self, start: Option<Instant>, line: usize, source: &'static str) {
        if let Some(start) = start {
            self.cases.push((start.elapsed(), line, source));
        }
    }

    pub fn report(mut self) {
        if !self.enabled {
            return;
        }
        let mut groups = BTreeMap::new();
        for (elapsed, _, source) in &self.cases {
            let mut parts = source.split(' ');
            let key = (parts.next().unwrap(), parts.next().unwrap());
            let entry = groups.entry(key).or_insert((Duration::ZERO, 0));
            entry.0 += *elapsed;
            entry.1 += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(_, (elapsed, _))| std::cmp::Reverse(*elapsed));
        eprintln!(
            "\n{}: slowest 30 operation/precision groups ({} cases):",
            self.label,
            self.cases.len()
        );
        for ((op, prec), (elapsed, count)) in groups.into_iter().take(30) {
            eprintln!(
                "{:9.4}s {count:6} cases  {op} prec={prec}",
                elapsed.as_secs_f64()
            );
        }
        self.cases
            .sort_by_key(|(elapsed, _, _)| std::cmp::Reverse(*elapsed));
        eprintln!(
            "\n{}: slowest 30 individual vectors (data file line numbers):",
            self.label
        );
        for (elapsed, line, source) in self.cases.into_iter().take(30) {
            let preview: String = source.chars().take(160).collect();
            eprintln!("{:9.4}s line {line:6}  {preview}", elapsed.as_secs_f64());
        }
    }
}
