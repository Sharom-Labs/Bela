//! Refraction and imaging formulas (`utils.py`): refraction through a
//! plane surface (Snell's law in vector form), deviation, Fresnel
//! coefficients and the mirror and lens equations. Media arrive here as
//! their refractive indices.
use crate::expr::{Compound, Func, Node, Special};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Number, Result};
use bela_geometry::GArg;
use bela_geometry::GVal;
use bela_geometry::GeomClass;
use bela_geometry::class;
#[allow(unused_imports)]
use bela_geometry::prelude::*;
use bela_matrix::Conjugate;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// A ray-like argument (`incident`, `normal`, `plane`) as passed in.
#[derive(Clone, Debug)]
pub enum Incident {
    None,
    /// A Python number or other object `float()` accepts: its value, and
    /// whether `Float()` accepts it too (a SymPy or Python number).
    Angle(f64, bool),
    /// A `Matrix` or a sequence (as a column).
    Vector(Matrix),
    /// Any other SymPy object (a `Ray3D` or a `Plane`, say).
    Expr(Expr),
    /// Anything else.
    Other,
}

/// The result of `refraction_angle`.
#[derive(Clone, Debug)]
pub enum Refracted {
    Expr(Expr),
    Matrix(Matrix),
}

/// A Python value in a formula with Python's arithmetic: `int` and
/// `float` operands stay Python numbers until they meet an expression.
#[derive(Clone, Debug)]
pub enum PyScalar {
    Int(i64),
    Float(f64),
    Expr(Expr),
}

/// A mirror or lens equation in its two given quantities.
type Formula = fn(&Context, &Expr, &Expr) -> Result<Expr>;

fn is_class(e: &Expr, g: GeomClass) -> bool {
    class(e) == Some(g)
}

fn type_error(msg: &str) -> Error {
    Error::Type(msg.into())
}

/// Whether `e` is a SymPy `Number` (what `Float()` accepts).
pub fn is_number(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_) | Number::Float(_))
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OpticsUtilsContext {
    /// `critical_angle(n1, n2)`.
    fn optics_critical_angle(&self, n1: &Expr, n2: &Expr) -> Result<Expr>;
    /// `brewster_angle(n1, n2)`.
    fn optics_brewster_angle(&self, n1: &Expr, n2: &Expr) -> Result<Expr>;
    /// `refraction_angle(incident, medium1, medium2, normal, plane)`.
    fn optics_refraction_angle(
        &self,
        incident: &Incident,
        n1: &Expr,
        n2: &Expr,
        normal: &Incident,
        plane: &Incident,
    ) -> Result<Refracted>;
    /// `deviation(incident, medium1, medium2, normal, plane)`; `None` for
    /// total internal reflection.
    fn optics_deviation(
        &self,
        incident: &Incident,
        n1: &Expr,
        n2: &Expr,
        normal: &Incident,
        plane: &Incident,
    ) -> Result<Option<Expr>>;
    /// `fresnel_coefficients(angle_of_incidence, n1, n2)`.
    fn optics_fresnel_coefficients(&self, a: &Expr, n1: &Expr, n2: &Expr) -> Result<Vec<Expr>>;
    /// `lens_makers_formula(n_lens, n_surr, r1, r2, d=0)`.
    fn optics_lens_makers_formula(
        &self,
        n_lens: &Expr,
        n_surr: &Expr,
        r1: &PyScalar,
        r2: &PyScalar,
        d: &Expr,
    ) -> Result<Expr>;
    /// `mirror_formula` (`lens = false`) or `lens_formula` with two of
    /// `focal_length`, `u` and `v`.
    fn optics_mirror_lens(
        &self,
        lens: bool,
        focal_length: Option<&Expr>,
        u: Option<&Expr>,
        v: Option<&Expr>,
    ) -> Result<Expr>;
    /// `hyperfocal_distance(f, N, c)`.
    fn optics_hyperfocal_distance(&self, f: &Expr, n: &Expr, c: &Expr) -> Result<Expr>;
    /// `transverse_magnification(si, so)`.
    fn optics_transverse_magnification(&self, si: &Expr, so: &Expr) -> Result<Expr>;
}

impl OpticsUtilsContext for crate::Context {
    fn optics_critical_angle(&self, n1: &Expr, n2: &Expr) -> Result<Expr> {
        if self.models_truth(Compound::StrictGreaterThan, n2, n1)? {
            return Err(Error::InvalidArgument(
                "Total internal reflection impossible for n1 < n2".into(),
            ));
        }
        self.func(Func::Asin, &[self.div(n2, n1)?])
    }
    fn optics_brewster_angle(&self, n1: &Expr, n2: &Expr) -> Result<Expr> {
        self.func(Func::Atan2, &[n2.clone(), n1.clone()])
    }
    fn optics_refraction_angle(
        &self,
        incident: &Incident,
        n1: &Expr,
        n2: &Expr,
        normal: &Incident,
        plane: &Incident,
    ) -> Result<Refracted> {
        let critical = match self.optics_critical_angle(n1, n2) {
            Ok(c) => Some(c),
            Err(Error::InvalidArgument(_) | Error::Type(_) | Error::RelationalTruth(_)) => None,
            Err(e) => return Err(e),
        };
        if let Incident::Angle(angle, _) = incident {
            if !matches!(normal, Incident::None) || !matches!(plane, Incident::None) {
                return Err(Error::InvalidArgument(
                    "Normal/plane not allowed if incident is an angle".into(),
                ));
            }
            // Compare the binary float against exact pi/2, as SymPy does:
            // float(pi/2) lies just below it, not at the excluded endpoint.
            let a = self.float(*angle);
            if !(0.0 <= *angle
                && self.models_truth(
                    Compound::StrictLessThan,
                    &a,
                    &self.div(&self.special(Special::Pi), &self.int(2))?,
                )?)
            {
                return Err(Error::InvalidArgument(
                    "Angle of incidence not in range [0:pi/2)".into(),
                ));
            }
            if let Some(c) = &critical
                && self.models_truth(Compound::StrictGreaterThan, &a, c)?
            {
                return Err(Error::InvalidArgument(
                    "Ray undergoes total internal reflection".into(),
                ));
            }
            let s = self.mul([n1.clone(), self.func(Func::Sin, &[a])?])?;
            return Ok(Refracted::Expr(
                self.func(Func::Asin, &[self.div(&s, n2)?])?,
            ));
        }
        if !matches!(plane, Incident::None) && !matches!(normal, Incident::None) {
            return Err(Error::InvalidArgument(
                "Either plane or normal is acceptable.".into(),
            ));
        }
        let mut incident_v = self.optics_vector(incident, "incident")?;
        let ray = match incident {
            Incident::Expr(e) if is_class(e, GeomClass::Ray3D) => Some(e),
            _ => None,
        };
        let mut point = None;
        let mut normal_v = match plane {
            Incident::None => match normal {
                Incident::Vector(m) => m.clone(),
                Incident::Expr(n) if is_class(n, GeomClass::Ray3D) => {
                    if let Some(r) = ray {
                        let pts = self.geom_intersection(
                            &[GArg::Expr(r.clone()), GArg::Expr(n.clone())],
                            false,
                        )?;
                        match pts.into_iter().next() {
                            Some(p) => point = Some(p),
                            None => {
                                return Err(Error::InvalidArgument(
                                    "Normal isn't concurrent with the incident ray.".into(),
                                ));
                            }
                        }
                    }
                    self.optics_direction(n)?
                }
                _ => return Err(type_error("Normal should be a Matrix, Ray3D, or sequence")),
            },
            Incident::Expr(p) if is_class(p, GeomClass::Plane) => {
                if let Some(r) = ray {
                    let hit = self.geom_call(
                        "intersection",
                        &GArg::Expr(p.clone()),
                        &[GArg::Expr(r.clone())],
                        &[],
                        None,
                    )?;
                    point = Some(match hit {
                        GVal::List(v) | GVal::Tuple(v) => match v.into_iter().next() {
                            Some(GVal::Expr(e)) => e,
                            _ => return Err(Error::Index("list index out of range".into())),
                        },
                        _ => return Err(Error::Index("list index out of range".into())),
                    });
                }
                self.optics_plane_normal(p)?
            }
            _ => {
                return Err(type_error(
                    "plane should be an instance of geometry.plane.Plane",
                ));
            }
        };
        let eta = self.div(n1, n2)?;
        let mag_incident = self.optics_norm(&incident_v)?;
        let mag_normal = self.optics_norm(&normal_v)?;
        incident_v = self.optics_scale_down(&incident_v, &mag_incident)?;
        normal_v = self.optics_scale_down(&normal_v, &mag_normal)?;
        let c1 = self.neg(&self.matrix_dot(&incident_v, &normal_v, Conjugate::None)?)?;
        let two = self.int(2);
        let cs2 = self.sub(
            &self.one(),
            &self.mul([
                self.pow(&eta, &two)?,
                self.sub(&self.one(), &self.pow(&c1, &two)?)?,
            ])?,
        )?;
        if crate::assume::ask(&cs2, crate::assume::Fact::Negative) == Some(true) {
            return Ok(Refracted::Expr(self.zero()));
        }
        let k = self.sub(&self.mul([eta.clone(), c1])?, &self.sqrt(&cs2)?)?;
        let drs = self.matrix_add(
            &self.matrix_scalar_mul(&incident_v, &eta, true),
            &self.matrix_scalar_mul(&normal_v, &k, true),
        );
        let drs = self.matrix_scalar_mul(&drs, &mag_incident, false);
        match point {
            None => Ok(Refracted::Matrix(drs)),
            Some(p) => {
                let kw = [(
                    "direction_ratio".to_string(),
                    GArg::Seq(drs.data.into_iter().map(GArg::Expr).collect()),
                )];
                Ok(Refracted::Expr(self.geom_new(
                    "Ray3D",
                    &[GArg::Expr(p)],
                    &kw,
                )?))
            }
        }
    }
    fn optics_deviation(
        &self,
        incident: &Incident,
        n1: &Expr,
        n2: &Expr,
        normal: &Incident,
        plane: &Incident,
    ) -> Result<Option<Expr>> {
        let refracted = self.optics_refraction_angle(incident, n1, n2, normal, plane)?;
        if let Incident::Angle(angle, true) = incident {
            let Refracted::Expr(r) = &refracted else {
                return Err(type_error("cannot convert a Matrix to float"));
            };
            let value = match r.as_number() {
                Some(n) => n.to_f64(),
                None if r.is_constant() => crate::numeric::complex_value(r)
                    .filter(|v| v.im == 0.0)
                    .map(|v| v.re)
                    .ok_or_else(|| type_error("Cannot convert expression to float"))?,
                None => return Err(type_error("Cannot convert expression to float")),
            };
            return Ok(Some(self.sub(&self.float(value), &self.float(*angle))?));
        }
        let mut refracted = match refracted {
            Refracted::Expr(e) if e.is_zero() => return Ok(None),
            Refracted::Expr(e) if is_class(&e, GeomClass::Ray3D) => self.optics_direction(&e)?,
            Refracted::Expr(e) => Matrix::new(1, 1, vec![e]),
            Refracted::Matrix(m) => m,
        };
        let mut incident_v = self.optics_vector(incident, "incident")?;
        let mut normal_v = match plane {
            Incident::Expr(p) => self.optics_plane_normal(p)?,
            _ => self.optics_vector(normal, "normal")?,
        };
        let mag_incident = self.optics_norm(&incident_v)?;
        let mag_normal = self.optics_norm(&normal_v)?;
        let mag_refracted = self.optics_norm(&refracted)?;
        incident_v = self.optics_scale_down(&incident_v, &mag_incident)?;
        normal_v = self.optics_scale_down(&normal_v, &mag_normal)?;
        refracted = self.optics_scale_down(&refracted, &mag_refracted)?;
        let i = self.func(
            Func::Acos,
            &[self.matrix_dot(&incident_v, &normal_v, Conjugate::None)?],
        )?;
        let r = self.func(
            Func::Acos,
            &[self.matrix_dot(&refracted, &normal_v, Conjugate::None)?],
        )?;
        Ok(Some(self.sub(&i, &r)?))
    }
    fn optics_fresnel_coefficients(&self, a: &Expr, n1: &Expr, n2: &Expr) -> Result<Vec<Expr>> {
        let twice = self.mul([self.int(2), a.clone()])?;
        if !(self.models_truth(Compound::LessThan, &self.zero(), &twice)?
            && self.models_truth(Compound::StrictLessThan, &twice, &self.special(Special::Pi))?)
        {
            return Err(Error::InvalidArgument(
                "Angle of incidence not in range [0:pi/2)".into(),
            ));
        }
        let f = |g: Func, e: &Expr| self.func(g, std::slice::from_ref(e));
        let r = f(
            Func::Asin,
            &self.div(&self.mul([n1.clone(), f(Func::Sin, a)?])?, n2)?,
        )?;
        let onset = match self.optics_critical_angle(n1, n2) {
            Ok(c) => Some(c),
            Err(Error::InvalidArgument(_)) => None,
            Err(e) => return Err(e),
        };
        let below = match &onset {
            None => true,
            Some(c) => self.models_truth(Compound::StrictGreaterThan, c, a)?,
        };
        if below {
            let (diff, sum) = (self.sub(a, &r)?, self.add([a.clone(), r.clone()])?);
            let r_s = self.div(&self.neg(&f(Func::Sin, &diff)?)?, &f(Func::Sin, &sum)?)?;
            let r_p = self.div(&f(Func::Tan, &diff)?, &f(Func::Tan, &sum)?)?;
            let num = self.mul([
                self.mul([self.int(2), f(Func::Sin, &r)?])?,
                f(Func::Cos, a)?,
            ])?;
            let t_s = self.div(&num, &f(Func::Sin, &sum)?)?;
            let t_p = self.div(
                &num,
                &self.mul([f(Func::Sin, &sum)?, f(Func::Cos, &diff)?])?,
            )?;
            return Ok(vec![r_p, r_s, t_p, t_s]);
        }
        let n = self.div(n2, n1)?;
        let two = self.int(2);
        let i = self.imaginary_unit();
        let root = self.mul([
            i,
            self.sqrt(&self.sub(&self.pow(&f(Func::Sin, a)?, &two)?, &self.pow(&n, &two)?)?)?,
        ])?;
        let ratio = |c: &Expr| -> Result<Expr> {
            let q = self.div(&self.sub(c, &root)?, &self.add([c.clone(), root.clone()])?)?;
            self.cancel(&q, &[])
        };
        let cos_a = f(Func::Cos, a)?;
        let r_s = ratio(&cos_a)?;
        let r_p = ratio(&self.mul([self.pow(&n, &two)?, cos_a])?)?;
        Ok(vec![r_p, r_s])
    }
    fn optics_lens_makers_formula(
        &self,
        n_lens: &Expr,
        n_surr: &Expr,
        r1: &PyScalar,
        r2: &PyScalar,
        d: &Expr,
    ) -> Result<Expr> {
        let diff = self.sub(n_lens, n_surr)?;
        let curvature =
            self.optics_py_sub(&self.optics_py_recip(r1)?, &self.optics_py_recip(r2)?)?;
        let thick = self.div(
            &self.mul([diff.clone(), d.clone()])?,
            &self.mul([
                self.mul([n_lens.clone(), self.optics_py_expr(r1)])?,
                self.optics_py_expr(r2),
            ])?,
        )?;
        let total = self.add([self.optics_py_expr(&curvature), thick])?;
        let power = self.mul([self.div(&diff, n_surr)?, total])?;
        let focal = self.div(&self.one(), &power)?;
        if matches!(focal.node(), Node::Special(Special::ComplexInfinity)) {
            return Ok(self.special(Special::Infinity));
        }
        Ok(focal)
    }
    fn optics_mirror_lens(
        &self,
        lens: bool,
        focal_length: Option<&Expr>,
        u: Option<&Expr>,
        v: Option<&Expr>,
    ) -> Result<Expr> {
        let none = || type_error("unsupported operand type(s) for *: 'NoneType' and 'NoneType'");
        // The two given quantities, the inner limit's first, and the
        // formula in them.
        let (a, b, names, formula): (_, _, _, Formula) = match (focal_length, u, v) {
            (None, u, v) => (
                u,
                v,
                ("u", "v"),
                if lens {
                    |c: &Context, u: &Expr, v: &Expr| {
                        c.div(&c.mul([v.clone(), u.clone()])?, &c.sub(u, v)?)
                    }
                } else {
                    |c: &Context, u: &Expr, v: &Expr| {
                        c.div(
                            &c.mul([v.clone(), u.clone()])?,
                            &c.add([v.clone(), u.clone()])?,
                        )
                    }
                },
            ),
            (Some(f), None, v) => (
                v,
                Some(f),
                ("v", "f"),
                if lens {
                    |c: &Context, v: &Expr, f: &Expr| {
                        c.div(&c.mul([v.clone(), f.clone()])?, &c.sub(f, v)?)
                    }
                } else {
                    |c: &Context, v: &Expr, f: &Expr| {
                        c.div(&c.mul([v.clone(), f.clone()])?, &c.sub(v, f)?)
                    }
                },
            ),
            (Some(f), u, None) => (
                u,
                Some(f),
                ("u", "f"),
                if lens {
                    |c: &Context, u: &Expr, f: &Expr| {
                        c.div(
                            &c.mul([u.clone(), f.clone()])?,
                            &c.add([u.clone(), f.clone()])?,
                        )
                    }
                } else {
                    |c: &Context, u: &Expr, f: &Expr| {
                        c.div(&c.mul([u.clone(), f.clone()])?, &c.sub(u, f)?)
                    }
                },
            ),
            (Some(_), Some(_), Some(_)) => {
                return Err(Error::InvalidArgument(
                    "Please provide only two parameters".into(),
                ));
            }
        };
        let (a, b) = (a.ok_or_else(none)?, b.ok_or_else(none)?);
        let is_oo = |e: &Expr| matches!(e.node(), Node::Special(Special::Infinity));
        let oo = self.special(Special::Infinity);
        let (sa, sb) = (self.symbol(names.0), self.symbol(names.1));
        match (is_oo(a), is_oo(b)) {
            (true, true) => {
                let inner = self.limit(&formula(self, &sa, &sb)?, &sa, &oo, "-")?;
                self.limit(&inner, &sb, &oo, "-")
            }
            (true, false) => self.limit(&formula(self, &sa, b)?, &sa, &oo, "-"),
            (false, true) => self.limit(&formula(self, a, &sb)?, &sb, &oo, "-"),
            (false, false) => formula(self, a, b),
        }
    }
    fn optics_hyperfocal_distance(&self, f: &Expr, n: &Expr, c: &Expr) -> Result<Expr> {
        let k = self.div(&self.one(), &self.mul([n.clone(), c.clone()])?)?;
        self.mul([k, self.pow(f, &self.int(2))?])
    }
    fn optics_transverse_magnification(&self, si: &Expr, so: &Expr) -> Result<Expr> {
        self.neg(&self.div(si, so)?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait OpticsUtilsContextInternal {
    fn optics_py_expr(&self, x: &PyScalar) -> Expr;
    /// `1/x` in Python.
    fn optics_py_recip(&self, x: &PyScalar) -> Result<PyScalar>;
    /// `a - b` in Python.
    fn optics_py_sub(&self, a: &PyScalar, b: &PyScalar) -> Result<PyScalar>;
    /// The direction ratio of a `Ray3D` as a column.
    fn optics_direction(&self, ray: &Expr) -> Result<Matrix>;
    /// `Matrix(plane.normal_vector)`.
    fn optics_plane_normal(&self, plane: &Expr) -> Result<Matrix>;
    /// `incident` as a vector: a `Matrix`, a sequence or a `Ray3D`.
    fn optics_vector(&self, x: &Incident, what: &str) -> Result<Matrix>;
    fn optics_norm(&self, m: &Matrix) -> Result<Expr>;
    /// `m / s` (SymPy's `m * (1/s)`).
    fn optics_scale_down(&self, m: &Matrix, s: &Expr) -> Result<Matrix>;
}

impl OpticsUtilsContextInternal for crate::Context {
    fn optics_py_expr(&self, x: &PyScalar) -> Expr {
        match x {
            PyScalar::Int(i) => self.int(*i),
            PyScalar::Float(f) => self.float(*f),
            PyScalar::Expr(e) => e.clone(),
        }
    }
    fn optics_py_recip(&self, x: &PyScalar) -> Result<PyScalar> {
        Ok(match x {
            PyScalar::Int(0) => {
                return Err(Error::ZeroDivision("division by zero".into()));
            }
            PyScalar::Float(f) if *f == 0.0 => {
                return Err(Error::ZeroDivision("float division by zero".into()));
            }
            PyScalar::Int(i) => PyScalar::Float(1.0 / *i as f64),
            PyScalar::Float(f) => PyScalar::Float(1.0 / f),
            PyScalar::Expr(e) => PyScalar::Expr(self.div(&self.one(), e)?),
        })
    }
    fn optics_py_sub(&self, a: &PyScalar, b: &PyScalar) -> Result<PyScalar> {
        let f = |x: &PyScalar| match x {
            PyScalar::Int(i) => Some(*i as f64),
            PyScalar::Float(f) => Some(*f),
            PyScalar::Expr(_) => None,
        };
        Ok(match (a, b) {
            (PyScalar::Int(x), PyScalar::Int(y)) => match x.checked_sub(*y) {
                Some(d) => PyScalar::Int(d),
                None => PyScalar::Expr(self.sub(&self.int(*x), &self.int(*y))?),
            },
            _ => match (f(a), f(b)) {
                (Some(x), Some(y)) => PyScalar::Float(x - y),
                _ => PyScalar::Expr(self.sub(&self.optics_py_expr(a), &self.optics_py_expr(b))?),
            },
        })
    }
    fn optics_direction(&self, ray: &Expr) -> Result<Matrix> {
        let d = self.linear_direction_ratio(ray)?;
        Ok(Matrix::new(d.len(), 1, d))
    }
    fn optics_plane_normal(&self, plane: &Expr) -> Result<Matrix> {
        let n = plane.args()[1].args().to_vec();
        Ok(Matrix::new(n.len(), 1, n))
    }
    fn optics_vector(&self, x: &Incident, what: &str) -> Result<Matrix> {
        match x {
            Incident::Vector(m) => Ok(m.clone()),
            Incident::Expr(e) if is_class(e, GeomClass::Ray3D) => self.optics_direction(e),
            _ => Err(type_error(&format!(
                "{what} should be a Matrix, Ray3D, or sequence"
            ))),
        }
    }
    fn optics_norm(&self, m: &Matrix) -> Result<Expr> {
        let squares = m
            .data
            .iter()
            .map(|e| self.pow(e, &self.int(2)))
            .collect::<Result<Vec<_>>>()?;
        self.sqrt(&self.add(squares)?)
    }
    fn optics_scale_down(&self, m: &Matrix, s: &Expr) -> Result<Matrix> {
        Ok(self.matrix_scalar_mul(m, &self.div(&self.one(), s)?, false))
    }
}
