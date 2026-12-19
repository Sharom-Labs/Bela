//! Native `bernoulli(n, convention=...)`. The numbers differ only in B1:
//! -1/2 under "minus" (DLMF, Mathematica, SciPy) and +1/2 under "plus"
//! (SymPy since 1.12), so the convention is required (native API design,
//! "Functions sweep"); `bernoulli.with_options(convention=...)` chooses once.
use bela_core::Func;

use crate::convention::{Choice, Convention, choice};
use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

pub static BERNOULLI_CONVENTION: Convention = Convention {
    keyword: "convention",
    choices: &[
        Choice {
            canonical: "minus",
            synonyms: &["negative", "-"],
            meaning: "B1 = -1/2 (DLMF, Mathematica, SciPy)",
        },
        Choice {
            canonical: "plus",
            synonyms: &["positive", "+"],
            meaning: "B1 = +1/2 (SymPy)",
        },
    ],
};

pub static BERNOULLI: Op = Op::function(
    "native.bernoulli",
    "sympy_bela.ext.native.bernoulli",
    &[pos("n", Ty::Basic), kwonly_required("convention", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let n = a.expr(c, 0)?;
        // B_n(0) is the "minus" sequence and B_n(1) the "plus" one; SymPy's
        // bernoulli(n) is the latter.
        let minus = choice(c, a, 1)?.canonical == "minus";
        let args = if minus {
            vec![n, c.core.zero()]
        } else {
            vec![n]
        };
        // The number operation retains its existing exact evaluations.
        // The separate polynomial constructor bounds work on B_n(x).
        let _profile = minus.then(bela_core::build::memo::profile::sympy);
        Ok(Value::Expr(c.core.func(Func::Bernoulli, &args)?))
    },
)
.native_construction()
.conventions(&[&BERNOULLI_CONVENTION])
.missing_argument_hint(
    "pass convention=\"minus\" (B1 = -1/2: DLMF, Mathematica, SciPy) or \
     convention=\"plus\" (B1 = +1/2: SymPy)",
)
.source_documentation(Some(
    "The n-th Bernoulli number. convention=\"minus\" gives B1 = -1/2 (DLMF, \
     Mathematica, SciPy; also \"negative\" or \"-\"), convention=\"plus\" gives B1 = +1/2 \
     (SymPy; also \"positive\" or \"+\"). Matching ignores case.",
));

crate::register_ops! { BERNOULLI }
