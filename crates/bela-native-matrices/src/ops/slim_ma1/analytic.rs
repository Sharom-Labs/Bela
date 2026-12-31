//! Analytic, structural and decomposition policies over the existing engine.
use super::protocol::{flat, flat_value, fuzzy, matrix_error, string};
use crate::op::{Lit, opt, pos};
use crate::{Op, Ty, Value};
use bela_core::{Error, Number};
use bela_matrix::prelude::*;
use bela_matrix::{Definiteness, Structure};

fn invalid(message: String) -> crate::NativeError {
    Error::InvalidArgument(message).into()
}

pub static UNARY: Op = Op::function(
    "_slim_ma1_unary",
    "sympy_bela._runtime._mat_unary",
    &[pos("name", Ty::Str), pos("a", Ty::Any)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(1))?;
        let name = string(c, &a.value(0))?;
        let core = c.core;
        let result = c
            .detached_value(|| match name.as_str() {
                "exp_jblock" => Some(core.matrix_exp_jblock(&matrix)),
                "log_jblock" => Some(core.matrix_log_jblock(&matrix)),
                "dual" => Some(core.matrix_dual(&matrix)),
                _ => None,
            })?
            .ok_or_else(|| invalid(format!("no matrix function {name}")))?;
        Ok(flat_value(result.map_err(matrix_error)?))
    },
);
pub static POWER: Op = Op::function(
    "_slim_ma1_power",
    "sympy_bela._runtime._mat_pow_by",
    &[pos("name", Ty::Str), pos("a", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(1))?;
        let n = c.convert(&a.value(2))?;
        let name = string(c, &a.value(0))?;
        let integer = || match n.as_number() {
            Some(Number::Integer(n)) => Ok(n.clone()),
            _ => Err(invalid("an integer power".into())),
        };
        let core = c.core;
        let result = match name.as_str() {
            "jordan" => c.detached(|| core.matrix_pow_jordan(&matrix, &n)),
            "recursion" => {
                let n = integer()?;
                c.detached(|| core.matrix_pow_by_recursion(&matrix, &n))
            }
            "cayley" => {
                let n = integer()?;
                c.detached(|| core.matrix_pow_cayley(&matrix, &n))
            }
            _ => return Err(invalid(format!("no power method {name}"))),
        };
        Ok(flat_value(result.map_err(matrix_error)?))
    },
)
.borrow_objects();
pub static STRUCT1: Op = Op::function(
    "_slim_ma1_struct1",
    "sympy_bela._runtime._mat_struct1",
    &[pos("name", Ty::Str), pos("a", Ty::Any), pos("k", Ty::Int)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(1))?;
        let name = string(c, &a.value(0))?;
        let k = c.index(&a.value(2), "k")?;
        let result = match name.as_str() {
            "row_del" => matrix.without_row(k),
            "col_del" => matrix.without_col(k),
            "adjoint_sparse" => {
                return Ok(flat_value(c.core.matrix_adjoint_sparse_checked(&matrix)?));
            }
            _ => return Err(invalid(format!("unknown matrix operation {name}"))),
        };
        Ok(flat_value(result.map_err(matrix_error)?))
    },
);
pub static STRUCT2: Op = Op::function(
    "_slim_ma1_struct2",
    "sympy_bela._runtime._mat_struct2",
    &[
        pos("name", Ty::Str),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        opt("pos", Ty::Int, Lit::Int(0)),
    ],
    Ty::Any,
    |c, a| {
        let (left, right) = (flat(c, &a.value(1))?, flat(c, &a.value(2))?);
        let name = string(c, &a.value(0))?;
        let pos = c.index(&a.value(3), "pos")?;
        let result = match name.as_str() {
            "row_join" => left.row_join(&right),
            "col_join" => left.col_join(&right),
            "row_insert" => left.row_insert(pos, &right),
            "col_insert" => left.col_insert(pos, &right),
            _ => return Err(invalid(format!("unknown matrix operation {name}"))),
        };
        Ok(flat_value(result.map_err(matrix_error)?))
    },
);
pub static STRUCTURE: Op = Op::function(
    "_slim_ma1_structure",
    "sympy_bela._runtime._mat_structure",
    &[
        pos("a", Ty::Any),
        pos("name", Ty::Str),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        let simplify = c.host.strict_bool(&a.value(2), "simplify")?;
        let name = string(c, &a.value(1))?;
        let predicate = Structure::from_name(&name, simplify)
            .ok_or_else(|| invalid(format!("unknown matrix predicate {name}")))?;
        Ok(fuzzy(
            c.core.matrix_structure(&flat(c, &a.value(0))?, predicate),
        ))
    },
)
.borrow_objects();
pub static DEFINITE: Op = Op::function(
    "_slim_ma1_definite",
    "sympy_bela._runtime._mat_definite",
    &[pos("a", Ty::Any), pos("which", Ty::Str)],
    Ty::Any,
    |c, a| {
        let which = string(c, &a.value(1))?;
        let core = c.core;
        if which == "_is_positive_semidefinite_cholesky" {
            let matrix = flat(c, &a.value(0))?;
            return Ok(fuzzy(
                c.detached(|| core.matrix_positive_semidefinite_cholesky(&matrix))
                    .map_err(matrix_error)?,
            ));
        }
        let predicate = match which.as_str() {
            "is_positive_definite" => Definiteness::PositiveDefinite,
            "is_positive_semidefinite" => Definiteness::PositiveSemidefinite,
            "is_negative_definite" => Definiteness::NegativeDefinite,
            "is_negative_semidefinite" => Definiteness::NegativeSemidefinite,
            "is_indefinite" => Definiteness::Indefinite,
            _ => return Err(invalid(format!("unknown property {which}"))),
        };
        let matrix = flat(c, &a.value(0))?;
        Ok(fuzzy(
            c.detached(|| core.matrix_definiteness(&matrix, predicate))
                .map_err(matrix_error)?,
        ))
    },
);
pub static QR: Op = Op::function(
    "_slim_ma1_qr",
    "sympy_bela._runtime._mat_qr",
    &[
        pos("a", Ty::Any),
        pos("normalize", Ty::Any),
        opt("sparse", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let normalize = c.host.strict_bool(&a.value(1), "normalize")?;
        let sparse = c.host.strict_bool(&a.value(2), "sparse")?;
        let matrix = flat(c, &a.value(0))?;
        let class = if sparse {
            "MutableSparseMatrix"
        } else {
            "MutableDenseMatrix"
        };
        let core = c.core;
        let (q, r) = c
            .detached(|| core.matrix_qr_named(&matrix, normalize, class))
            .map_err(matrix_error)?;
        Ok(Value::Tuple(vec![flat_value(q), flat_value(r)]))
    },
)
.borrow_objects();
crate::register_ops! { UNARY, POWER, STRUCT1, STRUCT2, STRUCTURE, DEFINITE, QR }
