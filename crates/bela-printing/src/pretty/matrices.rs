//! Matrices: `_print_MatAdd`, `_print_MatMul`, `_print_MatPow`,
//! `_print_Transpose`, `_print_Adjoint`, `_print_MatrixElement`,
//! `_print_Trace`, `_print_Determinant`, ...
//! (SymPy 1.14's `sympy/printing/pretty/pretty.py`).

use crate::display::precedence::MUL;
use crate::display::precedence::precedence;
use crate::expr::{Expr, Node};
use bela_matrices::MatClass;
use bela_matrices::expressions::is_matrix_expr;
use bela_matrices::expressions::{self as mx};

use super::containers::matrix_form;
use super::stringpict::binding::FUNC;

/// SymPy's `prettyForm.LINE` binding (a string there, compared with no
/// other binding).
const LINE: i64 = super::stringpict::binding::ATOM;
use super::stringpict::{Part, Pict, next};
use super::symbology::{pretty_atom, pretty_symbol};
use super::{Obj, PrettyPrinter};

impl PrettyPrinter<'_> {
    fn atom_named(&self, name: &str, ascii: &str) -> Pict {
        Pict::atom(&pretty_atom(name, Some(ascii), false).unwrap_or_else(|| ascii.into()))
    }

    fn parens_if(&self, p: Pict, yes: bool) -> Pict {
        if yes { Pict::laid_atom(p.parens()) } else { p }
    }

    /// A matrix node.
    pub(super) fn print_matrix(&mut self, e: &Expr, c: MatClass, a: &[Expr]) -> Pict {
        let symbolic = |x: &Expr| !mx::is(x, MatClass::MatrixSymbol) && is_matrix_expr(x);
        match c {
            MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => self
                .matrix_grid(e, "[", "]")
                .unwrap_or_else(|| self.empty(e)),
            MatClass::MatrixSymbol => {
                let name = match a[0].node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => crate::order::atom_str(&a[0]),
                };
                Pict::atom(&pretty_symbol(&name, self.settings().mat_symbol_bold))
            }
            MatClass::Identity | MatClass::GenericIdentity => {
                self.atom_named("IdentityMatrix", "I")
            }
            MatClass::ZeroMatrix | MatClass::GenericZeroMatrix => {
                self.atom_named("ZeroMatrix", "0")
            }
            MatClass::OneMatrix => self.atom_named("OneMatrix", "1"),
            MatClass::MatAdd => {
                let mut s: Option<Pict> = None;
                for item in a {
                    let p = self.print(item);
                    s = Some(match s {
                        None => p,
                        Some(acc) => {
                            let coeff = mx::matadd::as_coeff_mmul(item).map(|(k, _)| k);
                            let neg = coeff.is_ok_and(|k| e.context().could_extract_minus_sign(&k));
                            let sep = if neg { " " } else { " + " };
                            let acc = Pict::laid_atom(next(&[Part::Pict(&acc), Part::Str(sep)]));
                            Pict::laid_atom(next(&[Part::Pict(&acc), Part::Pict(&p)]))
                        }
                    });
                }
                s.unwrap_or_else(|| Pict::atom(""))
            }
            MatClass::MatMul => {
                let many = a.len() > 1;
                let forms: Vec<Pict> = a
                    .iter()
                    .map(|x| {
                        let p = self.print(x);
                        let sum = matches!(x.node(), Node::Add(_))
                            || matches!(
                                mx::class(x),
                                Some(
                                    MatClass::MatAdd
                                        | MatClass::HadamardProduct
                                        | MatClass::KroneckerProduct
                                )
                            );
                        self.parens_if(p, sum && many)
                    })
                    .collect();
                match forms.split_first() {
                    Some((first, rest)) => first.mul(rest),
                    None => Pict::atom(""),
                }
            }
            MatClass::MatPow | MatClass::Inverse => {
                let p = self.print(&a[0]);
                let p = self.parens_if(p, symbolic(&a[0]));
                p.pow(&self.print(&a[1]))
            }
            MatClass::Transpose | MatClass::Adjoint => {
                let m = &a[0];
                let p = self.print(m);
                let wrap = symbolic(m) && !mx::is(m, MatClass::BlockMatrix);
                let p = self.parens_if(p, wrap);
                let sup = if c == MatClass::Transpose {
                    Pict::atom("T")
                } else {
                    self.atom_named("Dagger", "+")
                };
                p.pow(&sup)
            }
            MatClass::MatrixElement => {
                let (parent, i, j) = (&a[0], &a[1], &a[2]);
                let numeric = |x: &Expr| crate::assume::is_number(x);
                if mx::is(parent, MatClass::MatrixSymbol) && numeric(i) && numeric(j) {
                    let name = crate::display::to_str(parent);
                    let (Some(ii), Some(jj)) = (mx::as_int(i), mx::as_int(j)) else {
                        return self.empty(e);
                    };
                    return self.print_symbol_named(&format!("{name}_{ii}{jj}"));
                }
                let func = self.print(parent);
                let func = Pict::laid_atom(func.parens());
                let idx = self.seq_exprs(&[i.clone(), j.clone()], None, None);
                let idx = Pict::laid_atom(idx.parens_of("[", "]"));
                applied(func, idx)
            }
            MatClass::MatrixSlice => self.print_matrix_slice(a),
            MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
                let Ok(b) = mx::blockmatrix::blocks_expr(e) else {
                    return self.empty(e);
                };
                if b.args()[0].is_one() && b.args()[1].is_one() {
                    return self.print(&b.args()[2].args()[0]);
                }
                self.print(&b)
            }
            MatClass::DotProduct => {
                let forms: Vec<Pict> = a.iter().map(|x| self.print(x)).collect();
                forms[0].mul(&forms[1..])
            }
            MatClass::HadamardProduct | MatClass::KroneckerProduct => {
                let delim = if c == MatClass::HadamardProduct {
                    pretty_atom("Ring", Some(".*"), false).unwrap_or_else(|| ".*".into())
                } else {
                    match pretty_atom("TensorProduct", None, false) {
                        Some(t) => format!(" {t} "),
                        None => " x ".into(),
                    }
                };
                let paren = |x: &Expr| match mx::class(x) {
                    Some(MatClass::MatAdd | MatClass::MatMul) => true,
                    Some(MatClass::HadamardProduct) => c == MatClass::HadamardProduct,
                    _ => false,
                };
                self.seq_joined(a, &delim, &paren)
            }
            MatClass::HadamardPower => {
                let circ = pretty_atom("Ring", None, false)
                    .map_or_else(|| self.print_obj(&Obj::Str(".".into())), |r| Pict::atom(&r));
                let base = self.print(&a[0]);
                let ex = self.print(&a[1]);
                let ex = self.parens_if(ex, precedence(&a[1]) < MUL);
                let ce = Pict::laid_form(next(&[Part::Pict(&circ), Part::Pict(&ex)]), LINE);
                base.pow(&ce)
            }
            MatClass::Trace => {
                let p = self.print(&a[0]);
                let mut p = Pict::laid_atom(p.parens());
                p.baseline = p.height() / 2;
                Pict::laid_atom(p.left1("tr"))
            }
            MatClass::Determinant => {
                let m = &a[0];
                if mx::is(m, MatClass::BlockMatrix) {
                    return self
                        .matrix_grid(&m.args()[0], "|", "|")
                        .unwrap_or_else(|| self.empty(e));
                }
                if is_matrix_expr(m) {
                    let mut p = self.print(m);
                    p.baseline = p.height() / 2;
                    return Pict::laid_atom(p.parens_of("|", "|"));
                }
                self.matrix_grid(m, "|", "|")
                    .unwrap_or_else(|| self.empty(e))
            }
            MatClass::FunctionMatrix => {
                let body = match a[2].node() {
                    Node::Opaque(_, la) if la.len() == 2 => la[1].clone(),
                    _ => return self.empty(e),
                };
                let p = self.print(&body);
                Pict::laid_atom(p.parens_of("[", "]"))
            }
            MatClass::ElementwiseApplyFunction => {
                let func = self.print(&a[0]);
                let func = Pict::laid_atom(func.parens());
                let circ = pretty_atom("Modifier Letter Low Ring", Some("."), false)
                    .unwrap_or_else(|| ".".into());
                let circ = self.print_obj(&Obj::Str(circ));
                let func = Pict::laid_form(next(&[Part::Pict(&func), Part::Pict(&circ)]), LINE);
                let objs = [Obj::from(&a[1])];
                let args = self.seq_with(&objs, None, None, "", &|_| false, true);
                let args = Pict::laid_atom(args.parens());
                applied(func, args)
            }
            _ => self.empty(e),
        }
    }

    /// `_print_MatrixBase` of an explicit matrix node between `left` and
    /// `right`.
    fn matrix_grid(&mut self, m: &Expr, left: &str, right: &str) -> Option<Pict> {
        // The entries row by row (a sparse matrix stores only its nonzero
        // ones).
        let dense = crate::matrix_node::to_matrix(m).ok()?;
        let (rows, cols, flat) = (dense.rows, dense.cols, dense.data);
        let cells: Vec<Vec<Pict>> = (0..rows)
            .map(|i| (0..cols).map(|j| self.print(&flat[i * cols + j])).collect())
            .collect();
        Some(matrix_form(&cells, left, right))
    }

    /// `_print_MatrixSlice`.
    fn print_matrix_slice(&mut self, a: &[Expr]) -> Pict {
        let parent = &a[0];
        let func = self.print(parent);
        let func = self.parens_if(func, !mx::is(parent, MatClass::MatrixSymbol));
        let (rows, cols) = mx::shape(parent).unwrap_or_else(|_| {
            let c = parent.context();
            (c.zero(), c.zero())
        });
        let mut part = |s: &Expr, dim: &Expr| -> Pict {
            let mut x: Vec<Obj> = s.args().iter().map(Obj::from).collect();
            if s.args()[2].is_one() {
                x.pop();
            }
            if s.args()[0].is_zero() {
                x[0] = Obj::Str(String::new());
            }
            if s.args()[1] == *dim {
                x[1] = Obj::Str(String::new());
            }
            self.seq_with(&x, None, None, ":", &|_| false, true)
        };
        let r = part(&a[1], &rows);
        let c = part(&a[2], &cols);
        let args = self.seq(&[Obj::Pict(r), Obj::Pict(c)], None, None);
        let args = Pict::laid_atom(args.parens_of("[", "]"));
        applied(func, args)
    }
}

/// A function-like application `func[args]`, binding as a function.
fn applied(func: Pict, args: Pict) -> Pict {
    let mut p = Pict::laid_form(next(&[Part::Pict(&func), Part::Pict(&args)]), FUNC);
    p.func = Some(Box::new((func, args)));
    p
}
