//! The dimensions of the quotient by a homogeneous ideal, by degree.

use crate::domain::{PResult, within_work};

/// A polynomial in one variable, the constant first; `None` after an overflow.
type Series = Option<Vec<i128>>;

/// Degrees beyond this are not worth the time.
const LARGEST: u64 = 2000;

/// `a - t**shift*b` up to the degree `top`, with the factor `sign` for `b`.
fn add(a: Series, b: Series, shift: usize, sign: i128) -> Series {
    let (mut a, b) = (a?, b?);
    for (i, c) in b.iter().enumerate().take(a.len().saturating_sub(shift)) {
        a[i + shift] = a[i + shift].checked_add(sign * c)?;
    }
    Some(a)
}

/// The product with `1 - t**degree`.
fn times(a: Series, degree: usize) -> Series {
    add(a.clone(), a, degree, -1)
}

/// The numerator of the Hilbert series of the quotient by a monomial ideal,
/// up to the degree `top`, by `N(I) = N(I + (x)) + t*N(I : x)`.
fn numerator(mut generators: Vec<Vec<usize>>, top: usize) -> PResult<Series> {
    within_work()?;
    generators.sort_by_key(|m| m.iter().sum::<usize>());
    let mut minimal: Vec<Vec<usize>> = vec![];
    for g in generators {
        bela_par::work::charge(1 + minimal.len() / 8);
        within_work()?;
        let divides = |m: &Vec<usize>| m.iter().zip(&g).all(|(a, b)| a <= b);
        if !minimal.iter().any(divides) {
            minimal.push(g);
        }
    }
    let count = |v: usize| minimal.iter().filter(|m| m[v] > 0).count();
    let variables = minimal.first().map_or(0, Vec::len);
    let Some(v) = (0..variables).max_by_key(|&v| count(v)) else {
        return Ok(one(top));
    };
    if count(v) <= 1 {
        // The generators are coprime.
        return Ok(minimal
            .iter()
            .fold(one(top), |s, m| times(s, m.iter().sum())));
    }
    // A power that about half of the generators with this variable have.
    let mut powers: Vec<usize> = minimal.iter().map(|m| m[v]).filter(|e| *e > 0).collect();
    powers.sort_unstable();
    let power = powers[powers.len() / 2]
        .min(powers[powers.len() - 1] - 1)
        .max(1);
    let mut with: Vec<Vec<usize>> = minimal.iter().filter(|m| m[v] < power).cloned().collect();
    let mut pivot = vec![0; variables];
    pivot[v] = power;
    with.push(pivot);
    let mut quotient = minimal;
    for m in &mut quotient {
        m[v] = m[v].saturating_sub(power);
    }
    if top < power {
        return numerator(with, top);
    }
    let rest = numerator(quotient, top - power)?;
    Ok(add(numerator(with, top)?, rest, power, 1))
}

fn one(top: usize) -> Series {
    let mut s = vec![0; top + 1];
    s[0] = 1;
    Some(s)
}

/// For each degree up to `top`, whether the quotient by the ideal with these
/// leading monomials has the dimension that generic forms of the degrees
/// `forms` give. Never when there are more forms than variables.
pub(super) fn generic(leads: Vec<Vec<usize>>, forms: &[u64], top: u64) -> PResult<Vec<bool>> {
    let variables = leads.first().map_or(0, Vec::len);
    if forms.len() > variables || top > LARGEST {
        return Ok(vec![]);
    }
    let top = top as usize;
    let expected = forms
        .iter()
        .fold(one(top), |s, d| times(s, (*d as usize).min(top + 1)));
    let mut difference = add(numerator(leads, top)?, expected, 0, -1);
    // Divide by (1 - t)**variables.
    for _ in 0..variables {
        if let Some(d) = &mut difference {
            for i in 1..d.len() {
                match d[i].checked_add(d[i - 1]) {
                    Some(sum) => d[i] = sum,
                    None => return Ok(vec![]),
                }
            }
        }
    }
    Ok(difference.map_or(vec![], |d| d.iter().map(|c| *c == 0).collect()))
}
