//! Applying one transform to many values. The per-transform work happens
//! once: the bare value, its rotation, the hole condition, the matrix rows
//! and, for covectors under a non-rigid map, the inverse transpose. Each
//! matrix row keeps only its nonzero entries, so translations, diagonal
//! scalings, permutations and axis rotations cost what their structure
//! costs. A single application goes through the same code.
use super::*;
use std::cell::OnceCell;

/// A matrix whose rows keep only their nonzero entries. Coordinates are
/// finite (the coordinate constructors check it), so a zero entry would
/// contribute an exact zero term: dropping it gives the same sum.
pub(super) struct Rows(Vec<Vec<(usize, Expr)>>);

impl Rows {
    pub(super) fn new(c: &Context, m: &Matrix) -> Self {
        let zero = c.zero();
        Rows(
            m.data
                .chunks_exact(m.cols.max(1))
                .map(|row| {
                    row.iter()
                        .enumerate()
                        .filter(|(_, x)| **x != zero)
                        .map(|(j, x)| (j, x.clone()))
                        .collect()
                })
                .collect(),
        )
    }

    pub(super) fn times(&self, c: &Context, xs: &[Expr]) -> Result<Vec<Expr>> {
        let one = c.one();
        self.0
            .iter()
            .map(|row| {
                let terms = row
                    .iter()
                    .map(|(j, m)| {
                        let x = xs
                            .get(*j)
                            .ok_or_else(|| Error::Shape("dimension mismatch".into()))?;
                        if *m == one {
                            Ok(x.clone())
                        } else {
                            c.mul([m.clone(), x.clone()])
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                c.add(terms)
            })
            .collect()
    }

    fn vector(&self, c: &Context, n: usize, v: &Expr) -> Result<Expr> {
        same_dimension(n, expect_vector(v)?)?;
        vector(c, self.times(c, &components(c, v)?)?)
    }
}

/// One transform, prepared for application to any number of values.
pub struct Applier<'c> {
    c: &'c Context,
    n: usize,
    bare: Expr,
    rotation: Option<Expr>,
    guard: Expr,
    rotation_rows: OnceCell<Option<(Rows, Expr)>>,
    linear: OnceCell<Rows>,
    inverse_transpose: OnceCell<Rows>,
    translation: OnceCell<Expr>,
}

fn cached<T>(cell: &OnceCell<T>, make: impl FnOnce() -> Result<T>) -> Result<&T> {
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let value = make()?;
    Ok(cell.get_or_init(|| value))
}

impl<'c> Applier<'c> {
    pub fn new(c: &'c Context, t: &Expr) -> Result<Self> {
        c.check_owned(t)?;
        let n = transform_dimension(t)?;
        let a = bare(t).clone();
        let rotation = is_rigid(&a).then(|| rotation(c, &a)).transpose()?;
        Ok(Applier {
            c,
            n,
            guard: c.and_or(true, holes(c, t)?)?,
            bare: a,
            rotation,
            rotation_rows: OnceCell::new(),
            linear: OnceCell::new(),
            inverse_transpose: OnceCell::new(),
            translation: OnceCell::new(),
        })
    }

    /// The transform's dimension.
    pub fn dimension(&self) -> usize {
        self.n
    }

    /// Apply to a vector, point, covector, exterior value, ray or plane.
    pub fn apply(&self, x: &Expr) -> Result<Expr> {
        let c = self.c;
        c.check_owned(x)?;
        if matches!(parts(x), Some((Head::Ray, _))) {
            return rays::map(c, x, |part| self.apply(part));
        }
        if matches!(parts(x), Some((Head::Plane, _))) {
            return planes::map(c, x, |part| self.apply(part));
        }
        same_dimension(self.n, dimension(x)?)?;
        let result = self.apply_bare(x)?;
        if self.guard == c.boolean(true) {
            return Ok(result);
        }
        guard_spatial(c, &result, &self.guard)
    }

    fn apply_bare(&self, x: &Expr) -> Result<Expr> {
        let c = self.c;
        Ok(match parts(x) {
            Some((Head::Covector, [_, source])) => {
                let v = if self.rotation.is_some() {
                    self.direction(source)?
                } else {
                    cached(&self.inverse_transpose, || {
                        Ok(Rows::new(
                            c,
                            &inverted_linear(c, &linear(c, &self.bare)?)?.transpose(),
                        ))
                    })?
                    .vector(c, self.n, source)?
                };
                covector(c, &v)?
            }
            Some((Head::Wedge, [_, x, y])) => wedge(c, &self.direction(x)?, &self.direction(y)?)?,
            Some((Head::CrossDual | Head::ExteriorDual, [_, b])) => {
                dual(c, &apply(c, &self.bare, b)?)?
            }
            _ if is_point(x) => {
                let point = if self.rotation.is_some() {
                    self.rotate(x)?
                } else {
                    crate::point(c, self.linear()?.times(c, &components(c, x)?)?)?
                };
                if rotation::is_rotation(&self.bare) {
                    point
                } else {
                    let shift = cached(&self.translation, || translation(c, &self.bare))?;
                    add(c, &point, shift)?
                }
            }
            _ if is_vector(x) => self.direction(x)?,
            _ => {
                return Err(Error::Type(
                    "a transform expects a vector, point or exterior value".into(),
                ));
            }
        })
    }

    fn linear(&self) -> Result<&Rows> {
        cached(&self.linear, || {
            Ok(Rows::new(self.c, &linear(self.c, &self.bare)?))
        })
    }

    fn direction(&self, v: &Expr) -> Result<Expr> {
        if self.rotation.is_some() {
            self.rotate(v)
        } else {
            self.linear()?.vector(self.c, self.n, v)
        }
    }

    /// `rotation::apply` with the rotation matrix and its guard computed once.
    fn rotate(&self, x: &Expr) -> Result<Expr> {
        let c = self.c;
        let Some(r) = &self.rotation else {
            return Err(Error::Type("expected a rigid transform".into()));
        };
        let Some(xs) = cartesian(x) else {
            return rotation::apply(c, r, x);
        };
        same_dimension(self.n, xs.len())?;
        if matches!(parts(r), Some((Head::RotationIdentity, _))) {
            return Ok(x.clone());
        }
        let prepared = cached(&self.rotation_rows, || {
            Ok(match parts(r) {
                Some((Head::RotationSymbol | Head::PoseRotation, _)) => None,
                _ => Some((
                    Rows::new(c, &rotation::to_matrix(c, r)?),
                    c.and_or(true, holes(c, r)?)?,
                )),
            })
        })?;
        let Some((rows, guard)) = prepared else {
            return rotation::apply(c, r, x);
        };
        let ys = rows
            .times(c, xs)?
            .iter()
            .map(|y| rotation::guard_value(c, y, guard))
            .collect::<Result<_>>()?;
        coordinates(
            c,
            if is_vector(x) {
                Head::Vector
            } else {
                Head::Point
            },
            ys,
        )
    }
}

/// Apply `t` to every value, doing the per-transform work once.
pub fn apply_all(c: &Context, t: &Expr, xs: &[Expr]) -> Result<Vec<Expr>> {
    let applier = Applier::new(c, t)?;
    xs.iter().map(|x| applier.apply(x)).collect()
}
