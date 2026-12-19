//! SymPy's `global_parameters` that change how expressions are built,
//! per thread as in SymPy (`sympy/core/parameters.py`).
//!
//! `evaluate` (`with evaluate(False):`) is read by every constructor of
//! both adapters (Python and C) and by the kernels that build expressions
//! as SymPy's operators do. `distribute` and `exp_is_pow` change the engine
//! itself: without `distribute` a number is not
//! distributed over a sum (`2*(x + 1)` stays), and with `exp_is_pow`
//! `exp(x)` builds `Pow(E, x)`.

const EVALUATE: crate::build::memo::Field<bool> = crate::build::memo::field!(evaluate);
const EXP_IS_POW: crate::build::memo::Field<bool> = crate::build::memo::field!(exp_is_pow);
const DISTRIBUTE: crate::build::memo::Field<bool> = crate::build::memo::field!(distribute);

/// `global_parameters.distribute`.
pub fn distribute() -> bool {
    DISTRIBUTE.get()
}

/// Set `global_parameters.distribute` (`with distribute(on):`).
pub fn set_distribute(on: bool) {
    if DISTRIBUTE.replace(on) != on {
        crate::series::clear_cache();
    }
}

/// `global_parameters.exp_is_pow`.
pub fn exp_is_pow() -> bool {
    EXP_IS_POW.get()
}

/// Set `global_parameters.exp_is_pow` (`with _exp_is_pow(on):`). The
/// memos of values built in the other mode are dropped.
pub fn set_exp_is_pow(on: bool) {
    if EXP_IS_POW.replace(on) != on {
        crate::series::clear_cache();
    }
}

/// `global_parameters.evaluate`.
pub fn evaluate() -> bool {
    EVALUATE.get()
}

/// Set `global_parameters.evaluate` (`with evaluate(on):`). As SymPy's
/// `global_parameters.__setattr__`, a change clears the memos, so values
/// built in the other mode are not handed back.
pub fn set_evaluate(on: bool) {
    if EVALUATE.replace(on) != on {
        crate::clear_memos();
    }
}

/// Build a formula body without automatic evaluation. Restore the caller's
/// setting even if the callback returns an error or unwinds.
pub fn hold_evaluation<T>(build: impl FnOnce() -> T) -> T {
    let previous = evaluate();
    set_evaluate(false);
    let _restore = crate::unwind::OnDrop(move || set_evaluate(previous));
    build()
}

/// A global parameter by SymPy's name (`"evaluate"`, `"distribute"`,
/// `"exp_is_pow"`), or None for an unknown name.
pub fn get(name: &str) -> Option<bool> {
    Some(match name {
        "evaluate" => evaluate(),
        "distribute" => distribute(),
        "exp_is_pow" => exp_is_pow(),
        _ => return None,
    })
}

/// Set a global parameter by SymPy's name; false for an unknown name.
pub fn set(name: &str, on: bool) -> bool {
    match name {
        "evaluate" => set_evaluate(on),
        "distribute" => set_distribute(on),
        "exp_is_pow" => set_exp_is_pow(on),
        _ => return false,
    }
    true
}
