//! Host-independent code-printer adapter policy.
//! Runtime objects, callbacks and mutable class dictionaries stay with the host.
//! Indexed hashable content ported from SymPy 1.14:
//! Copyright SymPy Development Team, BSD-3-Clause.

use super::{Class, Item};
use crate::expr::Expr;

/// The printer kind stored on runtime classes as `_bela_native`.
pub fn class_of(kind: &str) -> Option<Class> {
    Some(match kind {
        "code" => Class::Code,
        "abstract_python" => Class::AbstractPython,
        "python" => Class::Python,
        "mpmath" => Class::Mpmath,
        "cmath" => Class::Cmath,
        "sympy_code" => Class::SymPy,
        "lambda" => Class::Lambda,
        "numexpr" => Class::NumExpr,
        "numpy" => Class::NumPy,
        "scipy" => Class::SciPy,
        "cupy" => Class::CuPy,
        "jax" => Class::Jax,
        "tensorflow" => Class::Tensorflow,
        "torch" => Class::Torch,
        "interval" => Class::Interval,
        "c89" => Class::C89,
        "c99" => Class::C99,
        "c11" => Class::C11,
        "cxx98" => Class::Cxx98,
        "cxx11" => Class::Cxx11,
        "cxx17" => Class::Cxx17,
        "fortran" => Class::Fortran,
        "octave" => Class::Octave,
        "julia" => Class::Julia,
        "js" => Class::Js,
        "r" => Class::R,
        "rust" => Class::Rust,
        "maple" => Class::Maple,
        "glsl" => Class::Glsl,
        "mathematica" => Class::Mathematica,
        "python_printer" => Class::PyPrinter,
        _ => return None,
    })
}

/// Expression leaves used to decide whether a host printing hook is needed.
pub fn collect_exprs(item: &Item, out: &mut Vec<Expr>) {
    match item {
        Item::Expr(e) => out.push(e.clone()),
        Item::Str(_) => {}
        Item::PyList(v) | Item::PyTuple(v) | Item::List(v) | Item::Block(v) => {
            v.iter().for_each(|i| collect_exprs(i, out))
        }
        Item::Dict(kv) => kv.iter().for_each(|(k, v)| {
            out.push(k.clone());
            collect_exprs(v, out);
        }),
        Item::Assign(a, b) => {
            collect_exprs(a, out);
            collect_exprs(b, out);
        }
        Item::Piecewise(v) => v.iter().for_each(|(i, c)| {
            collect_exprs(i, out);
            out.push(c.clone());
        }),
    }
}

/// The derivative orders of a derivative's function arguments.
pub fn derivative_orders(e: &Expr) -> Vec<Expr> {
    let args = e.args();
    bela_core::order::sympy_args(&args[0])
        .iter()
        .map(|variable| {
            args[1..]
                .iter()
                .find(|pair| &pair.args()[0] == variable)
                .map(|pair| pair.args()[1].clone())
                .unwrap_or_else(|| e.context().zero())
        })
        .collect()
}

/// A converted runtime tuple is symbolic only when all its elements are.
pub fn tuple(items: Vec<Item>) -> Item {
    let exprs: Option<Vec<Expr>> = items
        .iter()
        .map(|item| match item {
            Item::Expr(e) => Some(e.clone()),
            _ => None,
        })
        .collect();
    match exprs {
        Some(exprs) => match crate::Context::global().tuple(&exprs) {
            Ok(tuple) => Item::Expr(tuple),
            Err(_) => Item::PyTuple(items),
        },
        None => Item::PyTuple(items),
    }
}

/// Runtime-object algorithms selected by the resolved printer owner.
#[derive(Clone, Copy)]
pub enum ObjectMethod {
    Blacklisted,
    PythonMatrix,
    ForwardMatrix,
    NumpyMatrix,
    NumpyArray,
    NumpySeq,
    AsImmutable,
    NotSupported,
}

pub fn object_method(class: Class, name: &str) -> Option<ObjectMethod> {
    use ObjectMethod::*;
    let owner = super::resolve(class, name)?;
    let matrix = matches!(
        name,
        "MatrixBase"
            | "SparseRepMatrix"
            | "MutableSparseMatrix"
            | "ImmutableSparseMatrix"
            | "Matrix"
            | "DenseMatrix"
            | "MutableDenseMatrix"
            | "ImmutableMatrix"
            | "ImmutableDenseMatrix"
            | "RepMatrix"
    );
    let numpy = matches!(
        owner,
        Class::NumPy | Class::SciPy | Class::CuPy | Class::Jax
    );
    Some(match owner {
        Class::NumExpr => Blacklisted,
        Class::AbstractPython if name == "MatrixBase" => PythonMatrix,
        Class::AbstractPython if matrix => ForwardMatrix,
        _ if numpy && matrix => NumpyMatrix,
        _ if numpy && name == "NDimArray" => NumpyArray,
        _ if numpy && name == "seq" => NumpySeq,
        Class::Octave | Class::Julia | Class::Tensorflow | Class::Torch if matrix => AsImmutable,
        Class::Code => NotSupported,
        _ => return None,
    })
}

/// Formatting dispatch shared by native and Python callers. The native
/// kernel preserves the caller's string-versus-sequence result shape.
#[derive(Clone, Copy)]
pub enum Indent {
    C,
    Rust,
    Matlab { julia: bool },
    Fortran { free: bool },
}

pub fn indent(style: Indent, lines: Vec<String>) -> Vec<String> {
    match style {
        Indent::C => super::c::indent_code(lines),
        Indent::Rust => super::rust::indent_code(lines),
        Indent::Matlab { julia } => super::matlab::indent_code(julia, lines),
        Indent::Fortran { free } => super::fortran::format::indent_code(free, lines),
    }
}

/// Type-table keywords consumed by a code-printer constructor.
pub fn type_table_names(class: Class) -> &'static [&'static str] {
    if class == Class::Fortran {
        &["type_aliases", "type_mappings"]
    } else {
        &[
            "type_aliases",
            "type_mappings",
            "type_headers",
            "type_macros",
            "type_func_suffixes",
            "type_literal_suffixes",
            "type_math_macro_suffixes",
        ]
    }
}

/// The Python code-printer language standard (not a host Python version).
pub fn validate_python_standard(standard: &str) -> crate::error::Result<()> {
    if standard == "python3" {
        Ok(())
    } else {
        Err(crate::Error::InvalidArgument(
            "Only Python 3 is supported.".into(),
        ))
    }
}

/// Validation used when reading a code printer's mutable settings.
pub fn print_order(name: Option<&str>) -> crate::error::Result<crate::display::PrintOrder> {
    crate::display::PrintOrder::from_name(name).ok_or_else(|| {
        crate::Error::InvalidArgument(format!(
            "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {:?}",
            name.map(str::to_string)
        ))
    })
}

/// The spelling after imports have been registered by the native kernel.
pub fn module_name(fqn: &str, fully_qualified: bool) -> String {
    if fully_qualified {
        return fqn.to_string();
    }
    let name = fqn.split('(').next().unwrap_or("");
    let name = name.split('[').next().unwrap_or("");
    name.rsplit('.').next().unwrap_or("").to_string()
}

/// Exported function/constant tables; each caller gets its own mutable map.
pub fn known_tables(
    kind: &str,
) -> crate::error::Result<(Vec<(String, String)>, Vec<(String, String)>)> {
    use super::python::tables;
    let class = class_of(kind)
        .ok_or_else(|| crate::Error::InvalidArgument(format!("no code printer {kind:?}")))?;
    let functions = if kind == "numexpr" {
        tables::NUMEXPR_FUNCTIONS
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    } else {
        tables::own_functions(class)
    };
    Ok((functions, tables::own_constants(class)))
}

/// Host hash leaves for SymPy's printer-local accumulation keys.
pub enum TermAtom {
    Expression(Expr),
    Fraction(bela_core::Integer, bela_core::Integer),
    Text(String),
    Bool(bool),
}

/// Hashable content follows Basic, Tuple, Symbol and Indexed in SymPy 1.14.
/// Actual runtime numeric/string hashes are supplied only at the boundary.
pub fn term_hash<E>(e: &Expr, hash: &mut impl FnMut(TermAtom) -> Result<i64, E>) -> Result<i64, E> {
    use bela_core::python_hash::tuple_hash_values;
    use bela_core::{Compound, Node, Number};
    if let Node::Number(number) = e.node() {
        return match number {
            Number::Integer(_) => hash(TermAtom::Expression(e.clone())),
            _ => match number.exact_value() {
                Some(rational) => hash(TermAtom::Fraction(
                    bela_core::Integer::from_big(rational.numer().clone()),
                    bela_core::Integer::from_big(rational.denom().clone()),
                )),
                None => hash(TermAtom::Expression(e.clone())),
            },
        };
    }
    let mut parts = Vec::new();
    if !matches!(e.node(), Node::Compound(Compound::Tuple, _)) {
        parts.push(hash(TermAtom::Text(
            bela_core::order::class_name(e).to_string(),
        ))?);
    }
    if let Node::Symbol(symbol) = e.node() {
        parts.push(hash(TermAtom::Text(symbol.name().to_string()))?);
        let mut facts = symbol.assumptions().to_vec();
        facts.sort_by_key(|(fact, _)| fact.name());
        for (fact, value) in facts {
            parts.push(tuple_hash_values([
                hash(TermAtom::Text(fact.name().to_string()))?,
                hash(TermAtom::Bool(value))?,
            ]));
        }
    } else {
        for arg in bela_core::order::sympy_args(e) {
            parts.push(term_hash(&arg, hash)?);
        }
        if matches!(
            bela_core::indexed::kind(e),
            Some(bela_core::indexed::Kind::Base | bela_core::indexed::Kind::Indexed)
        ) {
            let mut facts = bela_core::indexed::facts(e);
            facts.sort_by_key(|(fact, _)| fact.name());
            for (fact, value) in facts {
                parts.push(tuple_hash_values([
                    hash(TermAtom::Text(fact.name().to_string()))?,
                    hash(TermAtom::Bool(value))?,
                ]));
            }
        }
    }
    Ok(tuple_hash_values(parts))
}

/// Set insertion/iteration with expression equality, not a new expression hash.
pub fn set_order<E>(
    items: &[Expr],
    mut hash: impl FnMut(&Expr) -> Result<i64, E>,
) -> Result<Vec<Expr>, E> {
    let mut set = bela_sets::pyset::PySet::new();
    for expression in items {
        set.add(expression.clone(), hash(expression)? as u64);
    }
    Ok(set.iter().cloned().collect())
}

/// CPython's exact numeric hash for a Fraction when there is no runtime.
pub fn fraction_hash(numerator: &bela_core::Integer, denominator: &bela_core::Integer) -> i64 {
    use num_bigint::BigInt;
    use num_traits::{Signed, ToPrimitive, Zero};
    let modulus = BigInt::from((1u64 << 61) - 1);
    let denominator = denominator.to_big() % &modulus;
    let numerator = numerator.to_big();
    let magnitude = if denominator.is_zero() {
        314159
    } else {
        let inverse = denominator.modpow(&(&modulus - BigInt::from(2)), &modulus);
        ((numerator.abs() % &modulus) * inverse % &modulus)
            .to_i64()
            .expect("hash modulus")
    };
    let hash = if numerator.is_negative() {
        -magnitude
    } else {
        magnitude
    };
    if hash == -1 { -2 } else { hash }
}

#[cfg(test)]
mod tests {
    use super::fraction_hash;
    use bela_core::Integer;

    #[test]
    fn fraction_hash_matches_cpython_numeric_edges() {
        crate::test_support::install_subsystems();
        let hash = |n, d| fraction_hash(&Integer::Small(n), &Integer::Small(d));
        assert_eq!(hash(1, 2), 1 << 60);
        assert_eq!(hash(-1, 2), -(1 << 60));
        assert_eq!(hash(1, 3), 1537228672809129301);
        assert_eq!(hash(-1, 1), -2);
        assert_eq!(hash(1, (1 << 61) - 1), 314159);
    }
}
