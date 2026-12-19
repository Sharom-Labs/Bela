//! Projection in the world frame. The projection memo is local to an
//! operation, so a shared vector DAG does not become a tree of scalar work.
use super::*;
use std::collections::HashMap;
use bela_core::matrix_data::Matrix;

pub(super) const MAX_ENTRIES: usize = 1_048_576;

fn checked_count(n: Option<usize>) -> Result<usize> {
    n.filter(|&n| n <= MAX_ENTRIES)
        .ok_or_else(|| Error::Overflow("too many Cartesian components".into()))
}

fn pair_count(n: usize) -> Option<usize> {
    let m = n.checked_sub(1)?;
    if n.is_multiple_of(2) {
        (n / 2).checked_mul(m)
    } else {
        n.checked_mul(m / 2)
    }
}

fn count(e: &Expr) -> Result<usize> {
    let n = dimension(e)?;
    if matches!(parts(e), Some((Head::Wedge | Head::ExteriorDual, _))) {
        checked_count(pair_count(n))
    } else {
        checked_count(Some(n))
    }
}

fn pair(n: usize, mut index: usize) -> (usize, usize) {
    for i in 0..n - 1 {
        let row = n - i - 1;
        if index < row {
            return (i, i + 1 + index);
        }
        index -= row;
    }
    unreachable!("index was checked against the exterior dimension")
}

pub fn component(c: &Context, e: &Expr, index: usize) -> Result<Expr> {
    c.check_owned(e)?;
    if let Some((Head::VectorFormula, [n, lambda])) = parts(e) {
        return formula::entry(c, n, lambda, index);
    }
    let n = count(e)?;
    if index >= n {
        return Err(Error::Index(format!(
            "component {index} is out of range for {n} components"
        )));
    }
    Projection::new(c).get(e, index)
}

pub fn components(c: &Context, e: &Expr) -> Result<Vec<Expr>> {
    c.check_owned(e)?;
    Projection::new(c).all(e)
}

pub(super) fn guarded(c: &Context, value: &Expr, divisor: &Expr) -> Result<Expr> {
    if divisor.is_zero() || ask(divisor, Fact::Zero) == Some(true) {
        return Err(Error::ZeroDivision(
            "a vector operation is undefined at zero".into(),
        ));
    }
    if ask(divisor, Fact::Zero) == Some(false) {
        return Ok(value.clone());
    }
    Ok(make(c, Head::Guard, vec![value.clone(), divisor.clone()]))
}

struct Projection<'a> {
    c: &'a Context,
    memo: HashMap<(Expr, usize), Expr>,
    scalars: HashMap<Expr, Expr>,
    frame_values: HashMap<Expr, Expr>,
}

impl<'a> Projection<'a> {
    fn new(c: &'a Context) -> Self {
        Self {
            c,
            memo: HashMap::new(),
            scalars: HashMap::new(),
            frame_values: HashMap::new(),
        }
    }

    fn all(&mut self, e: &Expr) -> Result<Vec<Expr>> {
        (0..count(e)?).map(|i| self.get(e, i)).collect()
    }

    fn wedge_entry(&mut self, e: &Expr, i: usize, j: usize) -> Result<Expr> {
        let Some((Head::Wedge, [_, u, v])) = parts(e) else {
            return Err(Error::Type("expected a bivector".into()));
        };
        if u == v && !conditional(u) {
            return Ok(self.c.zero());
        }
        let (ui, uj, vi, vj) = (
            self.get(u, i)?,
            self.get(u, j)?,
            self.get(v, i)?,
            self.get(v, j)?,
        );
        self.c.sub(&self.c.mul([ui, vj])?, &self.c.mul([uj, vi])?)
    }

    fn get(&mut self, e: &Expr, i: usize) -> Result<Expr> {
        if let Some(xs) = cartesian(e) {
            return self.lower(&xs[i]);
        }
        let key = (e.clone(), i);
        if let Some(value) = self.memo.get(&key) {
            return Ok(value.clone());
        }
        let c = self.c;
        let value = match parts(e) {
            Some((Head::VectorFormula, [n, lambda])) => formula::entry(c, n, lambda, i)?,
            Some((Head::VSymbol | Head::PSymbol | Head::PoseTranslation, _)) => {
                make(c, Head::RealComponent, vec![e.clone(), c.int(i as i64)])
            }
            Some((
                Head::FramedVector | Head::FramedPoint | Head::FrameAxis | Head::FrameOrigin,
                _,
            )) => {
                let value = match self.frame_values.get(e) {
                    Some(value) => value.clone(),
                    None => {
                        let value = frames::world_value(c, e)?;
                        self.frame_values.insert(e.clone(), value.clone());
                        value
                    }
                };
                self.get(&value, i)?
            }
            Some((Head::Covector, [_, source])) => self.get(source, i)?,
            Some((Head::RotatedVector | Head::RotatedPoint, [_, r, v])) => {
                let m = rotation::to_matrix(c, r)?;
                products::coordinate_dot(
                    c,
                    &m.data[i * m.cols..(i + 1) * m.cols],
                    &self.all(v)?,
                    false,
                )?
            }
            Some((Head::Add | Head::Translate, [_, u, v])) => {
                c.add([self.get(u, i)?, self.get(v, i)?])?
            }
            Some((Head::Difference, [_, u, v])) => c.sub(&self.get(u, i)?, &self.get(v, i)?)?,
            Some((Head::Scale, [_, k, v])) => c.mul([self.lower(k)?, self.get(v, i)?])?,
            Some((Head::Divide, [_, k, v])) => {
                let k = self.lower(k)?;
                guarded(c, &c.div(&self.get(v, i)?, &k)?, &k)?
            }
            Some((Head::Normalize, [_, v])) => {
                let length = products::coordinate_norm(c, &self.all(v)?, &c.int(2))?;
                guarded(c, &c.div(&self.get(v, i)?, &length)?, &length)?
            }
            Some((Head::Wedge, _)) => {
                let (a, b) = pair(dimension(e)?, i);
                self.wedge_entry(e, a, b)?
            }
            Some((Head::CrossDual, [_, w])) => match i {
                0 => self.wedge_entry(w, 1, 2)?,
                1 => c.neg(&self.wedge_entry(w, 0, 2)?)?,
                _ => self.wedge_entry(w, 0, 1)?,
            },
            Some((Head::ExteriorDual, [_, w])) => {
                // Complement reverses lexicographic order of fixed-size
                // subsets. Its oriented sign is the sign of (a,b,rest).
                let n = dimension(e)?;
                let (a, b) = pair(n, count(e)? - 1 - i);
                let value = self.wedge_entry(w, a, b)?;
                if (a + b).is_multiple_of(2) {
                    c.neg(&value)?
                } else {
                    value
                }
            }
            _ => return Err(Error::Type("expected a Cartesian projection".into())),
        };
        self.memo.insert(key, value.clone());
        Ok(value)
    }

    fn lower(&mut self, e: &Expr) -> Result<Expr> {
        if let Some(result) = self.scalars.get(e) {
            return Ok(result.clone());
        }
        let c = self.c;
        let result = match parts(e) {
            Some((Head::Dot | Head::Inner, [u, v])) => {
                let h = matches!(parts(e), Some((Head::Inner, _)));
                products::coordinate_dot(c, &self.all(u)?, &self.all(v)?, h)?
            }
            Some((Head::Norm, [v, order])) => products::coordinate_norm(c, &self.all(v)?, order)?,
            Some((k, _)) if k.is_vector() => vector(c, self.all(e)?)?,
            Some((k, _)) if k.is_point() => point(c, self.all(e)?)?,
            Some((Head::RealComponent | Head::Wedge | Head::ExteriorDual, _)) => e.clone(),
            _ if e.args().is_empty() => e.clone(),
            _ => {
                let args = e
                    .args()
                    .iter()
                    .map(|arg| self.lower(arg))
                    .collect::<Result<Vec<_>>>()?;
                if args == e.args() {
                    e.clone()
                } else {
                    c.rebuild(e.node(), args)?
                }
            }
        };
        self.scalars.insert(e.clone(), result.clone());
        Ok(result)
    }
}

/// Lower spatial operations anywhere in an expression, preserving DAG sharing.
pub fn expand_components(c: &Context, e: &Expr) -> Result<Expr> {
    c.check(e)?;
    Projection::new(c).lower(e)
}

/// A single Cartesian projection followed by a rank-one matrix product; the
/// result is a native matrix.
pub fn outer(c: &Context, u: &Expr, v: &Expr) -> Result<Expr> {
    let m = expect_vector(u)?;
    let n = expect_vector(v)?;
    checked_count(m.checked_mul(n))?;
    let (u, v) = (components(c, u)?, components(c, v)?);
    let mut data = Vec::with_capacity(m * n);
    for x in &u {
        for y in &v {
            data.push(c.mul([x.clone(), y.clone()])?);
        }
    }
    crate::native_matrix::from_matrix(
        c,
        Matrix {
            rows: m,
            cols: n,
            data,
        },
    )
}

pub fn transform(c: &Context, m: &Matrix, v: &Expr) -> Result<Expr> {
    same_dimension(m.cols, expect_vector(v)?)?;
    checked_count(Some(m.rows))?;
    let xs = components(c, v)?;
    vector(
        c,
        m.data
            .chunks_exact(m.cols)
            .map(|row| products::coordinate_dot(c, row, &xs, false))
            .collect::<Result<_>>()?,
    )
}

/// Apply a scalar operation per component, broadcasting scalar arguments.
/// All shapes are checked before the callback runs even once.
pub fn elementwise(
    c: &Context,
    args: &[Expr],
    mut f: impl FnMut(&[Expr]) -> Result<Expr>,
) -> Result<Expr> {
    let mut shape = None;
    let mut points = false;
    for a in args {
        c.check_owned(a)?;
        if is_vector(a) || is_point(a) {
            points |= is_point(a);
            let n = dimension(a)?;
            shape = Some(match shape {
                Some(m) => same_dimension(m, n)?,
                None => n,
            });
        } else {
            scalar(c, a)?;
        }
    }
    let Some(n) = shape else {
        let value = f(args)?;
        scalar(c, &value)?;
        return Ok(value);
    };
    checked_count(Some(n))?;
    let mut p = Projection::new(c);
    let mut values = Vec::with_capacity(n);
    for i in 0..n {
        let input = args
            .iter()
            .map(|a| {
                if is_vector(a) || is_point(a) {
                    p.get(a, i)
                } else {
                    Ok(a.clone())
                }
            })
            .collect::<Result<Vec<_>>>()?;
        values.push(f(&input)?);
    }
    coordinates(c, if points { Head::Point } else { Head::Vector }, values)
}

/// Recognize a complete, unweighted Cartesian dot sum. Partial sums, sums
/// mixing component indices, and scaled variants are left to scalar simplify.
pub fn recognize_dot(c: &Context, e: &Expr) -> Result<Option<Expr>> {
    let first = match e.node() {
        Node::Add(a) => &a[0],
        _ => e,
    };
    let operands = match first.node() {
        Node::Mul(a) if a.len() == 2 => (&a[0], &a[1]),
        Node::Pow(a) if a[1] == c.int(2) => (&a[0], &a[0]),
        _ => return Ok(None),
    };
    let (Some((Head::RealComponent, [a, _])), Some((Head::RealComponent, [b, _]))) =
        (parts(operands.0), parts(operands.1))
    else {
        return Ok(None);
    };
    if !is_vector(a) || !is_vector(b) || dimension(a)? != dimension(b)? {
        return Ok(None);
    }
    let mut p = Projection::new(c);
    if products::coordinate_dot(c, &p.all(a)?, &p.all(b)?, false)? == *e {
        return Ok(Some(dot(c, a, b)?));
    }
    Ok(None)
}
