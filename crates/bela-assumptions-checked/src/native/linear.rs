//! Resource-bounded exact Fourier–Motzkin elimination. Search is untrusted:
//! consumers replay only a rational model and a nonnegative Farkas sum.
use super::{Linear, Q, bounded, polarity, rational};
use std::collections::BTreeMap;

pub(super) const VARIABLES: usize = 8;
pub(super) const PREMISES: usize = 48;
const ROWS: usize = 2048;
const PAIRS: usize = 24_000;

#[derive(Clone)]
struct Row {
    inequality: Linear,
    weights: Vec<Q>,
}

enum Projection {
    Contradiction(Vec<Q>),
    Feasible(Vec<Q>),
    Range(Vec<Row>),
}

/// Normalize by a *positive* factor. For identical normal vectors retain
/// only the strongest bound (strict wins ties), with its own provenance.
fn insert(rows: &mut BTreeMap<Vec<Q>, Row>, mut row: Row) -> Option<Option<Vec<Q>>> {
    let r = &mut row.inequality;
    let zero = rational(0);
    let Some(first) = r.coefficients.iter().find(|q| **q != zero) else {
        return Some(
            (r.constant > zero || (r.constant == zero && r.strict)).then_some(row.weights),
        );
    };
    let scale = if first < &zero { -first } else { first.clone() };
    r.coefficients
        .iter_mut()
        .chain([&mut r.constant])
        .chain(&mut row.weights)
        .for_each(|q| *q /= &scale);
    if !r
        .coefficients
        .iter()
        .chain([&r.constant])
        .chain(&row.weights)
        .all(bounded)
    {
        return None;
    }
    let key = r.coefficients.clone();
    if rows.get(&key).is_none_or(|old| {
        r.constant > old.inequality.constant
            || (r.constant == old.inequality.constant && r.strict && !old.inequality.strict)
    }) {
        rows.insert(key, row);
    }
    (rows.len() <= ROWS).then_some(None)
}

fn eliminate(input: &[Linear], n: usize, retain_last: bool) -> Option<Projection> {
    let zero = rational(0);
    let mut rows = BTreeMap::new();
    for (i, inequality) in input.iter().enumerate() {
        let mut weights = vec![zero.clone(); input.len()];
        weights[i] = rational(1);
        if let Some(w) = insert(
            &mut rows,
            Row {
                inequality: inequality.clone(),
                weights,
            },
        )? {
            return Some(Projection::Contradiction(w));
        }
    }
    let mut steps: Vec<(usize, Vec<Linear>)> = Vec::with_capacity(n);
    let mut columns: Vec<_> = (0..n - usize::from(retain_last)).collect();
    let mut budget = PAIRS;
    while !columns.is_empty() {
        // Minimize the immediate cross product. Stable tie order makes
        // certificates independent of hash seeds and thread scheduling.
        let signs = |col: usize| {
            rows.values().fold((0usize, 0usize), |(lo, hi), row| {
                let c = &row.inequality.coefficients[col];
                (lo + usize::from(c < &zero), hi + usize::from(c > &zero))
            })
        };
        let k = (0..columns.len()).min_by_key(|i| {
            let (lo, hi) = signs(columns[*i]);
            (lo * hi, lo + hi)
        })?;
        let col = columns.remove(k);
        let mut low = Vec::new();
        let mut high = Vec::new();
        let mut next = BTreeMap::new();
        for (key, row) in rows {
            let c = &row.inequality.coefficients[col];
            if c < &zero {
                low.push(row);
            } else if c > &zero {
                high.push(row);
            } else {
                next.insert(key, row);
            }
        }
        budget = budget.checked_sub(low.len() * high.len())?;
        for lo in &low {
            for hi in &high {
                let a = &hi.inequality.coefficients[col];
                let b = -&lo.inequality.coefficients[col];
                let sum = |x: &[Q], y: &[Q]| x.iter().zip(y).map(|(x, y)| a * x + &b * y).collect();
                let row = Row {
                    inequality: Linear {
                        coefficients: sum(&lo.inequality.coefficients, &hi.inequality.coefficients),
                        constant: a * &lo.inequality.constant + &b * &hi.inequality.constant,
                        strict: lo.inequality.strict || hi.inequality.strict,
                    },
                    weights: sum(&lo.weights, &hi.weights),
                };
                if let Some(w) = insert(&mut next, row)? {
                    return Some(Projection::Contradiction(w));
                }
            }
        }
        steps.push((
            col,
            low.into_iter().chain(high).map(|r| r.inequality).collect(),
        ));
        rows = next;
    }
    if retain_last {
        return Some(Projection::Range(rows.into_values().collect()));
    }
    let mut point = vec![zero.clone(); n];
    for (col, rows) in steps.into_iter().rev() {
        let (mut low, mut high): (Option<(Q, bool)>, Option<(Q, bool)>) = (None, None);
        for row in rows {
            let rest = row
                .coefficients
                .iter()
                .zip(&point)
                .fold(row.constant, |v, (c, x)| v + c * x);
            let coefficient = &row.coefficients[col];
            let bound = -rest / coefficient;
            let (limit, lower) = if coefficient < &zero {
                (&mut low, true)
            } else {
                (&mut high, false)
            };
            if limit.as_ref().is_none_or(|(old, strict)| {
                (if lower { &bound > old } else { &bound < old })
                    || (&bound == old && row.strict && !strict)
            }) {
                *limit = Some((bound, row.strict));
            }
        }
        point[col] = match (low, high) {
            (Some((lo, _)), Some((hi, _))) => (lo + hi) / rational(2),
            (Some((lo, strict)), None) => {
                if strict {
                    lo + rational(1)
                } else {
                    lo
                }
            }
            (None, Some((hi, strict))) => {
                if strict {
                    hi - rational(1)
                } else {
                    hi
                }
            }
            (None, None) => zero.clone(),
        };
        if !bounded(&point[col]) {
            return None;
        }
    }
    Some(Projection::Feasible(point))
}

pub(super) fn model(premises: &[Linear], n: usize) -> Option<Vec<Q>> {
    match eliminate(premises, n, false)? {
        Projection::Feasible(point) => Some(point),
        _ => None,
    }
}

/// Refute the complement and divide by its positive multiplier. A zero
/// multiplier would establish inconsistent premises, which is inadmissible.
pub(super) fn prove(premises: &[Linear], goal: &Linear) -> Option<Vec<(usize, Q)>> {
    let mut input = premises.to_vec();
    input.push(polarity(goal, true));
    let Projection::Contradiction(mut weights) = eliminate(&input, goal.coefficients.len(), false)?
    else {
        return None;
    };
    let divisor = weights.pop()?;
    if divisor <= rational(0) {
        return None;
    }
    Some(
        weights
            .into_iter()
            .enumerate()
            .filter(|(_, w)| *w != rational(0))
            .map(|(i, w)| (i, w / &divisor))
            .collect(),
    )
}

/// Project onto `value`, using the equality t = value as two fresh rows.
/// Returned endpoints are hypotheses only after separate Farkas replay.
pub(super) fn endpoints(premises: &[Linear], value: &super::exp_order::Form) -> Option<(Q, Q)> {
    let n = value.0.len();
    let mut input = premises.to_vec();
    for row in &mut input {
        row.coefficients.push(rational(0));
    }
    let mut forward = value.0.clone();
    forward.push(rational(-1));
    let reverse = forward.iter().map(|q| -q).collect();
    input.push(Linear {
        coefficients: forward,
        constant: value.1.clone(),
        strict: false,
    });
    input.push(Linear {
        coefficients: reverse,
        constant: -&value.1,
        strict: false,
    });
    let Projection::Range(rows) = eliminate(&input, n + 1, true)? else {
        return None;
    };
    let (mut lo, mut hi) = (None, None);
    for row in rows {
        let row = row.inequality;
        let c = row.coefficients.last()?;
        let bound = -row.constant / c;
        if c < &rational(0) {
            lo = Some(bound);
        } else {
            hi = Some(bound);
        }
    }
    Some((lo?, hi?))
}

pub(super) fn refute(rows: &[Linear], n: usize) -> Option<Vec<(usize, Q)>> {
    let Projection::Contradiction(weights) = eliminate(rows, n, false)? else {
        return None;
    };
    Some(
        weights
            .into_iter()
            .enumerate()
            .filter(|(_, q)| *q != rational(0))
            .collect(),
    )
}

/// Independent Motzkin/Farkas replay for a strict or weak contradiction.
pub(super) fn check_refutation(rows: &[Linear], n: usize, weights: &[(usize, Q)]) -> bool {
    let zero = rational(0);
    if rows.len() > PREMISES
        || n > VARIABLES
        || weights.len() > rows.len()
        || rows.iter().any(|r| {
            r.coefficients.len() != n || !r.coefficients.iter().chain([&r.constant]).all(bounded)
        })
    {
        return false;
    }
    let mut cs = vec![zero.clone(); n];
    let mut constant = zero.clone();
    let mut strict = false;
    for (i, w) in weights {
        let Some(row) = rows.get(*i) else {
            return false;
        };
        if w <= &zero || !bounded(w) {
            return false;
        }
        for (out, c) in cs.iter_mut().zip(&row.coefficients) {
            *out += w * c;
        }
        constant += w * &row.constant;
        strict |= row.strict;
    }
    cs.iter().all(|q| *q == zero) && (constant > zero || (constant == zero && strict))
}
