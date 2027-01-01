//! The transformation equations of a system to its parent, their inverse,
//! and the Lame coefficients: for the predefined systems (cartesian,
//! spherical, cylindrical), for a rotation and translation, and for
//! systems given by equations (a `Lambda`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{TransKind, sys_parent, sys_transformation, trans_kind};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::matrix_data::Matrix;
use crate::value_error;

/// The parsed transformation of a system.
enum Equations {
    Cartesian,
    Spherical,
    Cylindrical,
}

fn predefined(name: &str) -> Option<Equations> {
    Some(match name {
        "cartesian" => Equations::Cartesian,
        "spherical" => Equations::Spherical,
        "cylindrical" => Equations::Cylindrical,
        _ => return None,
    })
}

/// The name of a predefined system is one SymPy knows.
pub(crate) fn check_predefined(name: &str) -> Result<()> {
    match predefined(name) {
        Some(_) => Ok(()),
        None => Err(value_error(
            "Wrong set of parameters.Type of coordinate system is defined",
        )),
    }
}

fn str_name(t: &Expr) -> &str {
    match t.node() {
        Node::Str(s) => s,
        _ => "",
    }
}

/// The value of an inverse transformation.
pub enum InverseAt {
    Tuple(Vec<Expr>),
    Matrix(Matrix),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CoordsysCurvilinearContext {
    /// `transformation_to_parent()`: the parent's coordinates in terms of
    /// the system's base scalars.
    fn transformation_to_parent(&self, sys: &Expr) -> Result<Vec<Expr>>;
    /// The inverse transformation of a system at the parent's coordinates
    /// `(x, y, z)` (`transformation_from_parent_function()(x, y, z)`): a
    /// tuple, or for a rotation and translation the column matrix SymPy
    /// gives.
    fn inverse_transformation_at(&self, sys: &Expr, v: &[Expr; 3]) -> Result<InverseAt>;
    /// `lame_coefficients()`.
    fn lame_coefficients(&self, sys: &Expr) -> Result<Vec<Expr>>;
    /// `_check_orthogonality(equations)`: whether transformation equations
    /// give an orthogonal coordinate system.
    fn check_orthogonality(&self, lam: &Expr) -> Result<bool>;
}

impl CoordsysCurvilinearContext for crate::Context {
    fn transformation_to_parent(&self, sys: &Expr) -> Result<Vec<Expr>> {
        let scalars = self.base_scalars(sys);
        self.transformation_at(sys, &scalars)
    }
    fn inverse_transformation_at(&self, sys: &Expr, v: &[Expr; 3]) -> Result<InverseAt> {
        let t = sys_transformation(sys);
        let [x, y, z] = v;
        Ok(match trans_kind(t) {
            TransKind::Predefined => InverseAt::Tuple(match predefined(str_name(t)) {
                Some(Equations::Cartesian) => v.to_vec(),
                Some(Equations::Spherical) => {
                    let r2 = self.add_(vec![self.square(x), self.square(y), self.square(z)]);
                    let r = self.sqrt_of(&r2);
                    vec![
                        r.clone(),
                        self.func_(Func::Acos, vec![self.div_(z, &r)]),
                        self.func_(Func::Atan2, vec![y.clone(), x.clone()]),
                    ]
                }
                Some(Equations::Cylindrical) => vec![
                    self.sqrt_of(&self.add_(vec![self.square(x), self.square(y)])),
                    self.func_(Func::Atan2, vec![y.clone(), x.clone()]),
                    z.clone(),
                ],
                None => {
                    return Err(value_error(
                        "Wrong set of parameters.Type of coordinate system is defined",
                    ));
                }
            }),
            TransKind::Rotation => {
                let l = self.projections(&self.sys_location(sys))?;
                let rot = self.parent_rotation(sys);
                let shifted: Vec<Expr> = v.iter().zip(&l).map(|(a, b)| self.sub_(a, b)).collect();
                InverseAt::Matrix(self.matrix_multiply(&rot, &Matrix::new(3, 1, shifted), None))
            }
            TransKind::Lambda => InverseAt::Tuple(self.solve_inverse(sys, v)?),
        })
    }
    fn lame_coefficients(&self, sys: &Expr) -> Result<Vec<Expr>> {
        let t = sys_transformation(sys);
        let [a, b, _] = self.base_scalars(sys);
        let one = self.one();
        Ok(match trans_kind(t) {
            TransKind::Rotation => vec![one.clone(), one.clone(), one],
            TransKind::Predefined => match predefined(str_name(t)) {
                Some(Equations::Cartesian) => vec![one.clone(), one.clone(), one],
                Some(Equations::Spherical) => {
                    vec![one, a.clone(), self.mul_(vec![a, self.sin_of(&b)])]
                }
                Some(Equations::Cylindrical) => vec![one.clone(), a, one],
                None => {
                    return Err(value_error(
                        "Wrong set of parameters. Type of coordinate system is not defined",
                    ));
                }
            },
            TransKind::Lambda => self.lambda_lame(t, &self.base_scalars(sys))?,
        })
    }
    fn check_orthogonality(&self, lam: &Expr) -> Result<bool> {
        let v: Vec<Expr> = ["x1", "x2", "x3"]
            .iter()
            .map(|n| self.dummy(Some(n), &[], None))
            .collect::<Result<_>>()?;
        let eqs = self.lambda_call_tuple(lam, &v)?;
        if eqs.len() < 3 {
            return Err(Error::Index("tuple index out of range".into()));
        }
        let mut cols = Vec::with_capacity(3);
        for x in &v {
            cols.push(
                eqs[..3]
                    .iter()
                    .map(|e| self.diff1(e, x))
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        let opts = crate::build_simplify::SimplifyOpts::default();
        for c in &cols {
            if self.simplify(&self.add_(c.clone()), opts)?.is_zero() {
                return Ok(false);
            }
        }
        let dot = |a: &[Expr], b: &[Expr]| {
            self.add_(
                a.iter()
                    .zip(b)
                    .map(|(x, y)| self.mul_(vec![x.clone(), y.clone()]))
                    .collect(),
            )
        };
        for (p, q) in [(0, 1), (1, 2), (2, 0)] {
            if !self.simplify(&dot(&cols[p], &cols[q]), opts)?.is_zero() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CoordsysCurvilinearContextInternal {
    /// `lam(*args)` for a `Lambda` of three variables whose body is a
    /// tuple of three expressions.
    fn lambda_call_tuple(&self, lam: &Expr, args: &[Expr]) -> Result<Vec<Expr>>;
    fn sin_of(&self, e: &Expr) -> Expr;
    fn cos_of(&self, e: &Expr) -> Expr;
    /// The equations of a predefined system at `(a, b, c)`.
    fn predefined_equations(&self, name: &str, v: &[Expr; 3]) -> Result<Vec<Expr>>;
    /// The transformation equations of a system at `v`.
    fn transformation_at(&self, sys: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>>;
    fn square(&self, e: &Expr) -> Expr;
    fn sqrt_of(&self, e: &Expr) -> Expr;
    /// `_calculate_inv_trans_equations`: the transformation equations of a
    /// `Lambda` system solved for its coordinates by `solve`, at `v`.
    fn solve_inverse(&self, sys: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>>;
    /// The Lame coefficients of transformation equations at `v`.
    fn lambda_lame(&self, lam: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>>;
}

impl CoordsysCurvilinearContextInternal for crate::Context {
    fn lambda_call_tuple(&self, lam: &Expr, args: &[Expr]) -> Result<Vec<Expr>> {
        let (sig, body) = self.lambda_parts(lam)?;
        let (sig, body) = (&sig, &body);
        if sig.args().len() != args.len() {
            return Err(Error::Type(format!(
                "{lam} takes exactly {} arguments ({} given)",
                sig.args().len(),
                args.len()
            )));
        }
        let pairs: Vec<(Expr, Expr)> = sig
            .args()
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();
        let r = self.replace_free(body, &pairs)?;
        match r.node() {
            Node::Compound(Compound::Tuple, a) => Ok(a.to_vec()),
            _ => Ok(vec![r]),
        }
    }
    fn sin_of(&self, e: &Expr) -> Expr {
        self.func_(Func::Sin, vec![e.clone()])
    }
    fn cos_of(&self, e: &Expr) -> Expr {
        self.func_(Func::Cos, vec![e.clone()])
    }
    fn predefined_equations(&self, name: &str, v: &[Expr; 3]) -> Result<Vec<Expr>> {
        let [a, b, c] = v;
        Ok(match predefined(name) {
            Some(Equations::Cartesian) => v.to_vec(),
            Some(Equations::Spherical) => {
                let rs = self.mul_(vec![a.clone(), self.sin_of(b)]);
                vec![
                    self.mul_(vec![rs.clone(), self.cos_of(c)]),
                    self.mul_(vec![rs, self.sin_of(c)]),
                    self.mul_(vec![a.clone(), self.cos_of(b)]),
                ]
            }
            Some(Equations::Cylindrical) => vec![
                self.mul_(vec![a.clone(), self.cos_of(b)]),
                self.mul_(vec![a.clone(), self.sin_of(b)]),
                c.clone(),
            ],
            None => {
                return Err(value_error(
                    "Wrong set of parameters.Type of coordinate system is defined",
                ));
            }
        })
    }
    fn transformation_at(&self, sys: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>> {
        let t = sys_transformation(sys);
        match trans_kind(t) {
            TransKind::Predefined => self.predefined_equations(str_name(t), v),
            TransKind::Lambda => self.lambda_call_tuple(t, v),
            TransKind::Rotation => {
                // The stored rotation maps parent components to this basis;
                // coordinate equations to the parent use the transpose.
                let rot = self.parent_rotation(sys).transpose();
                let col = Matrix::new(3, 1, v.to_vec());
                let r = self.matrix_multiply(&rot, &col, None).data;
                let Some(parent) = sys_parent(sys) else {
                    return Ok(r);
                };
                let location = self.sys_location(sys);
                let mut out = Vec::with_capacity(3);
                for (x, i) in r.iter().zip(self.base_vectors(parent)) {
                    let d = self.vec_dot(&location, &i)?;
                    out.push(self.add_(vec![x.clone(), d]));
                }
                Ok(out)
            }
        }
    }
    fn square(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.int(2))
    }
    fn sqrt_of(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.rat(crate::Integer::ONE, crate::Integer::Small(2)))
    }
    fn solve_inverse(&self, sys: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>> {
        let unknowns: Vec<Expr> = ["x1", "x2", "x3"]
            .iter()
            .map(|n| self.dummy(Some(n), &[], None))
            .collect::<Result<_>>()?;
        let u = [
            unknowns[0].clone(),
            unknowns[1].clone(),
            unknowns[2].clone(),
        ];
        let eqs = self.transformation_at(sys, &u)?;
        let solved = match crate::ext::solve::solve_dicts(self, &unknowns, v, &eqs) {
            Err(Error::NotImplemented(_)) => Err(Error::NotImplemented(
                "the transformation of the coordinate system can't be inverted".into(),
            )),
            solved => solved,
        };
        let solved = solved?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        unknowns
            .iter()
            .map(|x| {
                solved
                    .iter()
                    .find(|(k, _)| k == x)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| Error::Key(x.to_string()))
            })
            .collect()
    }
    fn lambda_lame(&self, lam: &Expr, v: &[Expr; 3]) -> Result<Vec<Expr>> {
        let eqs = self.lambda_call_tuple(lam, v)?;
        let mut out = Vec::with_capacity(3);
        for x in v {
            let mut squares = Vec::with_capacity(3);
            for e in eqs.iter().take(3) {
                squares.push(self.square(&self.diff1(e, x)?));
            }
            out.push(self.sqrt_of(&self.add_(squares)));
        }
        Ok(out)
    }
}
