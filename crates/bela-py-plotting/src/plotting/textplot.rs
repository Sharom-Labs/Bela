//! `textplot`: an ASCII-art plot of a one-variable expression, sampled
//! through `lambdify` at `W` evenly spaced points and binned into `H` rows.
use pyo3::exceptions::{PyTypeError, PyValueError, PyZeroDivisionError};
use pyo3::prelude::*;
use pyo3::types::{PyComplex, PyList};

use super::pyfmt::{fmt_g, py_round};

fn is_valid(y: Option<f64>) -> bool {
    matches!(y, Some(v) if v.is_finite())
}

/// A sample as `textplot` sees it: `None` for an error or a complex value.
fn sample(f: &Bound<'_, PyAny>, x: f64) -> PyResult<Option<f64>> {
    let py = f.py();
    match f.call1((x,)) {
        Ok(v) => {
            if v.is_none() || v.is_instance_of::<PyComplex>() {
                Ok(None)
            } else {
                Ok(Some(
                    py.import("builtins")?
                        .getattr("float")?
                        .call1((v,))?
                        .extract()?,
                ))
            }
        }
        Err(e)
            if e.is_instance_of::<PyValueError>(py)
                || e.is_instance_of::<PyTypeError>(py)
                || e.is_instance_of::<PyZeroDivisionError>(py) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

fn linspace(start: f64, stop: f64, num: usize) -> Vec<f64> {
    (0..num)
        .map(|x| start + (stop - start) * x as f64 / (num as f64 - 1.0))
        .collect()
}

/// `Float(v).round()` as an int.
fn round_int(py: Python<'_>, v: f64) -> PyResult<i64> {
    let float = py.import("sympy_bela.sympy")?.getattr("Float")?;
    let r = float.call1((v,))?.call_method0("round")?;
    py.import("builtins")?
        .getattr("int")?
        .call1((r,))?
        .extract()
}

fn rescale(
    py: Python<'_>,
    y: &[Option<f64>],
    w: usize,
    h: usize,
    mi: f64,
    ma: f64,
) -> PyResult<Vec<Option<i64>>> {
    let norm = ma - mi;
    let offset = (ma + mi) / 2.0;
    let hf = h as f64;
    let mut out = Vec::with_capacity(w);
    for &v in &y[..w] {
        match v {
            Some(v) if v.is_finite() => {
                let normalized = (v - offset) / norm;
                if !normalized.is_finite() {
                    out.push(None);
                } else {
                    out.push(Some(round_int(
                        py,
                        (normalized * hf + hf / 2.0) * (hf - 1.0) / hf,
                    )?));
                }
            }
            _ => out.push(None),
        }
    }
    Ok(out)
}

fn lines(
    expr: &Bound<'_, PyAny>,
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    w: usize,
    h: usize,
) -> PyResult<Vec<String>> {
    let py = expr.py();
    let free = expr.getattr("free_symbols")?;
    if free.len()? > 1 {
        return Err(PyValueError::new_err(format!(
            "The expression must have a single variable. (Got {})",
            free.str()?
        )));
    }
    let root = py.import("sympy_bela.sympy")?;
    let x = if free.len()? == 1 {
        free.try_iter()?.next().expect("one symbol")?
    } else {
        root.getattr("Dummy")?.call0()?
    };
    let f = root
        .getattr("lambdify")?
        .call1((PyList::new(py, [x])?, expr))?;
    let real = |v: &Bound<'_, PyAny>| -> PyResult<f64> {
        let v = if v.is_instance_of::<PyComplex>() && v.getattr("imag")?.eq(0)? {
            v.getattr("real")?
        } else {
            v.clone()
        };
        py.import("builtins")?
            .getattr("float")?
            .call1((v,))?
            .extract()
    };
    let (a, b) = (real(a)?, real(b)?);
    let xs = linspace(a, b, w);
    let mut y = Vec::with_capacity(w);
    for &v in &xs {
        y.push(sample(&f, v)?);
    }
    let valid: Vec<f64> = y
        .iter()
        .filter(|v| is_valid(**v))
        .map(|v| v.unwrap())
        .collect();
    let (mut mi, mut ma) = if valid.is_empty() {
        (-1.0, 1.0)
    } else {
        let ma = valid[1..]
            .iter()
            .fold(valid[0], |m, &x| if x > m { x } else { m });
        let mi = valid[1..]
            .iter()
            .fold(valid[0], |m, &x| if x < m { x } else { m });
        if ma == mi {
            if ma != 0.0 {
                if 2.0 * ma < 0.0 {
                    (2.0 * ma, 0.0)
                } else {
                    (0.0, 2.0 * ma)
                }
            } else {
                (-1.0, 1.0)
            }
        } else {
            (mi, ma)
        }
    };
    let precision = -((ma - mi).log10().floor() as i64 - 1);
    mi = py_round(mi, precision);
    ma = py_round(ma, precision);
    let y = rescale(py, &y, w, h, mi, ma)?;
    let bins = linspace(mi, ma, h);
    let margin = 7;
    let mut out = Vec::with_capacity(h + 1);
    for row in (0..h as i64).rev() {
        let mut s = vec![' '; w];
        for i in 0..w {
            if y[i] == Some(row) {
                let prev = |d: i64| i == 0 || y[i - 1] == Some(row + d);
                let next = |d: i64| i == w - 1 || y[i + 1] == Some(row + d);
                s[i] = if prev(-1) && next(1) {
                    '/'
                } else if prev(1) && next(-1) {
                    '\\'
                } else {
                    '.'
                };
            }
        }
        if row == 0 {
            s.iter_mut().for_each(|c| *c = '_');
        }
        let hh = h as i64;
        let prefix: String = if row == 0 || row == hh / 2 || row == hh - 1 {
            format!("{:>margin$}", fmt_g(bins[row as usize]))
                .chars()
                .take(margin)
                .collect()
        } else {
            " ".repeat(margin)
        };
        let mut s: String = s.into_iter().collect();
        if row == hh / 2 {
            s = s.replace(' ', "-");
        }
        out.push(format!("{prefix} |{s}"));
    }
    let half = w / 2;
    let mut bottom = " ".repeat(margin + 2);
    bottom += &format!("{:<half$}", fmt_g(xs[0]));
    let mid_width = if w % 2 == 1 {
        half
    } else {
        half.saturating_sub(1)
    };
    bottom += &format!("{:<mid_width$}", fmt_g(xs[w / 2]));
    bottom += &fmt_g(xs[w - 1]);
    out.push(bottom);
    Ok(out)
}

/// The lines of `textplot_str`, computed when first requested (as the
/// source generator does).
#[pyclass(
    name = "textplot_str_iterator",
    module = "sympy_bela.plotting.textplot",
    unsendable
)]
struct Lines {
    args: Option<(Py<PyAny>, Py<PyAny>, Py<PyAny>, usize, usize)>,
    lines: std::vec::IntoIter<String>,
}

#[pymethods]
impl Lines {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<String>> {
        if let Some((e, a, b, w, h)) = self.args.take() {
            self.lines = lines(e.bind(py), a.bind(py), b.bind(py), w, h)?.into_iter();
        }
        Ok(self.lines.next())
    }
}

// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__textplot__textplot_str!()]
#[pyfunction(signature = (expr, a, b, W=55, H=21))]
#[allow(non_snake_case)]
fn textplot_str(expr: Py<PyAny>, a: Py<PyAny>, b: Py<PyAny>, W: usize, H: usize) -> Lines {
    Lines {
        args: Some((expr, a, b, W, H)),
        lines: Vec::new().into_iter(),
    }
}

// Python docstring: SymPy's (see the bela-docs crate).
#[doc = bela_docs::sympy__plotting__textplot__textplot!()]
#[pyfunction(signature = (expr, a, b, W=55, H=21))]
#[allow(non_snake_case)]
fn textplot(
    expr: &Bound<'_, PyAny>,
    a: &Bound<'_, PyAny>,
    b: &Bound<'_, PyAny>,
    W: usize,
    H: usize,
) -> PyResult<()> {
    let print = expr.py().import("builtins")?.getattr("print")?;
    for line in lines(expr, a, b, W, H)? {
        print.call1((line,))?;
    }
    Ok(())
}

pub(crate) fn fill(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(textplot_str, m)?)?;
    m.add_function(wrap_pyfunction!(textplot, m)?)?;
    Ok(())
}
