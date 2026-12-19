//! `eval` of the `sympy.functions.combinatorial` classes.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::functions::eval::fn_eval;

fn_eval!(
    EVAL_FACTORIAL,
    "combinatorial.factorials",
    "factorial",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_SUBFACTORIAL,
    "combinatorial.factorials",
    "subfactorial",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_FACTORIAL2,
    "combinatorial.factorials",
    "factorial2",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_RISINGFACTORIAL,
    "combinatorial.factorials",
    "RisingFactorial",
    [pos("x", Ty::Any), pos("k", Ty::Any)]
);
fn_eval!(
    EVAL_FALLINGFACTORIAL,
    "combinatorial.factorials",
    "FallingFactorial",
    [pos("x", Ty::Any), pos("k", Ty::Any)]
);
fn_eval!(
    EVAL_BINOMIAL,
    "combinatorial.factorials",
    "binomial",
    [pos("n", Ty::Any), pos("k", Ty::Any)]
);
fn_eval!(
    EVAL_FIBONACCI,
    "combinatorial.numbers",
    "fibonacci",
    [pos("n", Ty::Any), opt("sym", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_LUCAS,
    "combinatorial.numbers",
    "lucas",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_TRIBONACCI,
    "combinatorial.numbers",
    "tribonacci",
    [pos("n", Ty::Any), opt("sym", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_BERNOULLI,
    "combinatorial.numbers",
    "bernoulli",
    [pos("n", Ty::Any), opt("x", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_BELL,
    "combinatorial.numbers",
    "bell",
    [
        pos("n", Ty::Any),
        opt("k_sym", Ty::Any, Lit::None),
        opt("symbols", Ty::Any, Lit::None)
    ]
);
fn_eval!(
    EVAL_HARMONIC,
    "combinatorial.numbers",
    "harmonic",
    [pos("n", Ty::Any), opt("m", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_EULER,
    "combinatorial.numbers",
    "euler",
    [pos("n", Ty::Any), opt("x", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_CATALAN,
    "combinatorial.numbers",
    "catalan",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_GENOCCHI,
    "combinatorial.numbers",
    "genocchi",
    [pos("n", Ty::Any), opt("x", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_ANDRE,
    "combinatorial.numbers",
    "andre",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_PARTITION,
    "combinatorial.numbers",
    "partition",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_DIVISOR_SIGMA,
    "combinatorial.numbers",
    "divisor_sigma",
    [pos("n", Ty::Any), opt("k", Ty::Any, Lit::Int(1))]
);
fn_eval!(
    EVAL_UDIVISOR_SIGMA,
    "combinatorial.numbers",
    "udivisor_sigma",
    [pos("n", Ty::Any), opt("k", Ty::Any, Lit::Int(1))]
);
fn_eval!(
    EVAL_LEGENDRE_SYMBOL,
    "combinatorial.numbers",
    "legendre_symbol",
    [pos("a", Ty::Any), pos("p", Ty::Any)]
);
fn_eval!(
    EVAL_JACOBI_SYMBOL,
    "combinatorial.numbers",
    "jacobi_symbol",
    [pos("m", Ty::Any), pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_KRONECKER_SYMBOL,
    "combinatorial.numbers",
    "kronecker_symbol",
    [pos("a", Ty::Any), pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_MOBIUS,
    "combinatorial.numbers",
    "mobius",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_PRIMENU,
    "combinatorial.numbers",
    "primenu",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_PRIMEOMEGA,
    "combinatorial.numbers",
    "primeomega",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_TOTIENT,
    "combinatorial.numbers",
    "totient",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_REDUCED_TOTIENT,
    "combinatorial.numbers",
    "reduced_totient",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_PRIMEPI,
    "combinatorial.numbers",
    "primepi",
    [pos("n", Ty::Any)]
);
fn_eval!(
    EVAL_MOTZKIN,
    "combinatorial.numbers",
    "motzkin",
    [pos("n", Ty::Any)]
);
