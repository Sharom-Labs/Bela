//! SymPy's `GLSLPrinter` (`glsl_code`).

use super::settings::{CodeSettings, Known};
use super::table::{Layout, table};
use super::{CodePrinter, Item, R};
use crate::display::precedence::precedence;
use crate::expr::{Expr, Node, Special};
use crate::matrix_node::to_matrix;
use crate::number::Number;
use bela_matrices as matrices;

/// `glsl.known_functions`.
const KNOWN: &[(&str, &str)] = &[
    ("Abs", "abs"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("acos", "acos"),
    ("asin", "asin"),
    ("atan", "atan"),
    ("atan2", "atan"),
    ("ceiling", "ceil"),
    ("floor", "floor"),
    ("sign", "sign"),
    ("exp", "exp"),
    ("log", "log"),
    ("add", "add"),
    ("sub", "sub"),
    ("mul", "mul"),
    ("pow", "pow"),
];

pub(crate) fn init_defaults(s: &mut CodeSettings) {
    s.contract = true;
    s.strict = true;
    s.precision = 9;
    s.known_functions = KNOWN
        .iter()
        .map(|(k, v)| (k.to_string(), Known::Name(v.to_string())))
        .collect();
    s.language = "GLSL".into();
}

/// `_print_Function_with_args(func, func_args)` with printed arguments:
/// `func(args)` through `known_functions`.
fn function_with_args(p: &mut CodePrinter, func: &str, args: &[String]) -> R<String> {
    match p.s.known(func) {
        Some(Known::Name(f)) => Ok(format!("{f}({})", args.join(", "))),
        _ => Ok(format!("{func}({})", args.join(", "))),
    }
}

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    match name {
        "Pow" => {
            let (b, x) = (&a[0], &a[1]);
            let prec = precedence(e);
            if super::js::equal_valued(x, -1, 1) {
                return Ok(format!("1.0/{}", p.parenthesize(b, prec)?));
            }
            if super::js::equal_valued(x, 1, 2) {
                return Ok(format!("sqrt({})", p.print(b)?));
            }
            // `self._print(float(expr.exp))`, if the exponent is a number.
            // (`float(oo)` is `inf`, `float(nan)` is `nan`.)
            let value = if let Node::Special(
                sp @ (Special::Infinity | Special::NegativeInfinity | Special::NaN),
            ) = x.node()
            {
                Some(match sp {
                    Special::Infinity => f64::INFINITY,
                    Special::NegativeInfinity => f64::NEG_INFINITY,
                    _ => f64::NAN,
                })
            } else if x.is_constant() {
                x.context()
                    .evalf(x, 17, &Default::default())
                    .ok()
                    .and_then(|v| v.as_number().map(Number::to_f64))
            } else {
                None
            };
            let ex = match value {
                Some(v) => crate::display::strings::py_float_repr(v),
                None => p.print(x)?,
            };
            let base = p.print(b)?;
            function_with_args(p, "pow", &[base, ex])
        }
        "Rational" => match e.as_number() {
            Some(Number::Rational(r)) => Ok(format!("{}.0/{}.0", r.numer(), r.denom())),
            _ => Ok(format!("{}.0/1.0", crate::display::to_str(e))),
        },
        "Relational" => {
            let (l, r) = (p.print(&a[0])?, p.print(&a[1])?);
            Ok(format!("{l} {} {r}", super::python::rel_op(e)))
        }
        "Add" if !p.s.glsl.use_operators => add(p, e),
        "Add" => p.str_method("Add", e),
        "Mul" if !p.s.glsl.use_operators => {
            // `as_ordered_factors()`: a negative coefficient splits off -1.
            let c = e.context();
            let mut factors = Vec::new();
            for f in c.make_mul_args(e) {
                match f.as_number() {
                    Some(n) if n.is_negative() && !n.is_minus_one() => {
                        factors.push(c.int(-1));
                        factors.push(c.neg_(&f));
                    }
                    _ => factors.push(f),
                }
            }
            crate::order::sort_factors(&mut factors);
            let mut acc = p.print(&factors[0])?;
            for f in &factors[1..] {
                let s = p.print(f)?;
                acc = function_with_args(p, "mul", &[acc, s])?;
            }
            Ok(acc)
        }
        "Mul" => super::base::mul(p, e),
        "Piecewise" => {
            let pairs = super::python::pieces(e);
            super::c::piecewise(p, &pairs)
        }
        "MatrixBase" => matrix_base(p, e),
        "MatrixElement" => element(p, e),
        "Tuple" => {
            let items: Vec<Item> = a.iter().cloned().map(Item::Expr).collect();
            list(p, &items)
        }
        _ => p.not_supported(e),
    }
}

pub(super) fn call_item(p: &mut CodePrinter, name: &str, item: &Item) -> Option<R<String>> {
    match (name, item) {
        ("list" | "tuple", Item::PyList(v) | Item::PyTuple(v) | Item::List(v)) => Some(list(p, v)),
        ("Piecewise", Item::Piecewise(pairs)) => Some(super::c::piecewise(p, pairs)),
        _ => None,
    }
}

/// `_print_list`: `vecN(...)`, or an array constructor.
fn list(p: &mut CodePrinter, items: &[Item]) -> R<String> {
    let parts: Vec<String> = items.iter().map(|i| p.print_item(i)).collect::<R<_>>()?;
    let l = parts.join(", ");
    if parts.len() <= 4 && p.s.glsl.glsl_types {
        return Ok(format!("vec{}({l})", parts.len()));
    }
    Ok(format!("{}[{}]({l})", p.s.glsl.array_type, parts.len()))
}

/// `_print_Add` without operators: `add` and `sub` calls.
fn add(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = e.context();
    let terms = crate::order::ordered_terms(e);
    let (neg, pos): (Vec<Expr>, Vec<Expr>) = terms
        .into_iter()
        .partition(|t| c.could_extract_minus_sign(t));
    let fold = |p: &mut CodePrinter, items: Vec<String>| -> R<String> {
        let mut it = items.into_iter();
        let mut acc = it.next().unwrap_or_default();
        for s in it {
            acc = function_with_args(p, "add", &[acc, s])?;
        }
        Ok(acc)
    };
    let pos_s: Vec<String> = pos.iter().map(|t| p.print(t)).collect::<R<_>>()?;
    let pos = if pos_s.is_empty() {
        p.s.glsl.zero.clone()
    } else {
        fold(p, pos_s)?
    };
    if neg.is_empty() {
        return Ok(pos);
    }
    let neg_s: Vec<String> = neg.iter().map(|t| p.print(&c.neg_(t))).collect::<R<_>>()?;
    let neg = fold(p, neg_s)?;
    function_with_args(p, "sub", &[pos, neg])
}

/// `_print_MatrixBase`: the GLSL vector and matrix types, else arrays.
fn matrix_base(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let g = p.s.glsl.clone();
    let m = to_matrix(e)?;
    let column_vector = if g.mat_transpose {
        m.rows == 1
    } else {
        m.cols == 1
    };
    let a = if g.mat_transpose != column_vector {
        m.transpose()
    } else {
        m
    };
    let size = a.cols * a.rows;
    let constructor = format!("{}[{size}]", g.array_type);
    if a.cols == 1 {
        return p.print(a.get(0, 0));
    }
    let plain = |rowsep: &'static str| Layout {
        rowstart: "",
        rowend: "",
        rowsep,
        colsep: ", ",
    };
    if a.rows <= 4 && a.cols <= 4 && g.glsl_types {
        if a.rows == 1 {
            let l = Layout {
                rowstart: "(",
                rowend: ")",
                rowsep: "\n",
                colsep: ", ",
            };
            return Ok(format!("vec{}{}", a.cols, table(p, &a, &l)?));
        }
        let t = table(p, &a, &plain(", "))?;
        if a.rows == a.cols {
            return Ok(format!("mat{}({t})", a.rows));
        }
        return Ok(format!("mat{}x{}({t})", a.cols, a.rows));
    }
    let sep = g.mat_separator.as_str();
    let l = Layout {
        rowstart: "",
        rowend: "",
        rowsep: sep,
        colsep: ", ",
    };
    if a.rows == 1 || a.cols == 1 {
        return Ok(format!("{constructor}({})", table(p, &a, &l)?));
    }
    if !g.mat_nested {
        return Ok(format!(
            "{constructor}(\n{}\n) /* a {}x{} matrix */",
            table(p, &a, &l)?,
            a.rows,
            a.cols
        ));
    }
    let l = Layout {
        rowstart: "float[](",
        rowend: ")",
        rowsep: sep,
        colsep: ", ",
    };
    Ok(format!(
        "{}[{}][{}](\n{}\n)",
        g.array_type,
        a.rows,
        a.cols,
        table(p, &a, &l)?
    ))
}

/// `_print_MatrixElement`.
fn element(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let g = p.s.glsl.clone();
    let a = e.args();
    let (r, c) = matrices::shape(&a[0])?;
    let (rows, cols, i, j) = if g.mat_transpose {
        (c, r, a[2].clone(), a[1].clone())
    } else {
        (r, c, a[1].clone(), a[2].clone())
    };
    let pnt = p.print(&a[0])?;
    let small = |x: &Expr| matches!(x.as_number(), Some(Number::Integer(n)) if n.to_i64().is_some_and(|v| v <= 4));
    if g.glsl_types && ((small(&rows) && small(&cols)) || g.mat_nested) {
        return Ok(format!(
            "{pnt}[{}][{}]",
            crate::display::to_str(&i),
            crate::display::to_str(&j)
        ));
    }
    let ctx = e.context();
    let idx = ctx.add([i, ctx.mul([j, rows])?])?;
    Ok(format!("{pnt}[{}]", crate::display::to_str(&idx)))
}

/// `_traverse_matrix_indices`.
pub(super) fn traverse_matrix_indices(
    p: &CodePrinter,
    rows: usize,
    cols: usize,
) -> Vec<(usize, usize)> {
    let (outer, inner) = if p.s.glsl.mat_transpose {
        (cols, rows)
    } else {
        (rows, cols)
    };
    (0..outer)
        .flat_map(|i| (0..inner).map(move |j| (i, j)))
        .collect()
}
