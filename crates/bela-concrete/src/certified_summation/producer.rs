//! Linear creative telescoping in a bounded factorial denominator ansatz.
use std::collections::BTreeMap;

use num_traits::Signed;
use bela_polys::{domain::Coef, rings::SPoly};

use super::{
    Failure,
    algebra::{Answer, P, Ring, scalar},
    term::Term,
};

pub(super) fn solve(r: &Ring<'_>, t: &Term, order: usize) -> Answer<Option<(Vec<P>, P)>> {
    let (base, h) = t.kernel.bases(order as i64);
    base.finite_domain()?;
    h.finite_domain()?;
    let a = h.ratio(&base, r, 1, 0, 1)?.0;
    let b = h.ratio(&base, r, 1, 0, 0)?.0;
    let mut columns = (0..=order)
        .map(|i| {
            let u = t.kernel.ratio(&base, r, 1, i as i64, 0)?.0;
            r.product(&u, &r.shift(&t.weight, 0, i as i64))
        })
        .collect::<Answer<Vec<_>>>()?;
    let max_rhs = columns.iter().map(|p| p.degree(1)).max().unwrap_or(0);
    let d = a.degree(1).max(b.degree(1));
    let nring = SPoly::ring_without(&r.ring, 1);
    let coefficient = |p: &P, d: i64| {
        P::from_terms(
            &nring,
            p.terms
                .iter()
                .filter(|(m, _)| m[1] as i64 == d)
                .map(|(m, c)| (vec![m[0]], c.clone())),
        )
    };
    let lc = coefficient(&a, d);
    let leading_cancel = lc == coefficient(&b, d);
    let mut degree = max_rhs - d + i64::from(leading_cancel);
    if leading_cancel && !lc.is_zero() {
        // When the leading k^d terms agree, the next coefficient of
        // L(k^j) is lc*j + [k^(d-1)](a-b). Include the exceptional j.
        let next = coefficient(&b, d - 1).sub(&coefficient(&a, d - 1));
        let (q, rem) = next.div(&lc).map_err(|_| Failure::Budget)?;
        if rem.is_zero() && q.is_ground() {
            let q = scalar(&q.constant()).clone();
            use num_traits::ToPrimitive;
            if q.is_integer() && !q.is_negative() {
                degree = degree.max(q.to_integer().to_i64().ok_or(Failure::Budget)?);
            }
        }
    }
    if degree > 24 || max_rhs > 40 {
        return Err(Failure::Budget);
    }
    // Move lower-order sum columns to the left; keep the leading sum
    // column as RHS, fixing its coefficient to one over Q(n).
    let rhs = columns.pop().expect("at least one sum column");
    for c in &mut columns {
        *c = c.neg();
    }
    let k = r.var(1);
    let k1 = k.add(&r.one());
    for j in 0..=degree {
        columns.push(
            r.product(&a, &k1.pow(j as usize))?
                .sub(&r.product(&b, &k.pow(j as usize))?),
        );
    }
    columns.push(rhs);
    let rows = columns.iter().map(|c| c.degree(1)).max().unwrap_or(0);
    // Fraction-free elimination over Q[n] avoids repeatedly reducing
    // rational functions during the search. Use exact division by the
    // previous pivot (Bareiss), even for a row with zero current entry.
    let mut matrix = (0..=rows)
        .rev()
        .map(|i| {
            columns
                .iter()
                .map(|c| coefficient(c, i))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let variables = columns.len() - 1;
    let mut prev = P::one(&nring);
    let mut pivots = vec![];
    for col in 0..variables {
        let row = pivots.len();
        let Some(pivot) = (row..matrix.len()).find(|&i| !matrix[i][col].is_zero()) else {
            continue;
        };
        matrix.swap(row, pivot);
        let (used, remaining) = matrix.split_at_mut(row + 1);
        let pivot_row = &used[row];
        let pivot = &pivot_row[col];
        for target in remaining {
            for j in col + 1..=variables {
                let num = target[j].mul(pivot).sub(&target[col].mul(&pivot_row[j]));
                let p = exact_quo(&num, &prev)?;
                if p.degree(0) > 160 {
                    return Err(Failure::Budget);
                }
                target[j] = p;
            }
            target[col] = P::zero(&nring);
        }
        prev = pivot.clone();
        pivots.push(col);
    }
    if matrix[pivots.len()..]
        .iter()
        .any(|row| !row[variables].is_zero())
    {
        return Ok(None);
    }
    // All pivot solutions have a common denominator (the final minor).
    let mut solution = vec![P::zero(&nring); variables];
    for (row, &col) in pivots.iter().enumerate().rev() {
        let mut rhs = matrix[row][variables].mul(&prev);
        for (s, a) in solution[col + 1..]
            .iter()
            .zip(&matrix[row][col + 1..variables])
        {
            rhs = rhs.sub(&s.mul(a));
        }
        solution[col] = exact_quo(&rhs, &matrix[row][col])?;
    }
    solution.push(prev);
    let mut gcd = solution[variables].clone();
    for v in &solution[..variables] {
        gcd = gcd.gcd(v).map_err(|_| Failure::Budget)?;
        if gcd.is_one() {
            break;
        }
    }
    let lead = exact_quo(&solution[variables], &gcd)?;
    let leading_scalar = scalar(lead.terms.last_key_value().ok_or(Failure::Budget)?.1);
    // Give a monic leading recurrence coefficient. Cancel the common
    // polynomial from both recurrence and regular witness.
    let normalize = |p: &P| -> Answer<P> {
        exact_quo(p, &gcd)?
            .quo_ground(&Coef::Rat(leading_scalar.clone()))
            .map_err(|_| Failure::Budget)
    };
    let embed = |p: &P, k: usize| {
        P::from_terms(
            &r.ring,
            p.terms.iter().map(|(m, c)| (vec![m[0], k], c.clone())),
        )
    };
    let mut coefficients = solution[..order]
        .iter()
        .map(|p| Ok(embed(&normalize(p)?, 0)))
        .collect::<Answer<Vec<_>>>()?;
    coefficients.push(embed(&normalize(&solution[variables])?, 0));
    let mut terms = BTreeMap::new();
    for (k, p) in solution[order..variables].iter().enumerate() {
        let p = normalize(p)?;
        terms.extend(p.terms.iter().map(|(m, c)| (vec![m[0], k], c.clone())));
    }
    let witness = P::from_terms(&r.ring, terms);
    for p in coefficients.iter().chain([&witness]) {
        r.bound(p)?;
    }
    Ok(Some((coefficients, witness)))
}

fn exact_quo(a: &P, b: &P) -> Answer<P> {
    let (q, r) = a.div(b).map_err(|_| Failure::Budget)?;
    if r.is_zero() {
        Ok(q)
    } else {
        Err(Failure::Budget)
    }
}
