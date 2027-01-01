//! Eigenvalues, eigenvectors and the Jordan form as SymPy's
//! `sympy/matrices/eigen.py` computes them: `eigenvals` from the roots
//! of each strongly connected block's characteristic polynomial,
//! `eigenvects` from `_eigenvects_DOM` with the roots of each irreducible
//! factor substituted, and `jordan_form` from the nullity chains of
//! `(A - λI)**k`.
use crate::eigen::EigenContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyNumericFactorsContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::eigen::EigenPart;
use super::{MResult, Matrix, MatrixError, PowMethod, Structure};
use crate::display::to_str;
use crate::expr::{Context, Expr};
use crate::number::Number;
use crate::order::sort_key;
use crate::traverse::has_float;
use bela_polytools::roots::RootsOpts;

/// The message of `eigenvals` when a block's eigenvalues aren't all
/// found in radicals.
const EIGENVALS_ERROR: &str = "It is not always possible to express the eigenvalues of a matrix \
    of size 5x5 or higher in radicals. We have CRootOf, but domains other than the rationals \
    are not currently supported. If there are no symbols in the matrix, it should still be \
    possible to compute numeric approximations of the eigenvalues using M.evalf().eigenvals() \
    or M.charpoly().nroots().";

/// `M.eigenvals()`: `{value: multiplicity}` in SymPy's dict order, or the
/// values repeated (`multiple=True`).
pub enum Eigenvals {
    Dict(Vec<(Expr, usize)>),
    List(Vec<Expr>),
}

/// One `(value, multiplicity, basis)` of `M.eigenvects()`.
pub type Eigenvect = (Expr, usize, Vec<Matrix>);

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn check_no_floats(m: &Matrix, what: &str) -> MResult<()> {
    if m.data.iter().any(has_float) {
        return Err(MatrixError::NotImplemented(format!(
            "{what} of a matrix with Floats (SymPy uses mpmath or nsimplify)"
        )));
    }
    Ok(())
}

fn bump(d: &mut Vec<(Expr, usize)>, k: Expr, v: usize) {
    match d.iter_mut().find(|(r, _)| *r == k) {
        Some(e) => e.1 += v,
        None => d.push((k, v)),
    }
}

/// `sorted(xs, key=default_sort_key)`.
fn sorted_keys(mut xs: Vec<Expr>) -> Vec<Expr> {
    xs.sort_by_cached_key(sort_key);
    xs
}

/// The `(A - λI)**k` of one Jordan form computation, cached as SymPy's
/// `mat_cache`.
struct Jordan<'a> {
    ctx: &'a Context,
    m: &'a Matrix,
    mats: Vec<((Expr, usize), Matrix)>,
}

impl Jordan<'_> {
    fn get(&self, v: &Expr, k: usize) -> Option<Matrix> {
        self.mats
            .iter()
            .find(|((x, p), _)| x == v && *p == k)
            .map(|(_, m)| m.clone())
    }

    /// `eig_mat(val, pow)`.
    fn eig_mat(&mut self, v: &Expr, k: usize) -> MResult<Matrix> {
        if let Some(m) = self.get(v, k) {
            return Ok(m);
        }
        let c = self.ctx;
        if matches!(v.node(), crate::Node::Special(crate::Special::NaN)) {
            // `val*M.eye(M.rows)` is nan itself (`NaN.__mul__`), which a
            // matrix doesn't subtract.
            return Err(MatrixError::Type(
                "unsupported operand type(s) for +: 'MutableDenseMatrix' and 'NaN'".into(),
            ));
        }
        if let crate::Node::Compound(crate::expr::Compound::AccumBounds, b) = v.node() {
            // `AccumBounds.__mul__` returns AccumBounds(-oo, oo) itself
            // (whose `__rsub__` then adds the matrix), and refuses a
            // matrix otherwise.
            let whole = matches!(
                b[0].node(),
                crate::Node::Special(crate::Special::NegativeInfinity)
            ) && matches!(b[1].node(), crate::Node::Special(crate::Special::Infinity));
            let op = if whole { '+' } else { '*' };
            return Err(MatrixError::Type(format!(
                "unsupported operand type(s) for {op}: 'AccumulationBounds' and 'MutableDenseMatrix'"
            )));
        }
        let r = match (
            k.checked_sub(1).and_then(|p| self.get(v, p)),
            self.get(v, 1),
        ) {
            (Some(prev), Some(one)) if k > 1 => c.matrix_multiply(&prev, &one, None),
            _ => {
                // `mat - val*M.eye(M.rows)`, as `mat + (-(val*I))`.
                let vi = c.matrix_scalar_mul(&Matrix::eye(c, self.m.rows), v, true);
                let a = c.matrix_add(self.m, &c.matrix_neg(&vi));
                c.matrix_int_pow(&a, k)?
            }
        };
        self.mats.push(((v.clone(), k), r.clone()));
        Ok(r)
    }

    /// `nullity_chain(val, algebraic_multiplicity)`; an error when the
    /// chain is inconsistent.
    fn nullity_chain(&mut self, v: &Expr, alg: usize) -> MResult<Vec<usize>> {
        let cols = self.m.cols;
        let mut ret = vec![0usize];
        let mut nullity = cols - self.ctx.matrix_rank(&self.eig_mat(v, 1)?)?;
        let mut i = 2;
        while nullity != *ret.last().unwrap() {
            ret.push(nullity);
            if nullity == alg {
                break;
            }
            nullity = cols - self.ctx.matrix_rank(&self.eig_mat(v, i)?)?;
            i += 1;
            if nullity < *ret.last().unwrap() || nullity > alg {
                return Err(MatrixError::Matrix(String::new()));
            }
        }
        Ok(ret)
    }
}

/// `blocks_from_nullity_chain(d)`: the number of blocks of each size.
fn blocks_from_nullity_chain(d: &[usize]) -> Vec<usize> {
    let d: Vec<i64> = d.iter().map(|x| *x as i64).collect();
    let mut out: Vec<usize> = (1..d.len().saturating_sub(1))
        .map(|n| (2 * d[n] - d[n - 1] - d[n + 1]).max(0) as usize)
        .collect();
    out.push(if d.len() > 1 {
        (d[d.len() - 1] - d[d.len() - 2]).max(0) as usize
    } else {
        d[0] as usize
    });
    out
}

/// `Matrix.hstack(*columns)`.
fn hstack(ms: &[Matrix]) -> MResult<Matrix> {
    let mut it = ms.iter();
    let Some(first) = it.next() else {
        return Ok(Matrix {
            rows: 0,
            cols: 0,
            data: vec![],
        });
    };
    it.try_fold(first.clone(), |acc, m| acc.row_join(m))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait JordanContext {
    /// `M.eigenvals(error_when_incomplete, multiple=multiple,
    /// rational=rational, **roots_flags)`.
    fn matrix_eigenvals(
        &self,
        m: &Matrix,
        multiple: bool,
        error_when_incomplete: bool,
        rational: bool,
        opts: RootsOpts,
    ) -> MResult<Eigenvals>;
    fn matrix_eigenvals_tagged(
        &self,
        m: &Matrix,
        multiple: bool,
        error_when_incomplete: bool,
        rational: bool,
        opts: RootsOpts,
    ) -> MResult<(Eigenvals, Vec<bool>)>;
    /// `M.eigenvects()` (without `simplify`'s primitive vectors), sorted by
    /// value.
    fn matrix_eigenvects(&self, m: &Matrix) -> MResult<Vec<Eigenvect>>;
    /// `M.jordan_form(calc_transform)`: `(P, J)`, or just `J`.
    fn matrix_jordan_form(
        &self,
        m: &Matrix,
        calc_transform: bool,
    ) -> MResult<(Option<Matrix>, Matrix)>;
    /// `M.jordan_form(calc_transform, chop=chop)`: with Floats, of the
    /// matrix with the entries made rational (`nsimplify(rational=True)`),
    /// the results evaluated to the Floats' digits (at least 15).
    fn matrix_jordan_form_chop(
        &self,
        m: &Matrix,
        calc_transform: bool,
        chop: crate::Chop,
    ) -> MResult<(Option<Matrix>, Matrix)>;
    /// `Matrix.jordan_block(size, eigenvalue)` (the upper band).
    fn jordan_block(&self, size: usize, value: &Expr) -> Matrix;
    /// `Matrix.diag(*blocks)` of matrices.
    fn block_diag(&self, blocks: &[Matrix]) -> Matrix;
    /// `M.pow(n)` for a positive integer `n`, as `MatrixBase.pow` computes
    /// it: entrywise for a diagonal matrix, else by repeated squaring.
    fn matrix_int_pow(&self, m: &Matrix, n: usize) -> MResult<Matrix>;
    /// `str(M)` of an explicit matrix (`MatrixBase.__str__`): `Matrix(` and
    /// the rows as `str(M.tolist())`, on one line.
    fn matrix_str(&self, m: &Matrix) -> String;
}

impl JordanContext for crate::Context {
    fn matrix_eigenvals(
        &self,
        m: &Matrix,
        multiple: bool,
        error_when_incomplete: bool,
        rational: bool,
        opts: RootsOpts,
    ) -> MResult<Eigenvals> {
        self.matrix_eigenvals_tagged(m, multiple, error_when_incomplete, rational, opts)
            .map(|(values, _)| values)
    }
    fn matrix_eigenvals_tagged(
        &self,
        m: &Matrix,
        multiple: bool,
        error_when_incomplete: bool,
        rational: bool,
        opts: RootsOpts,
    ) -> MResult<(Eigenvals, Vec<bool>)> {
        let empty = || {
            if multiple {
                Eigenvals::List(vec![])
            } else {
                Eigenvals::Dict(vec![])
            }
        };
        if m.data.is_empty() {
            return Ok((empty(), vec![]));
        }
        if !m.is_square() {
            return Err(MatrixError::NonSquare(format!(
                "{} must be a square matrix.",
                self.matrix_str(m)
            )));
        }
        // Honor exactification before considering the numerical eigensolver.
        let exact;
        let m = if rational && m.data.iter().any(has_float) {
            let opts = crate::build::simplification_options::NsimplifyOpts {
                rational: Some(true),
                ..Default::default()
            };
            let data = m
                .data
                .iter()
                .map(|x| {
                    if has_float(x) {
                        self.nsimplify(x, &opts)
                    } else {
                        Ok(x.clone())
                    }
                })
                .collect::<crate::Result<Vec<_>>>()?;
            exact = Matrix::new(m.rows, m.cols, data);
            &exact
        } else {
            m
        };
        let is_dom = m.data.iter().all(is_rational);
        if self.matrix_eig_by_mpmath(m) {
            let vals = self.eigenvals_mpmath(m)?;
            let length = vals.len();
            let values = if multiple {
                Eigenvals::List(vals)
            } else {
                let mut dict = vec![];
                for v in vals {
                    bump(&mut dict, v, 1);
                }
                Eigenvals::Dict(dict)
            };
            let count = match &values {
                Eigenvals::Dict(d) => d.len(),
                _ => length,
            };
            return Ok((values, vec![false; count]));
        }
        if rational {
            check_no_floats(m, "eigenvals(rational=True)")?;
        }
        let mut dict: Vec<(Expr, usize)> = vec![];
        let mut list: Vec<Expr> = vec![];
        let mut literal_kinds = vec![];
        for b in self.matrix_scc(m)? {
            if is_dom && b.len() == 1 {
                let val = m.get(b[0], b[0]).clone();
                if multiple {
                    list.push(val);
                    literal_kinds.push(false);
                } else {
                    if !dict.iter().any(|(key, _)| *key == val) {
                        literal_kinds.push(false);
                    }
                    bump(&mut dict, val, 1);
                }
                continue;
            }
            let block = m.submatrix(&b, &b);
            let x = self.dummy(Some("lambda"), &[], None)?;
            let mut poly = self.matrix_charpoly_poly(&block, &x)?;
            // A rounded determinant can manufacture a zero eigenvalue. For
            // a bounded real 2x2 block, verify that zero with the stored
            // dyadics, not with already-rounded characteristic coefficients.
            if block.rows == 2
                && matches!(poly.dom, bela_polys::domain::Dom::RR(_))
                && self
                    .poly_all_coeffs(&poly)?
                    .last()
                    .is_some_and(|c| c.as_number().is_some_and(Number::is_zero))
                && block.data.iter().all(|e| {
                    is_rational(e)
                        || matches!(e.as_number(), Some(Number::Float(f))
                            if f.mpf().exp.to_i64().is_some_and(|n| n.unsigned_abs() <= 256)
                                && f.mpf().bc <= 256)
                })
            {
                let data = block
                    .data
                    .iter()
                    .map(|e| self.floats_to_rationals(e))
                    .collect::<crate::Result<Vec<_>>>()?;
                let exact = Matrix::new(2, 2, data);
                let exact_poly = self.matrix_charpoly_poly(&exact, &x)?;
                if self
                    .poly_all_coeffs(&exact_poly)?
                    .last()
                    .is_some_and(|c| !c.is_zero())
                {
                    poly = exact_poly;
                }
            }
            // Numerical roots bypass roots_poly's exact-domain factorization.
            // Master factors the characteristic polynomial first: extracting
            // RR content also conditions the numerical root iteration. Use
            // exact binary coefficients, not denominator-limited rational
            // approximations which can invent repeated roots. Keep other
            // coefficient domains and their existing fallbacks intact.
            let factorable = if block.rows > 1 && matches!(poly.dom, bela_polys::domain::Dom::RR(_))
            {
                let coefficients = self.poly_all_coeffs(&poly)?;
                coefficients.iter().all(|value| {
                    crate::assume::ask(value, crate::assume::Fact::Finite) == Some(true)
                }) && crate::traverse::post_order(&coefficients)
                    .iter()
                    .all(|value| {
                        !matches!(value.as_number(), Some(Number::Float(value))
                        if value.mpf().exp.abs().to_i64().is_none())
                    })
            } else {
                false
            };
            let factors = if factorable {
                let factors = self.poly_numeric_real_factors(&poly)?;
                let degree: usize = factors
                    .iter()
                    .map(|(factor, multiplicity)| {
                        bela_polys::densebasic::dmp_degree(&factor.rep, 0).max(0) as usize
                            * multiplicity
                    })
                    .sum();
                if degree == block.rows {
                    factors
                } else {
                    vec![(poly, 1)]
                }
            } else {
                vec![(poly, 1)]
            };
            for (poly, factor_multiplicity) in factors {
                let degree = bela_polys::densebasic::dmp_degree(&poly.rep, 0).max(0) as usize;
                let (merged, mut literals) =
                    self.roots_merge_tagged(self.roots_poly(&poly, opts, true)?);
                let count: usize = merged.iter().map(|(_, k)| k).sum();
                let merged = if count != degree {
                    literals.clear();
                    match self.rootof_all_roots(&poly, true) {
                        Ok(all) => {
                            let mut g: Vec<(Expr, usize)> = vec![];
                            for r in all {
                                match g.last_mut() {
                                    Some((last, k)) if *last == r => *k += 1,
                                    _ => g.push((r, 1)),
                                }
                            }
                            g
                        }
                        Err(crate::Error::NotImplemented(_)) if error_when_incomplete => {
                            return Err(MatrixError::Matrix(EIGENVALS_ERROR.into()));
                        }
                        Err(crate::Error::NotImplemented(_)) => vec![],
                        Err(e) => return Err(e.into()),
                    }
                } else {
                    merged
                };
                let merged = merged
                    .into_iter()
                    .map(|(value, multiplicity)| (value, multiplicity * factor_multiplicity))
                    .collect::<Vec<_>>();
                if multiple {
                    for value in self.roots_multiple(&merged) {
                        literal_kinds.push(literals.contains(&value));
                        list.push(value);
                    }
                } else {
                    for (k, v) in merged {
                        // Different SCCs can return distinct forms of one root.
                        // Preserve the first form, but combine its multiplicity.
                        // Expansion is not a valid identity test for formal
                        // nonfinite radicals: it can collapse distinct roots
                        // to one indeterminate form. Do not expand those
                        // roots, even speculatively for dictionary lookup.
                        let regular = |root: &Expr| {
                            !crate::traverse::post_order(std::slice::from_ref(root))
                                .iter()
                                .any(|atom| {
                                    matches!(
                                        atom.node(),
                                        crate::Node::Special(
                                            crate::Special::Infinity
                                                | crate::Special::NegativeInfinity
                                                | crate::Special::ComplexInfinity
                                                | crate::Special::NaN
                                        )
                                    )
                                })
                        };
                        let expanded = regular(&k).then(|| self.expand(&k)).and_then(Result::ok);
                        let k = dict
                            .iter()
                            .find(|(key, _)| {
                                // Equal values can have different expansions,
                                // like log(6) and log(2) + log(3).
                                regular(key)
                                    && expanded.as_ref().is_some_and(|expanded| {
                                        self.expand(key).as_ref() == Ok(expanded)
                                            || self.vanishes(&self.sub_(key, &k)) == Ok(Some(true))
                                    })
                            })
                            .map_or(k.clone(), |(key, _)| key.clone());
                        if !dict.iter().any(|(key, _)| *key == k) {
                            literal_kinds.push(literals.contains(&k));
                        }
                        bump(&mut dict, k, v);
                    }
                }
            }
        }
        Ok((
            if multiple {
                Eigenvals::List(list)
            } else {
                Eigenvals::Dict(dict)
            },
            literal_kinds,
        ))
    }
    fn matrix_eigenvects(&self, m: &Matrix) -> MResult<Vec<Eigenvect>> {
        check_no_floats(m, "eigenvects")?;
        let col = |v: Vec<Expr>| Matrix::new(v.len(), 1, v);
        let mut ret: Vec<Eigenvect> = vec![];
        let Some(parts) = self.matrix_eigenvects_dom(m)? else {
            return self.eigenvects_sympy(m);
        };
        for part in parts {
            match part {
                EigenPart::Rational {
                    value,
                    multiplicity,
                    basis,
                } => ret.push((value, multiplicity, basis.into_iter().map(col).collect())),
                EigenPart::Algebraic {
                    minpoly,
                    symbol,
                    degree,
                    multiplicity,
                    basis,
                } => {
                    let degree = degree as i64;
                    let mut roots = match self.roots_expr(
                        &minpoly,
                        std::slice::from_ref(&symbol),
                        RootsOpts::default(),
                    )? {
                        Some(raw) => self.roots_merge(raw),
                        None => vec![],
                    };
                    if roots.len() as i64 != degree {
                        use bela_polytools::rootof::PolyArg;
                        roots = (0..degree)
                            .map(|i| {
                                let r = self.crootof_new(
                                    PolyArg::Expr(&minpoly),
                                    Some(&symbol),
                                    i,
                                    false,
                                )?;
                                Ok((r, 1))
                            })
                            .collect::<crate::Result<Vec<_>>>()?;
                    }
                    for (ev, _) in roots {
                        let vs = basis
                            .iter()
                            .map(|v| {
                                let xs = v
                                    .iter()
                                    .map(|x| self.subs(x, &symbol, &ev))
                                    .collect::<crate::Result<_>>()?;
                                Ok(col(xs))
                            })
                            .collect::<MResult<Vec<Matrix>>>()?;
                        ret.push((ev, multiplicity, vs));
                    }
                }
            }
        }
        ret.sort_by_cached_key(|t| sort_key(&t.0));
        Ok(ret)
    }
    fn matrix_jordan_form(
        &self,
        m: &Matrix,
        calc_transform: bool,
    ) -> MResult<(Option<Matrix>, Matrix)> {
        self.matrix_jordan_form_chop(m, calc_transform, crate::Chop::Off)
    }
    fn matrix_jordan_form_chop(
        &self,
        m: &Matrix,
        calc_transform: bool,
        chop: crate::Chop,
    ) -> MResult<(Option<Matrix>, Matrix)> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "Only square matrices have Jordan forms".into(),
            ));
        }
        if !m.data.iter().any(has_float) {
            return self.matrix_jordan_form_exact(m, m, calc_transform);
        }
        let max_prec = m
            .data
            .iter()
            .filter_map(|e| match e.as_number() {
                Some(Number::Float(f)) => Some(f.prec()),
                _ => None,
            })
            .max()
            .unwrap_or(53);
        let max_dps = crate::prec_to_dps(max_prec).max(15);
        let opts = crate::build::simplification_options::NsimplifyOpts {
            rational: Some(true),
            ..Default::default()
        };
        let data = m
            .data
            .iter()
            .map(|x| {
                if super::stored(x) {
                    self.nsimplify(x, &opts)
                } else {
                    Ok(x.clone())
                }
            })
            .collect::<crate::Result<Vec<_>>>()?;
        let mat = Matrix::new(m.rows, m.cols, data);
        let (p, j) = self.matrix_jordan_form_exact(m, &mat, calc_transform)?;
        let options = crate::EvalfOptions {
            chop,
            ..Default::default()
        };
        let restore = |x: Matrix| -> MResult<Matrix> {
            let data = x
                .data
                .iter()
                .map(|e| {
                    if super::stored(e) {
                        self.evalf(e, max_dps, &options)
                            .map_err(|e| MatrixError::Value(format!("{e:?}")))
                    } else {
                        Ok(e.clone())
                    }
                })
                .collect::<MResult<Vec<_>>>()?;
            Ok(Matrix::new(x.rows, x.cols, data))
        };
        Ok((p.map(restore).transpose()?, restore(j)?))
    }
    fn jordan_block(&self, size: usize, value: &Expr) -> Matrix {
        let mut m = Matrix::zeros(self, size, size);
        for i in 0..size {
            m.set(i, i, value.clone());
            if i + 1 < size {
                m.set(i, i + 1, self.one());
            }
        }
        m
    }
    fn block_diag(&self, blocks: &[Matrix]) -> Matrix {
        let rows = blocks.iter().map(|b| b.rows).sum();
        let cols = blocks.iter().map(|b| b.cols).sum();
        let mut m = Matrix::zeros(self, rows, cols);
        let (mut r, mut c) = (0, 0);
        for b in blocks {
            for i in 0..b.rows {
                for j in 0..b.cols {
                    m.set(r + i, c + j, b.get(i, j).clone());
                }
            }
            r += b.rows;
            c += b.cols;
        }
        m
    }
    fn matrix_int_pow(&self, m: &Matrix, n: usize) -> MResult<Matrix> {
        if n == 0 {
            return Ok(Matrix::eye(self, m.rows));
        }
        if n == 1 {
            return Ok(m.clone());
        }
        let e = self.int(n as i64);
        if self.matrix_structure(m, Structure::Diagonal) == Some(true) {
            let mut out = Matrix::zeros(self, m.rows, m.cols);
            for i in 0..m.rows {
                out.set(i, i, self.pow_(m.get(i, i), &e));
            }
            return Ok(out);
        }
        if m.rows == 1 {
            return Ok(Matrix::new(1, 1, vec![self.pow_(&m.data[0], &e)]));
        }
        self.matrix_pow(m, &crate::Integer::from(n as i64), PowMethod::Auto)
    }
    fn matrix_str(&self, m: &Matrix) -> String {
        if m.rows == 0 || m.cols == 0 {
            return format!("Matrix({}, {}, [])", m.rows, m.cols);
        }
        let rows: Vec<String> = (0..m.rows)
            .map(|i| {
                let r: Vec<String> = m.row(i).iter().map(to_str).collect();
                format!("[{}]", r.join(", "))
            })
            .collect();
        format!("Matrix([{}])", rows.join(", "))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait JordanContextInternal {
    /// The `{value: multiplicity}` of `M.eigenvals()`.
    fn eigenvals_dict(&self, m: &Matrix) -> MResult<Vec<(Expr, usize)>>;
    /// `_eigenvects_sympy(M)`: for each eigenvalue (by `default_sort_key`
    /// of the `(value, multiplicity)` pairs) the null space of `M - val*I`,
    /// with simplification if that finds none.
    fn eigenvects_sympy(&self, m: &Matrix) -> MResult<Vec<Eigenvect>>;
    /// `_jordan_form` of `mat` (`M` with Floats made rational, else `M`).
    fn matrix_jordan_form_exact(
        &self,
        m_orig: &Matrix,
        m: &Matrix,
        calc_transform: bool,
    ) -> MResult<(Option<Matrix>, Matrix)>;
    /// `pick_vec`: the first vector of `big` independent of `small`.
    fn pick_vec(&self, small: &[Matrix], big: &[Matrix]) -> MResult<Matrix>;
}

impl JordanContextInternal for crate::Context {
    fn eigenvals_dict(&self, m: &Matrix) -> MResult<Vec<(Expr, usize)>> {
        match self.matrix_eigenvals(m, false, true, false, RootsOpts::default())? {
            Eigenvals::Dict(d) => Ok(d),
            Eigenvals::List(_) => unreachable!("multiple=False"),
        }
    }
    fn eigenvects_sympy(&self, m: &Matrix) -> MResult<Vec<Eigenvect>> {
        let eigs = self.eigenvals_dict(m)?;
        if eigs.iter().any(|(k, _)| {
            crate::traverse::post_order(std::slice::from_ref(k))
                .iter()
                .any(bela_polytools::rootof::is_rootof)
        }) {
            return Err(MatrixError::Matrix(
                "Eigenvector computation is not implemented if the matrix have eigenvalues in CRootOf form"
                    .into(),
            ));
        }
        let mut items: Vec<(Expr, usize)> = eigs;
        items.sort_by_cached_key(|(v, k)| {
            sort_key(&self.tuple_(vec![v.clone(), self.int(*k as i64)]))
        });
        let mut ret = vec![];
        for (val, mult) in items {
            let shifted = self.matrix_sub(
                m,
                &self.matrix_scalar_mul(&Matrix::eye(self, m.rows), &val, false),
            );
            // SymPy retries with `nullspace(simplify=True)`, whose row
            // reduction is the same (its pivot search always simplifies).
            let basis = match self.matrix_nullspace(&shifted) {
                // A pivot that can't be told from zero.
                Err(MatrixError::Core(e)) if crate::Context::is_undecided_divisor(&e) => vec![],
                basis => basis?,
            };
            if basis.is_empty() {
                return Err(MatrixError::NotImplemented(format!(
                    "Can't evaluate eigenvector for eigenvalue {}",
                    crate::display::to_str(&val)
                )));
            }
            ret.push((val, mult, basis));
        }
        Ok(ret)
    }
    fn matrix_jordan_form_exact(
        &self,
        m_orig: &Matrix,
        m: &Matrix,
        calc_transform: bool,
    ) -> MResult<(Option<Matrix>, Matrix)> {
        let _ = m_orig;
        let mut cache = Jordan {
            ctx: self,
            m,
            mats: vec![],
        };
        let eigs = self.eigenvals_dict(m)?;
        let has_rootof = |e: &Expr| {
            crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(bela_polytools::rootof::is_rootof)
        };
        if eigs.iter().any(|(k, _)| has_rootof(k)) {
            return Err(MatrixError::Matrix(
                "Jordan normal form is not implemented if the matrix have eigenvalues in CRootOf form"
                    .into(),
            ));
        }
        let values = sorted_keys(eigs.iter().map(|(k, _)| k.clone()).collect());
        if eigs.len() == m.cols {
            let blocks: Vec<Matrix> = values
                .iter()
                .map(|v| Matrix::new(1, 1, vec![v.clone()]))
                .collect();
            let j = self.block_diag(&blocks);
            if !calc_transform {
                return Ok((None, j));
            }
            let mut basis = vec![];
            for v in &values {
                let ns = self.matrix_nullspace(&cache.eig_mat(v, 1)?)?;
                // `eig_mat(eig, 1).nullspace()[0]`: an empty null space (an
                // infinite eigenvalue, say) is SymPy's IndexError.
                let Some(first) = ns.into_iter().next() else {
                    return Err(MatrixError::Index("list index out of range".into()));
                };
                basis.push(first);
            }
            return Ok((Some(hstack(&basis)?), j));
        }
        let inconsistent = |sep: &str| {
            MatrixError::Matrix(format!(
                "SymPy had encountered an inconsistent result while computing Jordan block{sep} {}",
                self.matrix_str(m)
            ))
        };
        let mut structure: Vec<(Expr, usize)> = vec![];
        for v in &values {
            let alg = eigs.iter().find(|(k, _)| k == v).map_or(0, |e| e.1);
            let chain = cache.nullity_chain(v, alg).map_err(|e| match e {
                // `nullity_chain`'s own error; others (from `eig_mat`) pass.
                MatrixError::Matrix(m) if m.is_empty() => inconsistent(":"),
                e => e,
            })?;
            let sizes = blocks_from_nullity_chain(&chain);
            for (size, num) in sizes.iter().enumerate().rev() {
                for _ in 0..*num {
                    structure.push((v.clone(), size + 1));
                }
            }
        }
        if structure.iter().map(|(_, s)| s).sum::<usize>() != m.rows {
            return Err(inconsistent(". :"));
        }
        let blocks: Vec<Matrix> = structure
            .iter()
            .map(|(v, s)| self.jordan_block(*s, v))
            .collect();
        let j = self.block_diag(&blocks);
        if !calc_transform {
            return Ok((None, j));
        }
        let mut basis: Vec<Matrix> = vec![];
        for v in &values {
            let mut eig_basis: Vec<Matrix> = vec![];
            for (bv, size) in &structure {
                if bv != v {
                    continue;
                }
                let big = self.matrix_nullspace(&cache.eig_mat(v, *size)?)?;
                let small = self.matrix_nullspace(&cache.eig_mat(v, size - 1)?)?;
                let mut known = small;
                known.extend(eig_basis.iter().cloned());
                let vec = self.pick_vec(&known, &big)?;
                let mut new = vec![];
                for i in 0..*size {
                    new.push(self.matrix_multiply(&cache.eig_mat(v, i)?, &vec, None));
                }
                eig_basis.extend(new.iter().cloned());
                basis.extend(new.into_iter().rev());
            }
        }
        Ok((Some(hstack(&basis)?), j))
    }
    fn pick_vec(&self, small: &[Matrix], big: &[Matrix]) -> MResult<Matrix> {
        if small.is_empty() {
            return big.first().cloned().ok_or_else(|| {
                MatrixError::NotImplemented("jordan_form found no Jordan chain".into())
            });
        }
        for v in big {
            let mut all = small.to_vec();
            all.push(v.clone());
            let (_, pivots) = self.matrix_echelon_form(&hstack(&all)?)?;
            if pivots.last() == Some(&small.len()) {
                return Ok(v.clone());
            }
        }
        Err(MatrixError::NotImplemented(
            "jordan_form found no Jordan chain".into(),
        ))
    }
}
