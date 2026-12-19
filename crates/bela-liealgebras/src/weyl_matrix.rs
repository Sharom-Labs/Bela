//! Weyl group elements as SymPy's `WeylGroup` handles them: `matrix_form`
//! multiplies the matrices of the generating reflections. The E-series
//! first reflection corrects SymPy's nonorthogonal matrix (bug 29).
//! `element_order` finds the power that is the identity.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use super::cartan_type::{CartanType, Series};
use super::error::Result;
use super::grid::Grid;
use super::scalar::Scalar;

type QGrid = Grid<BigRational>;

fn q(p: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(p), BigInt::from(d))
}

fn eye(n: usize) -> QGrid {
    Grid::diagonal(n, BigRational::zero(), BigRational::one())
}

/// A matrix of `num/den` entries.
fn literal(rows: &[&[i64]], den: i64) -> QGrid {
    Grid::from_rows(
        rows.iter()
            .map(|r| r.iter().map(|&p| q(p, den)).collect())
            .collect(),
    )
}

fn mul(a: &QGrid, b: &QGrid) -> QGrid {
    let n = a.n;
    let mut data = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            let mut s = BigRational::zero();
            for k in 0..n {
                let (x, y) = (a.get(i, k), b.get(k, j));
                if !x.is_zero() && !y.is_zero() {
                    s += x * y;
                }
            }
            data.push(s);
        }
    }
    Grid { n, data }
}

/// `eye(n)` with rows/columns `i` and `j` swapped (SymPy's four entry
/// assignments, with its index checks).
fn swap(n: usize, i: i64, j: i64, sign: i64) -> Result<QGrid> {
    let mut mat = eye(n);
    mat.set(i, i, BigRational::zero())?;
    mat.set(i, j, q(sign, 1))?;
    mat.set(j, i, q(sign, 1))?;
    mat.set(j, j, BigRational::zero())?;
    Ok(mat)
}

/// The size of the matrices of `ct`'s Weyl group.
fn size(ct: &CartanType) -> usize {
    match ct.series {
        Series::A => (ct.n + 1) as usize,
        Series::E => 8,
        Series::F => 4,
        Series::G => 3,
        _ => ct.n as usize,
    }
}

/// The matrix of the generating reflection `a` (SymPy's `int(elt)`).
fn generator(ct: &CartanType, a: i64) -> Result<QGrid> {
    let n = ct.n;
    let dim = size(ct);
    Ok(match ct.series {
        Series::A => swap(dim, a - 1, a, 1)?,
        Series::D if a < n => swap(dim, a - 1, a, 1)?,
        Series::D => {
            let mut mat = eye(dim);
            mat.set(n - 2, n - 1, q(-1, 1))?;
            mat.set(n - 2, n - 2, BigRational::zero())?;
            mat.set(n - 1, n - 2, q(-1, 1))?;
            mat.set(n - 1, n - 1, BigRational::zero())?;
            mat
        }
        Series::B | Series::C if a == 1 => {
            let mut mat = eye(dim);
            mat.set(0, 0, q(-1, 1))?;
            mat
        }
        Series::B | Series::C => swap(dim, a - 2, a - 1, 1)?,
        Series::G if a == 1 => literal(&[&[1, 0, 0], &[0, 0, 1], &[0, 1, 0]], 1),
        Series::G => literal(&[&[2, 2, -1], &[2, -1, 2], &[-1, 2, 2]], 3),
        Series::F => match a {
            1 => literal(
                &[&[1, 0, 0, 0], &[0, 0, 1, 0], &[0, 1, 0, 0], &[0, 0, 0, 1]],
                1,
            ),
            2 => literal(
                &[&[1, 0, 0, 0], &[0, 1, 0, 0], &[0, 0, 0, 1], &[0, 0, 1, 0]],
                1,
            ),
            3 => literal(
                &[&[1, 0, 0, 0], &[0, 1, 0, 0], &[0, 0, 1, 0], &[0, 0, 0, -1]],
                1,
            ),
            _ => literal(
                &[
                    &[1, 1, 1, 1],
                    &[1, 1, -1, -1],
                    &[1, -1, 1, -1],
                    &[1, -1, -1, 1],
                ],
                2,
            ),
        },
        Series::E => match a {
            1 => literal(
                &[
                    &[3, 1, 1, 1, 1, 1, 1, -1],
                    &[1, 3, -1, -1, -1, -1, -1, 1],
                    &[1, -1, 3, -1, -1, -1, -1, 1],
                    &[1, -1, -1, 3, -1, -1, -1, 1],
                    &[1, -1, -1, -1, 3, -1, -1, 1],
                    &[1, -1, -1, -1, -1, 3, -1, 1],
                    &[1, -1, -1, -1, -1, -1, 3, 1],
                    &[-1, 1, 1, 1, 1, 1, 1, 3],
                ],
                4,
            ),
            2 => swap(dim, 0, 1, -1)?,
            _ => swap(dim, a - 3, a - 2, 1)?,
        },
    })
}

/// `matrix_form(weylelt)`, given the reflection numbers SymPy reads from
/// it (`int(c)` for the characters `weylelt[1::3]`).
pub fn matrix_form(ct: &CartanType, reflections: &[i64]) -> Result<QGrid> {
    let mut form = eye(size(ct));
    for &a in reflections {
        form = mul(&form, &generator(ct, a)?);
    }
    Ok(form)
}

/// `element_order(weylelt)` for the types other than G: the least power
/// of the matrix form that is the identity. `interrupted` is polled once
/// per power: `Ok(None)` when it says stop. E's first reflection uses the
/// corrected orthogonal matrix rather than SymPy's infinite-order typo.
pub fn element_order(
    ct: &CartanType,
    reflections: &[i64],
    mut interrupted: impl FnMut() -> bool,
) -> Result<Option<u64>> {
    let m = matrix_form(ct, reflections)?;
    let identity = eye(m.n);
    let mut a = m.clone();
    let mut order = 1;
    while a != identity {
        if interrupted() {
            return Ok(None);
        }
        a = mul(&a, &m);
        order += 1;
    }
    Ok(Some(order))
}

/// `delete_doubles(reflections)`: SymPy's helper for G2, which removes a
/// pair of equal neighbours while iterating over the list it shrinks (so
/// it skips the element after each removal, as Python's list iterator
/// does). `eq` is Python's `==`.
pub fn delete_doubles<T: Clone, E>(
    reflections: &[T],
    eq: impl FnMut(&T, &T) -> std::result::Result<bool, E>,
) -> std::result::Result<Vec<T>, E> {
    delete_doubles_owned(reflections.to_vec(), eq)
}

/// Consume the shallow list so deleted elements are not kept alive by a
/// second copy across later equality calls.
pub fn delete_doubles_owned<T: Clone, E>(
    mut copy: Vec<T>,
    mut eq: impl FnMut(&T, &T) -> std::result::Result<bool, E>,
) -> std::result::Result<Vec<T>, E> {
    let mut counter = 0usize;
    let mut next = 0usize;
    while next < copy.len() {
        let elt = copy[next].clone();
        next += 1;
        if counter + 1 < copy.len() && eq(&copy[counter + 1], &elt)? {
            copy.remove(counter);
            copy.remove(counter);
        }
        counter += 1;
    }
    Ok(copy)
}

/// `element_order(weylelt)` for G2, from the characters `weylelt[1::3]`:
/// SymPy's count of the reflections left by `delete_doubles` (an int, or
/// a float from its `/` divisions).
pub fn g2_element_order<T: Clone, E>(
    reflections: Vec<T>,
    mut eq: impl FnMut(&T, &T) -> std::result::Result<bool, E>,
) -> std::result::Result<Scalar, E> {
    let mut m = delete_doubles(&reflections, &mut eq)?;
    // Retain even an initial reduction that is already a fixed point.
    // Otherwise a doubled generator is incorrectly reported to have order 6.
    let mut reflections = m.clone();
    loop {
        let next = delete_doubles(&m, &mut eq)?;
        if lists_eq(&next, &m, &mut eq)? {
            break;
        }
        m = next;
        reflections = m.clone();
    }
    let len = reflections.len() as i64;
    Ok(if len % 2 == 1 || len == 1 {
        Scalar::Int(2)
    } else if len == 0 {
        Scalar::Int(1)
    } else {
        let m = len / 2;
        let lcm = (6 * m) as f64 / num_integer::gcd(m, 6) as f64;
        Scalar::Float(lcm / m as f64)
    })
}

fn lists_eq<T, E>(
    a: &[T],
    b: &[T],
    eq: &mut impl FnMut(&T, &T) -> std::result::Result<bool, E>,
) -> std::result::Result<bool, E> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !eq(x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ct(s: Series, n: i64) -> CartanType {
        CartanType::new(s, n).unwrap()
    }

    fn never() -> bool {
        false
    }

    #[test]
    fn orders() {
        let a3 = ct(Series::A, 3);
        assert_eq!(element_order(&a3, &[1, 2, 3], never), Ok(Some(4)));
        assert_eq!(element_order(&a3, &[1, 3, 2, 3], never), Ok(Some(3)));
        let b5 = ct(Series::B, 5);
        assert_eq!(element_order(&b5, &[1, 2, 4, 5], never), Ok(Some(12)));
        assert_eq!(element_order(&b5, &[1, 2, 1, 3, 5], never), Ok(Some(6)));
        assert_eq!(
            element_order(&ct(Series::D, 5), &[2, 3, 5], never),
            Ok(Some(4))
        );
        assert_eq!(
            element_order(&ct(Series::F, 4), &[2, 3], never),
            Ok(Some(4))
        );
        let e6 = ct(Series::E, 6);
        let mut polls = 0;
        let stop = || {
            polls += 1;
            polls > 5
        };
        assert_eq!(element_order(&e6, &[1], stop), Ok(Some(2)));
        assert_eq!(element_order(&a3, &[1, 2, 3], || true), Ok(None));
    }

    #[test]
    fn g2() {
        let ok = |a: &char, b: &char| Ok::<bool, ()>(a == b);
        let order = |s: &str| g2_element_order(s.chars().collect(), ok).unwrap();
        assert_eq!(order("1212"), Scalar::Float(3.0));
        assert_eq!(order("2112"), Scalar::Int(1));
        assert_eq!(order("12"), Scalar::Float(6.0));
        assert_eq!(order("1"), Scalar::Int(2));
        assert_eq!(order("11"), Scalar::Int(1));
        assert_eq!(order("22"), Scalar::Int(1));
        assert_eq!(order("1121"), Scalar::Float(6.0));
        assert_eq!(order("112121"), Scalar::Float(3.0));
    }

    #[test]
    fn exceptional_reflections_are_involutions() {
        for n in 6..=8 {
            let e = ct(Series::E, n);
            for generator in 1..=n {
                let m = matrix_form(&e, &[generator]).unwrap();
                assert_eq!(mul(&m, &m), eye(8));
                for i in 0..8 {
                    for j in 0..8 {
                        assert_eq!(m.get(i, j), m.get(j, i));
                    }
                }
            }
            let r = [1, -1, -1, -1, -1, -1, -1, 1];
            let m = matrix_form(&e, &[1]).unwrap();
            for i in 0..8 {
                let value: BigRational = (0..8).map(|j| m.get(i, j) * q(r[j], 2)).sum();
                assert_eq!(value, q(-r[i], 2));
            }
        }
    }

    #[test]
    fn forms() {
        let a3 = ct(Series::A, 3);
        let m = matrix_form(&a3, &[1, 2]).unwrap();
        let ints: Vec<i64> = m
            .data
            .iter()
            .map(|x| x.to_integer().try_into().unwrap())
            .collect();
        assert_eq!(ints, [0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1]);
        assert!(matrix_form(&a3, &[9]).is_err());
    }
}
