//! Matrix-family str/repr/precedence rules, registered without a printer -> matrices edge.
use super::MatClass;
use super::expressions::{class, is_matrix};
use crate::{Expr, Func};
use bela_core::display::precedence::{ADD, ATOM, MUL, POW, precedence};
use bela_core::display::{ReprPrinter, StrPrinter};

pub(super) struct Rules;
impl bela_core::display::rules::DisplayRules for Rules {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let c = class(e)?;
        if c == MatClass::MatrixSolve {
            return Some(
                bela_core::display::rules::family(crate::ext::families::CODEGEN)
                    .and_then(|r| r.str(p, e))
                    .unwrap_or_else(|| {
                        format!(
                            "MatrixSolve({}, vector={})",
                            p.print(&e.args()[0]).trim_start(),
                            p.print(&e.args()[1]).trim_start(),
                        )
                    }),
            );
        }
        Some(print_matrix(p, e, c, e.args()))
    }
    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        let c = class(e)?;
        if c == MatClass::MatrixSolve {
            return Some(
                bela_core::display::rules::family(crate::ext::families::CODEGEN)
                    .and_then(|r| r.repr(p, e))
                    .unwrap_or_else(|| {
                        format!(
                            "MatrixSolve({}, vector={})",
                            p.repr(&e.args()[0]).trim_start(),
                            p.repr(&e.args()[1]).trim_start(),
                        )
                    }),
            );
        }
        Some(repr_matrix(p, e, c, e.args()))
    }
    fn precedence(&self, e: &Expr) -> Option<u32> {
        Some(match class(e)? {
            MatClass::MatAdd => ADD,
            MatClass::MatMul
                if e.args()
                    .first()
                    .and_then(Expr::as_number)
                    .is_some_and(crate::Number::is_negative) =>
            {
                ADD
            }
            MatClass::MatMul
            | MatClass::HadamardProduct
            | MatClass::KroneckerProduct
            | MatClass::MatrixSolve => MUL,
            MatClass::MatPow | MatClass::Inverse | MatClass::HadamardPower => POW,
            _ => ATOM,
        })
    }
}

fn print_matrix(p: &mut StrPrinter<'_>, e: &Expr, c: MatClass, a: &[Expr]) -> String {
    match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => p.matrix_table(e),
        MatClass::MatrixSymbol => label(p, &a[0]),
        MatClass::Identity | MatClass::GenericIdentity => "I".into(),
        MatClass::ZeroMatrix | MatClass::GenericZeroMatrix => "0".into(),
        MatClass::OneMatrix => "1".into(),
        MatClass::MatAdd => p.print_add(e),
        MatClass::MatMul => print_matmul(p, e),
        MatClass::MatPow => {
            let prec = precedence(e);
            format!(
                "{}**{}",
                p.parenthesize(&a[0], prec),
                p.parenthesize(&a[1], prec)
            )
        }
        MatClass::Inverse => format!("{}**(-1)", p.parenthesize(&a[0], POW)),
        MatClass::Transpose => format!("{}.T", p.parenthesize(&a[0], POW)),
        MatClass::MatrixElement => {
            format!(
                "{}[{}, {}]",
                p.parenthesize_strict(&a[0], ATOM),
                p.print(&a[1]),
                p.print(&a[2])
            )
        }
        MatClass::MatrixSlice => print_slice(p, a),
        // `_print_ElementwiseApplyFunction`
        MatClass::ElementwiseApplyFunction => {
            format!("{}.({})", p.print(&a[0]), p.print(&a[1]))
        }
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
            match crate::expressions::blockmatrix::blocks_expr(e) {
                Ok(b) => p.print(&b),
                Err(_) => p.print_basic(c.name(), a),
            }
        }
        _ => p.print_basic(c.name(), a),
    }
}

fn label(_p: &mut StrPrinter<'_>, name: &Expr) -> String {
    match name.node() {
        crate::Node::Symbol(s) => s.name().to_string(),
        _ => crate::order::atom_str(name),
    }
}

fn print_matmul(p: &mut StrPrinter<'_>, e: &Expr) -> String {
    let ctx = e.context();
    let (scalars, mats): (Vec<Expr>, Vec<Expr>) =
        e.args().iter().cloned().partition(|x| !is_matrix(x));
    let c = ctx.mul_(scalars);
    let mut args = e.args().to_vec();
    let mut prec = precedence(e);
    let mut sign = "";
    if crate::assume::is_number(&c) {
        let re = ctx.func(Func::Re, std::slice::from_ref(&c)).ok();
        let im = ctx.func(Func::Im, std::slice::from_ref(&c)).ok();
        let negative = |x: &Option<Expr>| {
            x.as_ref()
                .is_some_and(|v| crate::assume::ask(v, crate::assume::Fact::Negative) == Some(true))
        };
        let zero = |x: &Option<Expr>| {
            x.as_ref()
                .is_some_and(|v| crate::assume::ask(v, crate::assume::Fact::Zero) == Some(true))
        };
        if (zero(&im) && negative(&re)) || (zero(&re) && negative(&im)) {
            sign = "-";
            let nc = ctx.neg_(&c);
            args = if nc.is_one() {
                mats
            } else if nc.as_number().is_some() {
                std::iter::once(nc).chain(mats).collect()
            } else {
                let mut v = vec![nc];
                v.extend(mats);
                match crate::expressions::matmul::new(&ctx, v.clone(), false)
                    .and_then(|m| crate::expressions::matmul::canonicalize(&m))
                {
                    Ok(m) => m.args().to_vec(),
                    Err(_) => v,
                }
            };
            prec = bela_core::display::precedence::MUL;
        }
    }
    let parts: Vec<String> = args.iter().map(|x| p.parenthesize(x, prec)).collect();
    format!("{sign}{}", parts.join("*"))
}

fn print_slice(p: &mut StrPrinter<'_>, a: &[Expr]) -> String {
    let parent = &a[0];
    let (rows, cols) = crate::shape(parent).unwrap_or_else(|_| {
        let c = parent.context();
        (c.zero(), c.zero())
    });
    let mut strslice = |s: &Expr, dim: &Expr| -> String {
        let mut x: Vec<Option<Expr>> = s.args().iter().cloned().map(Some).collect();
        if x[2].as_ref().is_some_and(Expr::is_one) {
            x.pop();
        }
        if x[0].as_ref().is_some_and(Expr::is_zero) {
            x[0] = None;
        }
        if x[1].as_ref().is_some_and(|v| v == dim) {
            x[1] = None;
        }
        let parts: Vec<String> = x
            .iter()
            .map(|v| v.as_ref().map_or(String::new(), |v| p.print(v)))
            .collect();
        parts.join(":")
    };
    let r = strslice(&a[1], &rows);
    let c = strslice(&a[2], &cols);
    format!("{}[{r}, {c}]", p.parenthesize_strict(parent, ATOM))
}

fn repr_matrix(p: &mut ReprPrinter<'_>, e: &Expr, c: crate::MatClass, a: &[Expr]) -> String {
    use crate::MatClass;
    use crate::expressions::{as_int, is_matrix};
    match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let (rows, cols) = (
                as_int(&a[0]).unwrap_or(0) as usize,
                as_int(&a[1]).unwrap_or(0) as usize,
            );
            if (rows == 0) != (cols == 0) {
                return format!("{}({rows}, {cols}, [])", c.name());
            }
            let sparse;
            let entries: &[Expr] = if c == MatClass::ImmutableSparseMatrix {
                match crate::matrix_node::to_matrix(e) {
                    Ok(m) => {
                        sparse = m.data;
                        &sparse
                    }
                    Err(_) => return format!("{}()", c.name()),
                }
            } else {
                a[2].args()
            };
            let lines: Vec<String> = (0..rows)
                .map(|i| format!("[{}]", p.reprs(&entries[i * cols..(i + 1) * cols])))
                .collect();
            format!("{}([{}])", c.name(), lines.join(", "))
        }
        MatClass::MatAdd => {
            let terms = p.ordered_terms(e);
            format!("MatAdd({})", p.reprs(&terms))
        }
        MatClass::MatMul if !p.order().args_factors() => {
            let (mut cpart, ncpart): (Vec<Expr>, Vec<Expr>) =
                a.iter().cloned().partition(|x| !is_matrix(x));
            crate::order::sort_by_key(&mut cpart, crate::order::sort_key);
            cpart.extend(ncpart);
            format!("MatMul({})", p.reprs(&cpart))
        }
        _ => format!("{}({})", c.name(), p.reprs(a)),
    }
}

#[cfg(test)]
mod class_residual_tests {
    #[test]
    fn matrix_solve_prints_without_a_codegen_dependency() {
        crate::test_support::install_subsystems();
        let c = bela_core::Context::new();
        let e = crate::expressions::raw(
            &c,
            crate::MatClass::MatrixSolve,
            vec![c.symbol("A"), c.symbol("x")],
        );
        assert_eq!(e.to_string(), "MatrixSolve(A, vector=x)");
        assert_eq!(
            bela_core::display::srepr(&e),
            "MatrixSolve(Symbol('A'), vector=Symbol('x'))",
        );
    }
}
