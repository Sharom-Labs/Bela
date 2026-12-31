//! SymPy's `PolyMatrix` (`sympy/polys/polymatrix.py`): a matrix over a
//! polynomial ring `K[gens]`, a `DomainMatrix` underneath. Entries are
//! kept as polys in `gens` over the ground domain `K`; arithmetic unifies
//! the rings first, `rref` and `nullspace` work over `K` (the entries
//! must be constants there).
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic as db;
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{PolyRing, unify_gens};

use super::poly::{Poly, coef_to_expr, expr_gen, poly_err};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// A matrix of polys in `gens` over `dom`, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolyMatrix {
    pub rows: usize,
    pub cols: usize,
    pub gens: Vec<Expr>,
    pub dom: Dom,
    pub data: Vec<Poly>,
}

impl PolyMatrix {
    pub fn get(&self, i: usize, j: usize) -> &Poly {
        &self.data[i * self.cols + j]
    }

    /// `str(M.ring)`: `K[gens]`.
    pub fn ring_name(&self) -> String {
        let g: Vec<String> = self.gens.iter().map(crate::display::to_str).collect();
        format!("{}[{}]", self.dom.name(), g.join(","))
    }

    pub fn is_empty(&self) -> bool {
        self.rows * self.cols == 0
    }
}

fn shape_error(m: &str) -> Error {
    Error::InvalidArgument(format!("DMShapeError: {m}"))
}

#[cfg(test)]
#[path = "polymatrix/scalar_tests.rs"]
mod scalar_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolymatrixContext {
    /// `p` as an element of `K[gens]`.
    fn pm_convert(&self, p: &Poly, gens: &[Expr], dom: &Dom) -> Result<Poly>;
    /// `PolyMatrix(rows, cols, items, *gens)` with expressions:
    /// `parallel_poly_from_expr(items, *gens, field=True)`.
    fn pm_from_exprs(
        &self,
        rows: usize,
        cols: usize,
        items: &[Expr],
        gens: &[Expr],
    ) -> Result<PolyMatrix>;
    /// `PolyMatrix(rows, cols, items)` with polys: the ring of their
    /// unification.
    fn pm_from_polys(&self, rows: usize, cols: usize, items: &[Poly]) -> Result<PolyMatrix>;
    /// `PolyMatrix(rows, cols, items, ring=K[gens])`.
    fn pm_with_ring(
        &self,
        rows: usize,
        cols: usize,
        items: &[std::result::Result<Poly, Expr>],
        gens: &[Expr],
        dom: &Dom,
    ) -> Result<PolyMatrix>;
    /// `PolyMatrix.zeros(m, n, gens)`: over `QQ[gens]`.
    fn pm_zeros(&self, m: usize, n: usize, gens: &[Expr]) -> PolyMatrix;
    /// `PolyMatrix.eye(n, gens)`.
    fn pm_eye(&self, n: usize, gens: &[Expr]) -> PolyMatrix;
    fn pm_to_ring(&self, a: &PolyMatrix, gens: &[Expr], dom: &Dom) -> Result<PolyMatrix>;
    fn pm_add(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix>;
    fn pm_sub(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix>;
    fn pm_neg(&self, a: &PolyMatrix) -> PolyMatrix;
    fn pm_mul(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix>;
    /// `M * e` (or `e * M`) for an expression `e`: in the ring when it
    /// converts, else the ring grows to hold it (`DomainScalar`).
    fn pm_scale(&self, a: &PolyMatrix, e: &Expr) -> Result<PolyMatrix>;
    /// `M / e` for an expression `e` of the ground domain.
    fn pm_div(&self, a: &PolyMatrix, e: &Expr) -> Result<PolyMatrix>;
    fn pm_transpose(&self, a: &PolyMatrix) -> PolyMatrix;
    /// `A.row_join(B)`: side by side.
    fn pm_row_join(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix>;
    /// `A.col_join(B)`: `A` above `B`.
    fn pm_col_join(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix>;
    /// `M[r0:r1, c0:c1]`.
    fn pm_slice(&self, a: &PolyMatrix, rows: &[usize], cols: &[usize]) -> PolyMatrix;
    /// `M.to_Matrix()` entries, row-major.
    fn pm_exprs(&self, a: &PolyMatrix) -> Vec<Expr>;
    /// `M.rref()`: the reduced matrix (in the ring) and the pivots.
    fn pm_rref(&self, a: &PolyMatrix) -> Result<(PolyMatrix, Vec<usize>)>;
    /// `M.nullspace()`: a basis of column vectors.
    fn pm_nullspace(&self, a: &PolyMatrix) -> Result<Vec<PolyMatrix>>;
    /// `M.rank()`.
    fn pm_rank(&self, a: &PolyMatrix) -> Result<usize>;
    /// `repr(M)`: `PolyMatrix([...], ring=K[gens])`.
    fn pm_repr(&self, a: &PolyMatrix) -> String;
    /// A ground element as an expression.
    fn pm_coef_expr(&self, c: &Coef) -> Expr;
}

impl PolymatrixContext for crate::Context {
    fn pm_convert(&self, p: &Poly, gens: &[Expr], dom: &Dom) -> Result<Poly> {
        let p = if p.gens.as_slice() == gens {
            p.clone()
        } else {
            let (q, _) = self.poly_unify(p, &self.pm_zero_poly(gens))?;
            if q.gens.as_slice() != gens {
                return Err(Error::Polynomial(format!(
                    "CoercionFailed: {} is not in the ring",
                    self.poly_str(p)
                )));
            }
            q
        };
        self.poly_set_domain(&p, dom)
    }
    fn pm_from_exprs(
        &self,
        rows: usize,
        cols: usize,
        items: &[Expr],
        gens: &[Expr],
    ) -> Result<PolyMatrix> {
        if items.is_empty() {
            let gens = gens.to_vec();
            return Ok(PolyMatrix {
                rows,
                cols,
                gens,
                dom: Dom::QQ,
                data: vec![],
            });
        }
        let polys = match self.parallel_poly_from_expr_opt(items, gens, true)? {
            Ok(p) => p,
            Err(_) => {
                return Err(Error::Polynomial(
                    "PolificationFailed: can't construct polynomials".into(),
                ));
            }
        };
        let (gens, dom) = (polys[0].gens.clone(), polys[0].dom.clone());
        self.pm_new(rows, cols, polys, gens, dom)
    }
    fn pm_from_polys(&self, rows: usize, cols: usize, items: &[Poly]) -> Result<PolyMatrix> {
        let mut p = items[0].clone();
        for q in &items[1..] {
            p = self.poly_unify(&p, q)?.0;
        }
        let (gens, dom) = (p.gens.clone(), p.dom.clone());
        let data = items
            .iter()
            .map(|q| self.pm_convert(q, &gens, &dom))
            .collect::<Result<Vec<_>>>()?;
        self.pm_new(rows, cols, data, gens, dom)
    }
    fn pm_with_ring(
        &self,
        rows: usize,
        cols: usize,
        items: &[std::result::Result<Poly, Expr>],
        gens: &[Expr],
        dom: &Dom,
    ) -> Result<PolyMatrix> {
        let mut data = vec![];
        for it in items {
            data.push(match it {
                Ok(p) => self.pm_convert(p, gens, dom)?,
                Err(e) => self.poly_new_dom(e, gens, dom)?,
            });
        }
        self.pm_new(rows, cols, data, gens.to_vec(), dom.clone())
    }
    fn pm_zeros(&self, m: usize, n: usize, gens: &[Expr]) -> PolyMatrix {
        let z = self.pm_ground(&Dom::QQ.zero(), gens, &Dom::QQ);
        PolyMatrix {
            rows: m,
            cols: n,
            gens: gens.to_vec(),
            dom: Dom::QQ,
            data: vec![z; m * n],
        }
    }
    fn pm_eye(&self, n: usize, gens: &[Expr]) -> PolyMatrix {
        let mut m = self.pm_zeros(n, n, gens);
        for i in 0..n {
            m.data[i * n + i] = self.pm_ground(&Dom::QQ.one(), gens, &Dom::QQ);
        }
        m
    }
    fn pm_to_ring(&self, a: &PolyMatrix, gens: &[Expr], dom: &Dom) -> Result<PolyMatrix> {
        let data = a
            .data
            .iter()
            .map(|p| self.pm_convert(p, gens, dom))
            .collect::<Result<Vec<_>>>()?;
        Ok(PolyMatrix {
            rows: a.rows,
            cols: a.cols,
            gens: gens.to_vec(),
            dom: dom.clone(),
            data,
        })
    }
    fn pm_add(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix> {
        self.pm_zip(a, b, |x, y| self.poly_add(x, y))
    }
    fn pm_sub(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix> {
        self.pm_zip(a, b, |x, y| self.poly_sub(x, y))
    }
    fn pm_neg(&self, a: &PolyMatrix) -> PolyMatrix {
        PolyMatrix {
            data: a.data.iter().map(|p| self.poly_neg(p)).collect(),
            ..a.clone()
        }
    }
    fn pm_mul(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix> {
        if a.cols != b.rows {
            return Err(shape_error("shape mismatch for matrix multiplication"));
        }
        let (a, b) = self.pm_unify(a, b)?;
        let mut data = vec![];
        for i in 0..a.rows {
            for j in 0..b.cols {
                let mut s = self.pm_ground(&a.dom.zero(), &a.gens, &a.dom);
                for k in 0..a.cols {
                    s = self.poly_add(&s, &self.poly_mul2(a.get(i, k), b.get(k, j))?)?;
                }
                data.push(s);
            }
        }
        Ok(PolyMatrix {
            rows: a.rows,
            cols: b.cols,
            data,
            ..a
        })
    }
    fn pm_scale(&self, a: &PolyMatrix, e: &Expr) -> Result<PolyMatrix> {
        let s = match self.poly_new_dom(e, &a.gens, &a.dom) {
            Ok(p) => p,
            Err(error) => {
                let (k, _) = self.construct_domain(std::slice::from_ref(e))?;
                // DomainScalar unifies with K[gens], not just K. Flattening
                // the scalar into K first bypasses overlapping-generator
                // errors from the source's composite-domain constructor.
                let ring = Dom::Poly(PolyRing::new(
                    a.gens.iter().map(expr_gen).collect(),
                    a.dom.clone(),
                ));
                ring.unify(&k, None).map_err(poly_err)?;
                let dom = a.dom.unify(&k, None).map_err(poly_err)?;
                // With the same domain it would fail the same way, for example
                // because the work is used up or the user stopped it.
                if dom == a.dom {
                    return Err(error);
                }
                return self.pm_scale(&self.pm_to_ring(a, &a.gens.clone(), &dom)?, e);
            }
        };
        let data = a
            .data
            .iter()
            .map(|p| self.poly_mul2(p, &s))
            .collect::<Result<Vec<_>>>()?;
        Ok(PolyMatrix { data, ..a.clone() })
    }
    fn pm_div(&self, a: &PolyMatrix, e: &Expr) -> Result<PolyMatrix> {
        let inv = self.div_(&self.one(), e);
        let c = self.sympy_to_coef(&inv, &a.dom)?;
        let s = self.pm_ground(&c, &a.gens, &a.dom);
        let data = a
            .data
            .iter()
            .map(|p| self.poly_mul2(p, &s))
            .collect::<Result<Vec<_>>>()?;
        Ok(PolyMatrix { data, ..a.clone() })
    }
    fn pm_transpose(&self, a: &PolyMatrix) -> PolyMatrix {
        let mut data = vec![];
        for j in 0..a.cols {
            for i in 0..a.rows {
                data.push(a.get(i, j).clone());
            }
        }
        PolyMatrix {
            rows: a.cols,
            cols: a.rows,
            data,
            ..a.clone()
        }
    }
    fn pm_row_join(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix> {
        if a.rows != b.rows {
            return Err(shape_error("row mismatch"));
        }
        let (a, b) = self.pm_unify(a, b)?;
        let mut data = vec![];
        for i in 0..a.rows {
            for j in 0..a.cols {
                data.push(a.get(i, j).clone());
            }
            for j in 0..b.cols {
                data.push(b.get(i, j).clone());
            }
        }
        Ok(PolyMatrix {
            rows: a.rows,
            cols: a.cols + b.cols,
            data,
            ..a
        })
    }
    fn pm_col_join(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<PolyMatrix> {
        if a.cols != b.cols {
            return Err(shape_error("column mismatch"));
        }
        let (a, b) = self.pm_unify(a, b)?;
        let mut data = a.data.clone();
        data.extend(b.data.iter().cloned());
        Ok(PolyMatrix {
            rows: a.rows + b.rows,
            cols: a.cols,
            data,
            ..a
        })
    }
    fn pm_slice(&self, a: &PolyMatrix, rows: &[usize], cols: &[usize]) -> PolyMatrix {
        let mut data = vec![];
        for &i in rows {
            for &j in cols {
                data.push(a.get(i, j).clone());
            }
        }
        PolyMatrix {
            rows: rows.len(),
            cols: cols.len(),
            data,
            ..a.clone()
        }
    }
    fn pm_exprs(&self, a: &PolyMatrix) -> Vec<Expr> {
        a.data.iter().map(|p| self.poly_as_expr(p)).collect()
    }
    fn pm_rref(&self, a: &PolyMatrix) -> Result<(PolyMatrix, Vec<usize>)> {
        let (m, pivots) = self.pm_rref_coefs(a, "rref")?;
        let data = m
            .iter()
            .map(|c| self.pm_ground(c, &a.gens, &a.dom))
            .collect();
        Ok((PolyMatrix { data, ..a.clone() }, pivots))
    }
    fn pm_nullspace(&self, a: &PolyMatrix) -> Result<Vec<PolyMatrix>> {
        let k = &a.dom;
        let (m, pivots) = self.pm_rref_coefs(a, "nullspace")?;
        let cols = a.cols;
        let mut basis = vec![];
        for j in 0..cols {
            if pivots.contains(&j) {
                continue;
            }
            let mut vec = vec![k.zero(); cols];
            vec[j] = k.one();
            for (ip, &pc) in pivots.iter().enumerate() {
                let v = &m[ip * cols + j];
                if !v.is_zero() {
                    vec[pc] = k.neg(v);
                }
            }
            basis.push(PolyMatrix {
                rows: cols,
                cols: 1,
                gens: a.gens.clone(),
                dom: a.dom.clone(),
                data: vec
                    .iter()
                    .map(|c| self.pm_ground(c, &a.gens, &a.dom))
                    .collect(),
            });
        }
        Ok(basis)
    }
    fn pm_rank(&self, a: &PolyMatrix) -> Result<usize> {
        Ok(a.cols - self.pm_nullspace(a)?.len())
    }
    fn pm_repr(&self, a: &PolyMatrix) -> String {
        if a.is_empty() {
            return format!(
                "PolyMatrix({}, {}, [], ring={})",
                a.rows,
                a.cols,
                a.ring_name()
            );
        }
        // `repr(M.to_Matrix())`: the table with right-justified columns.
        let cells: Vec<String> = self
            .pm_exprs(a)
            .iter()
            .map(crate::display::to_str)
            .collect();
        let mut width = vec![0; a.cols];
        for (k, s) in cells.iter().enumerate() {
            width[k % a.cols] = width[k % a.cols].max(s.chars().count());
        }
        let rows: Vec<String> = (0..a.rows)
            .map(|i| {
                let row: Vec<String> = (0..a.cols)
                    .map(|j| {
                        let s = &cells[i * a.cols + j];
                        format!("{}{s}", " ".repeat(width[j] - s.chars().count()))
                    })
                    .collect();
                format!("[{}]", row.join(", "))
            })
            .collect();
        let table = rows.join(",\n");
        let body = if a.rows == 1 {
            format!("[{table}]")
        } else {
            format!("[\n{table}]")
        };
        format!("PolyMatrix({body}, ring={})", a.ring_name())
    }
    fn pm_coef_expr(&self, c: &Coef) -> Expr {
        coef_to_expr(self, c)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolymatrixContextInternal {
    fn pm_zero_poly(&self, gens: &[Expr]) -> Poly;
    /// The constant poly `c` of `K[gens]`.
    fn pm_ground(&self, c: &Coef, gens: &[Expr], dom: &Dom) -> Poly;
    fn pm_new(
        &self,
        rows: usize,
        cols: usize,
        data: Vec<Poly>,
        gens: Vec<Expr>,
        dom: Dom,
    ) -> Result<PolyMatrix>;
    /// The common ring of two matrices (`DomainMatrix.unify`).
    fn pm_unify(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<(PolyMatrix, PolyMatrix)>;
    fn pm_zip(
        &self,
        a: &PolyMatrix,
        b: &PolyMatrix,
        f: impl Fn(&Poly, &Poly) -> Result<Poly>,
    ) -> Result<PolyMatrix>;
    /// The entries over the ground field (`dm.convert_to(K)`).
    fn pm_ground_entries(&self, a: &PolyMatrix, what: &str) -> Result<Vec<Coef>>;
    /// The RREF over the ground field and the pivot columns.
    fn pm_rref_coefs(&self, a: &PolyMatrix, what: &str) -> Result<(Vec<Coef>, Vec<usize>)>;
}

impl PolymatrixContextInternal for crate::Context {
    fn pm_zero_poly(&self, gens: &[Expr]) -> Poly {
        Poly {
            rep: db::dmp_zero(gens.len() - 1),
            gens: gens.to_vec(),
            dom: Dom::ZZ,
        }
    }
    fn pm_ground(&self, c: &Coef, gens: &[Expr], dom: &Dom) -> Poly {
        Poly {
            rep: db::dmp_ground(c, gens.len() - 1),
            gens: gens.to_vec(),
            dom: dom.clone(),
        }
    }
    fn pm_new(
        &self,
        rows: usize,
        cols: usize,
        data: Vec<Poly>,
        gens: Vec<Expr>,
        dom: Dom,
    ) -> Result<PolyMatrix> {
        if data.len() != rows * cols {
            return Err(shape_error("wrong number of entries"));
        }
        let data = data
            .into_iter()
            .map(|p| self.pm_convert(&p, &gens, &dom))
            .collect::<Result<Vec<_>>>()?;
        Ok(PolyMatrix {
            rows,
            cols,
            gens,
            dom,
            data,
        })
    }
    fn pm_unify(&self, a: &PolyMatrix, b: &PolyMatrix) -> Result<(PolyMatrix, PolyMatrix)> {
        if a.gens == b.gens && a.dom == b.dom {
            return Ok((a.clone(), b.clone()));
        }
        let gens = unify_gens(&a.gens, &b.gens);
        let dom = a.dom.unify(&b.dom, None).map_err(poly_err)?;
        Ok((
            self.pm_to_ring(a, &gens, &dom)?,
            self.pm_to_ring(b, &gens, &dom)?,
        ))
    }
    fn pm_zip(
        &self,
        a: &PolyMatrix,
        b: &PolyMatrix,
        f: impl Fn(&Poly, &Poly) -> Result<Poly>,
    ) -> Result<PolyMatrix> {
        if (a.rows, a.cols) != (b.rows, b.cols) {
            return Err(shape_error("shape mismatch"));
        }
        let (a, b) = self.pm_unify(a, b)?;
        let data = a
            .data
            .iter()
            .zip(&b.data)
            .map(|(x, y)| f(x, y))
            .collect::<Result<Vec<_>>>()?;
        Ok(PolyMatrix { data, ..a })
    }
    fn pm_ground_entries(&self, a: &PolyMatrix, what: &str) -> Result<Vec<Coef>> {
        let not_ground = || {
            Error::InvalidArgument(format!(
                "PolyMatrix {what} is only for ground field elements"
            ))
        };
        if !a.dom.is_field() {
            return Err(not_ground());
        }
        let u = a.gens.len() - 1;
        let zero = a.dom.zero();
        let mut out = Vec::with_capacity(a.data.len());
        for p in &a.data {
            let mut rep = &p.rep;
            for _ in 0..u {
                let db::Dmp::N(children) = rep else {
                    return Err(not_ground());
                };
                let [child] = children.as_slice() else {
                    return Err(not_ground());
                };
                rep = child;
            }
            let db::Dmp::L(ground) = rep else {
                return Err(not_ground());
            };
            out.push(match ground.as_slice() {
                [] => zero.clone(),
                [c] => c.clone(),
                _ => return Err(not_ground()),
            });
        }
        Ok(out)
    }
    fn pm_rref_coefs(&self, a: &PolyMatrix, what: &str) -> Result<(Vec<Coef>, Vec<usize>)> {
        let k = &a.dom;
        let mut m = self.pm_ground_entries(a, what)?;
        let (rows, cols) = (a.rows, a.cols);
        if let Some(r) =
            bela_polys::matrices::frac_rref::frac_field_rref(&m, rows, cols, k).map_err(poly_err)?
        {
            return Ok(r);
        }
        let mut pivots = vec![];
        let mut r = 0;
        for col in 0..cols {
            if r == rows {
                break;
            }
            let Some(p) = (r..rows).find(|&i| !m[i * cols + col].is_zero()) else {
                continue;
            };
            if p != r {
                for j in 0..cols {
                    m.swap(p * cols + j, r * cols + j);
                }
            }
            // Every row from `r` down is zero left of `col` (earlier columns
            // were either pivots, eliminated from all other rows, or zero
            // below the pivot row), so the pivot row's nonzero entries all
            // lie at or right of `col`. Only those change any row.
            let pv = m[r * cols + col].clone();
            let mut support = vec![];
            for j in col..cols {
                let v = &m[r * cols + j];
                if v.is_zero() {
                    continue;
                }
                m[r * cols + j] = if j == col {
                    k.one()
                } else {
                    k.exquo(v, &pv).map_err(poly_err)?
                };
                support.push(j);
            }
            for i in 0..rows {
                if i == r || m[i * cols + col].is_zero() {
                    continue;
                }
                let f = m[i * cols + col].clone();
                for &j in &support {
                    let v = if j == col {
                        k.zero()
                    } else {
                        k.sub(&m[i * cols + j], &k.mul(&f, &m[r * cols + j]))
                    };
                    m[i * cols + j] = v;
                }
            }
            pivots.push(col);
            r += 1;
        }
        Ok((m, pivots))
    }
}
