//! Function applications: named elementary functions (`\sin`, `\log_b`,
//! `\sqrt[n]`, ...), `f(x, y)`, `\min`/`\max`, and bra-ket notation.
use super::*;

pub(super) fn rule<'py>(cx: &Cx<'py>, name: &str, t: &Args<'py>) -> PyResult<Obj<'py>> {
    match name {
        "function_applied" => {
            let f = cx.call("Function", (t.at(0)?,))?;
            f.call1(PyTuple::new(
                cx.py,
                t.at(2)?.try_iter()?.collect::<PyResult<Vec<_>>>()?,
            )?)
        }
        "min" | "max" => {
            let args = PyTuple::new(cx.py, t.at(2)?.try_iter()?.collect::<PyResult<Vec<_>>>()?)?;
            sy(cx.py, if name == "min" { "Min" } else { "Max" })?.call1(args)
        }
        _ => unreachable!("function rule {name}"),
    }
}
