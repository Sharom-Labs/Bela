// ---------------------------------------------------------------------------
// Precision

/// `prec_to_dps(n)`: `max(1, int(round(int(n)/3.3219280948873626)-1))`.
pub fn prec_to_dps(n: i64) -> i64 {
    1.max(((n as f64) / 3.321_928_094_887_362_6).round_ties_even() as i64 - 1)
}

/// `dps_to_prec(n)`: `max(1, int(round((int(n)+1)*3.3219280948873626)))`.
pub fn dps_to_prec(n: i64) -> i64 {
    1.max((((n + 1) as f64) * 3.321_928_094_887_362_6).round_ties_even() as i64)
}

/// `repr_dps(n)`: the decimal digits that round-trip `n` bits.
pub fn repr_dps(n: i64) -> i64 {
    let dps = prec_to_dps(n);
    if dps == 15 {
        return 17;
    }
    dps + 3
}
