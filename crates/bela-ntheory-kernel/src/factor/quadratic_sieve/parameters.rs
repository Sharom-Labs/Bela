//! The sieve's parameters by the size of `k*N`.

/// Bytes sieved at a time: a block stays in the first-level data cache.
pub(super) const BLOCK_SIZE: usize = 32768;

/// The parameters for one size of `k*N`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Parameters {
    /// Primes in the factor base.
    pub factor_base_size: usize,
    /// Half the sieve interval: `x` runs over `[-half_interval, half_interval)`.
    pub half_interval: usize,
    /// Large primes up to this multiple of the largest factor-base prime
    /// are kept.
    pub large_prime_multiplier: u64,
    /// The sieve reports `x` whose logarithm sum is within this many
    /// multiples of the largest prime's logarithm of the largest value.
    pub threshold_slack: f64,
}

/// `(decimal digits, factor base size, half interval, large prime
/// multiplier, threshold slack)`, interpolated in between.
const TABLE: [(f64, f64, f64, f64, f64); 15] = [
    (20.0, 100.0, 4096.0, 30.0, 1.6),
    (25.0, 150.0, 6144.0, 30.0, 1.8),
    (30.0, 220.0, 8192.0, 40.0, 2.0),
    (35.0, 320.0, 12288.0, 50.0, 2.2),
    (40.0, 450.0, 24576.0, 60.0, 2.4),
    (45.0, 700.0, 32768.0, 70.0, 2.6),
    (50.0, 1300.0, 49152.0, 80.0, 2.8),
    (55.0, 2000.0, 65536.0, 90.0, 2.7),
    (60.0, 3200.0, 65536.0, 100.0, 2.6),
    (65.0, 4800.0, 98304.0, 110.0, 2.6),
    (70.0, 7000.0, 98304.0, 120.0, 2.6),
    (75.0, 10000.0, 131072.0, 130.0, 2.6),
    (80.0, 14000.0, 131072.0, 140.0, 2.6),
    (85.0, 19000.0, 163840.0, 150.0, 2.6),
    (90.0, 25000.0, 196608.0, 160.0, 2.6),
];

/// The parameters for a `k*N` of `digits` decimal digits.
pub(super) fn for_digits(digits: f64) -> Parameters {
    let clamped = digits.clamp(TABLE[0].0, TABLE[TABLE.len() - 1].0);
    let upper = TABLE
        .iter()
        .position(|row| row.0 >= clamped)
        .unwrap_or(TABLE.len() - 1)
        .max(1);
    let (low, high) = (TABLE[upper - 1], TABLE[upper]);
    let t = (clamped - low.0) / (high.0 - low.0);
    let mix = |a: f64, b: f64| a + t * (b - a);
    let half_interval = mix(low.2, high.2) as usize;
    Parameters {
        factor_base_size: mix(low.1, high.1).round() as usize,
        // Whole cache lines, so the scan reads full words.
        half_interval: half_interval.next_multiple_of(64),
        large_prime_multiplier: mix(low.3, high.3).round() as u64,
        threshold_slack: mix(low.4, high.4),
    }
}
