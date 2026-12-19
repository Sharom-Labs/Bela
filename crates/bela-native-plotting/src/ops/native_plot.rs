//! `e.plot(x, over=(a, b))`: honest plot data as plain values (a dict of
//! series), so Python renderers and C callers read the same data. The
//! sampling and the honesty logic live in `bela_plotting::sample`.

use crate::op::{Lit, Op, Ty, kwonly, pos, posonly, varargs};
use crate::{Args, Ctx, Items, Result, Value, function_value};
use bela_core::{Compound, Error, Expr, Node};
use bela_plotting::sample::{self, BreakKind, Cell, Curve, Tape, Test};

const DEFAULT_CURVE_SAMPLES: usize = 200;
const DEFAULT_SURFACE_SAMPLES: usize = 50;
const DEFAULT_REGION_SAMPLES: usize = 256;
/// The largest surface grid side: a million points.
const MAX_SURFACE_SAMPLES: usize = 1000;

pub static NATIVE_PLOT: Op = Op::function(
    "native.plot",
    "sympy_bela.Expression.plot",
    &[
        posonly("expression", Ty::Basic),
        varargs("variables", Ty::Basic),
        kwonly("over", Ty::Any, Lit::None),
        kwonly("label", Ty::Str, Lit::None),
        kwonly("kind", Ty::Str, Lit::None),
        kwonly("samples", Ty::Int, Lit::None),
    ],
    Ty::Any,
    plot,
)
.source_documentation(Some(DOC));

const DOC: &str = "Plot the expression: e.plot(x, over=(a, b)).

What is plotted decides the kind: one variable gives a curve, two
variables a surface (kind=\"contour\" or \"heatmap\" for a flat view), a
Vector in one variable a parametric curve, an equation an implicit curve
and an inequality (or a conjunction of them) a shaded region. Two
variables take over= as a dict: over={x: (a, b), y: (c, d)}.

The plot is honest: curves never join across poles or jumps (the engine
supplies the break points), undefined or non-real stretches are gaps noted
in the legend, and sampling adapts to bends, oscillation and
singularities. Implicit curves and regions use outward-rounded interval
arithmetic, so thin features are never missed.

label= sets the legend text, kind= the style where a plot has several, and
samples= the starting number of samples (the grid or raster size in two
variables). The result is a Plot: combine plots with +, and render with
show(), save(path), to_matplotlib() or to_plotly() (pip install
bela[plot]).";

/// `sin.plot(over=(0, 2*pi))`: a native `Function` of one argument,
/// plotted as `sin(x).plot(x, over=..., label="sin")`.
pub static FUNCTION_PLOT: Op = Op::function(
    "native.Function.plot",
    "sympy_bela.ext.native.Function.plot",
    &[
        pos("self", Ty::Any),
        kwonly("over", Ty::Any, Lit::None),
        kwonly("label", Ty::Str, Lit::None),
        kwonly("kind", Ty::Str, Lit::None),
        kwonly("samples", Ty::Int, Lit::None),
    ],
    Ty::Any,
    function_plot,
)
.source_documentation(Some(FUNCTION_DOC));

const FUNCTION_DOC: &str = "Plot a function of one argument: f.plot(over=(a, b)).

The same as f(x).plot(x, over=(a, b)), labelled with the function's
name unless label= is given; kind= and samples= are as in
Expression.plot.";

crate::register_ops! { NATIVE_PLOT, FUNCTION_PLOT }

fn function_plot(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    if !function_value::is_function(&f) {
        return Err(Error::Type("Function.plot() needs a native Function".into()).into());
    }
    // Apply the function to a fresh symbol: a formula's own free symbols
    // (even one named `x`) are parameters, not the plot variable, so a
    // function that has any cannot be plotted.
    let fresh = c.core.new_dummy(Some("_plot"), &[]);
    let applied = function_value::call(c, &f, vec![Value::Expr(fresh.clone())], vec![])?;
    let applied = c.sympify_expr(&applied)?;
    let mut free: Vec<String> = c
        .core
        .free_symbols(&applied)
        .iter()
        .filter(|s| **s != fresh)
        .map(|s| s.to_string())
        .collect();
    if !free.is_empty() {
        free.sort();
        return Err(invalid(format!(
            "Function.plot(): the function has the free symbol{} {}; plotting needs a function \
             with no free symbols (substitute values for them first)",
            if free.len() == 1 { "" } else { "s" },
            free.join(", ")
        )));
    }
    let x = c.core.symbol("x");
    let e = Value::Expr(c.core.xreplace_pairs_pub(&applied, &[(fresh, x.clone())]));
    let label = match a.value(2) {
        Value::None => Value::str(&function_value::name(c, &f)?),
        given => given,
    };
    let keywords = [
        ("over", a.value(1)),
        ("label", label),
        ("kind", a.value(3)),
        ("samples", a.value(4)),
    ];
    let args = crate::bind(&NATIVE_PLOT, vec![e, Value::Expr(x)], keywords)?;
    NATIVE_PLOT.run(c, &args)
}

fn invalid(message: impl Into<String>) -> crate::NativeError {
    Error::InvalidArgument(message.into()).into()
}

/// What is plotted decides the kind.
enum Shape {
    Graph,
    Surface,
    Parametric(Vec<Expr>),
    /// An equation: its two sides.
    Implicit(Expr, Expr),
    Region,
}

fn is_relation(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(
            Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan
            | Compound::Unequality,
            _,
        ) => true,
        Node::Compound(Compound::And | Compound::Or | Compound::Not, args) => {
            args.iter().all(|a| is_relation(a) || is_equation(a))
        }
        _ => false,
    }
}

fn is_equation(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Equality, _))
}

/// The components of a vector, or None.
fn components(c: &Ctx<'_>, e: &Expr) -> Result<Option<Vec<Expr>>> {
    if !bela_vector_core::is_vector(e) {
        return Ok(None);
    }
    Ok(Some(bela_vector_core::components(c.core, e)?))
}

fn shape(c: &Ctx<'_>, e: &Expr, variables: usize) -> Result<Shape> {
    if let Some(parts) = components(c, e)? {
        return Ok(Shape::Parametric(parts));
    }
    Ok(if is_equation(e) {
        Shape::Implicit(e.args()[0].clone(), e.args()[1].clone())
    } else if is_relation(e) {
        Shape::Region
    } else if variables == 2 {
        Shape::Surface
    } else {
        Shape::Graph
    })
}

/// The variables, which must be given (`e.plot(x, over=(a, b))`).
fn variables(c: &Ctx<'_>, a: &Args) -> Result<Vec<Expr>> {
    let given = a.varargs_exprs(c)?;
    if given.is_empty() {
        return Err(invalid(
            "plot needs its variables, as in e.plot(x, over=(a, b))",
        ));
    }
    Ok(given)
}

/// A range `(a, b)` (a tuple, list or `Interval`) as expressions.
fn range(c: &Ctx<'_>, v: &Value) -> Result<Option<[Expr; 2]>> {
    if let Value::Expr(e) = v {
        return Ok(match e.node() {
            Node::Compound(Compound::Interval | Compound::Tuple, args) if args.len() >= 2 => {
                Some([args[0].clone(), args[1].clone()])
            }
            _ => None,
        });
    }
    match c.items(v)? {
        Some(Items::Sequence(items)) if items.len() == 2 => Ok(Some([
            c.sympify_expr(&items[0])?,
            c.sympify_expr(&items[1])?,
        ])),
        _ => Ok(None),
    }
}

/// `over=`: one range for one variable, or a dict from variable to range.
fn over(c: &Ctx<'_>, a: &Args, variables: &[Expr]) -> Result<Vec<([Expr; 2], [f64; 2])>> {
    let v = a.value(2);
    if v.is_none() {
        return Err(invalid(
            "plot needs the range to plot over, as in e.plot(x, over=(a, b))",
        ));
    }
    let mapping = match &v {
        Value::Expr(_) => None,
        v => match c.items(v)? {
            Some(Items::Mapping(items)) => Some(items),
            _ => None,
        },
    };
    let ranges: Vec<[Expr; 2]> = if let Some(items) = mapping {
        let mut out = Vec::new();
        for var in variables {
            let found = items
                .iter()
                .find(|(k, _)| c.sympify_expr(k).is_ok_and(|k| &k == var));
            let Some((_, r)) = found else {
                return Err(invalid(format!("over= has no range for {var}")));
            };
            out.push(
                range(c, r)?
                    .ok_or_else(|| invalid(format!("over= range for {var} must be (a, b)")))?,
            );
        }
        if items.len() != variables.len() {
            return Err(invalid(
                "over= has a range for something that is not a plot variable",
            ));
        }
        out
    } else if variables.len() == 1 {
        vec![range(c, &v)?.ok_or_else(|| invalid("over= must be a range (a, b)"))?]
    } else {
        return Err(invalid(
            "plot in several variables takes over= as a dict, as in over={x: (a, b), y: (c, d)}",
        ));
    };
    ranges
        .into_iter()
        .zip(variables)
        .map(|(r, var)| {
            let lo = sample::constant(&r[0]);
            let hi = sample::constant(&r[1]);
            match (lo, hi) {
                (Some(lo), Some(hi)) if lo < hi => Ok((r, [lo, hi])),
                _ => Err(invalid(format!(
                    "the range for {var} must be finite real numbers a < b, not ({}, {})",
                    r[0], r[1]
                ))),
            }
        })
        .collect()
}

fn floats(v: impl IntoIterator<Item = f64>) -> Value {
    Value::List(v.into_iter().map(Value::Float).collect())
}

fn pair(p: [f64; 2]) -> Value {
    Value::Tuple(vec![Value::Float(p[0]), Value::Float(p[1])])
}

fn dict(fields: Vec<(&str, Value)>) -> Value {
    Value::Dict(fields.into_iter().map(|(k, v)| (Value::str(k), v)).collect())
}

/// A number for a legend note: four significant digits, no trailing zeros.
fn short(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let digits = (3 - v.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let text = format!("{v:.digits$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    if text == "-0" { "0".into() } else { text }
}

fn curve_fields(curve: &Curve, variable: &Expr, fields: &mut Vec<(&str, Value)>) {
    let segments = curve
        .segments
        .iter()
        .map(|s| Value::Tuple(s.coords.iter().map(|c| floats(c.iter().copied())).collect()))
        .collect();
    fields.push(("segments", Value::List(segments)));
    let of = |kind: BreakKind| {
        floats(curve.breaks.iter().filter(|b| b.kind == kind).map(|b| b.at))
    };
    fields.push(("poles", of(BreakKind::Pole)));
    fields.push(("jumps", of(BreakKind::Jump)));
    fields.push((
        "holes",
        Value::List(
            curve
                .breaks
                .iter()
                .filter(|b| b.kind == BreakKind::Hole)
                .map(|b| pair([b.at, b.value]))
                .collect(),
        ),
    ));
    fields.push(("gaps", Value::List(curve.gaps.iter().copied().map(pair).collect())));
    fields.push(("view", curve.view.map_or(Value::None, pair)));
    let notes = curve
        .gaps
        .iter()
        .map(|[lo, hi]| {
            Value::str(&format!(
                "undefined for {variable} in ({}, {})",
                short(*lo),
                short(*hi)
            ))
        })
        .collect();
    fields.push(("notes", Value::List(notes)));
}

fn plot(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let given = a.varargs.len();
    let shape = shape(c, &e, given)?;
    let needed = match shape {
        Shape::Graph | Shape::Parametric(_) => 1,
        _ => 2,
    };
    let vars = variables(c, a)?;
    if vars.len() != needed {
        let what = match shape {
            Shape::Parametric(_) => "a parametric curve has one parameter",
            Shape::Implicit(..) | Shape::Region => "a relation is plotted in two variables",
            _ => "plot takes one or two variables",
        };
        return Err(invalid(format!("{what}; got {}", vars.len())));
    }
    let ranges = over(c, a, &vars)?;
    let label = match a.value(3) {
        Value::None => Value::None,
        v => Value::str(&c.string(&v, "label")?),
    };
    let kind_given = match a.value(4) {
        Value::None => None,
        v => Some(c.string(&v, "kind")?.to_lowercase()),
    };
    let samples = match a.value(5) {
        Value::None => None,
        _ => {
            let n = a.int(c, 5)?;
            if !(2..=100_000).contains(&n) {
                return Err(invalid("samples= must be between 2 and 100000"));
            }
            Some(n as usize)
        }
    };
    let (default_kind, accepted): (&str, &[&str]) = match shape {
        Shape::Graph => ("curve", &["curve"]),
        Shape::Parametric(_) => ("parametric", &["parametric"]),
        Shape::Surface => ("surface", &["surface", "contour", "heatmap"]),
        Shape::Implicit(..) => ("implicit", &["implicit"]),
        Shape::Region => ("region", &["region"]),
    };
    let kind = match kind_given {
        None => default_kind.to_owned(),
        Some(k) if accepted.contains(&k.as_str()) => k,
        Some(k) => {
            return Err(invalid(format!(
                "kind={k:?} does not apply to this plot; valid choices: {}",
                accepted.join(", ")
            )));
        }
    };
    let mut fields: Vec<(&str, Value)> = vec![
        ("kind", Value::str(&kind)),
        ("label", label),
        ("expression", Value::Expr(e.clone())),
        ("variables", Value::List(vars.iter().cloned().map(Value::Expr).collect())),
        ("over", Value::List(ranges.iter().map(|(_, r)| pair(*r)).collect())),
    ];
    match &shape {
        Shape::Graph => {
            let tape = Tape::compile(&e, &vars)?;
            let ([lo, hi], [a0, b0]) = &ranges[0];
            let engine = sample::engine_breaks(c.core, &e, &vars[0], lo, hi);
            let curve = sample::graph(
                &tape,
                *a0,
                *b0,
                &engine,
                samples.unwrap_or(DEFAULT_CURVE_SAMPLES),
            );
            curve_fields(&curve, &vars[0], &mut fields);
        }
        Shape::Parametric(parts) => {
            let tapes = parts
                .iter()
                .map(|p| Tape::compile(p, &vars))
                .collect::<bela_core::Result<Vec<_>>>()?;
            let ([lo, hi], [a0, b0]) = &ranges[0];
            let mut engine: Vec<f64> = parts
                .iter()
                .flat_map(|p| sample::engine_breaks(c.core, p, &vars[0], lo, hi))
                .collect();
            engine.sort_by(f64::total_cmp);
            engine.dedup();
            let curve = sample::parametric(
                &tapes,
                *a0,
                *b0,
                &engine,
                samples.unwrap_or(DEFAULT_CURVE_SAMPLES),
            );
            curve_fields(&curve, &vars[0], &mut fields);
        }
        Shape::Surface => {
            if samples.is_some_and(|n| n > MAX_SURFACE_SAMPLES) {
                return Err(invalid(format!(
                    "samples= for a surface is the grid size per side (samples² points) and \
                     must be at most {MAX_SURFACE_SAMPLES}"
                )));
            }
            let tape = Tape::compile(&e, &vars)?;
            let (xs, ys, z) = sample::surface(
                &tape,
                ranges[0].1,
                ranges[1].1,
                samples.unwrap_or(DEFAULT_SURFACE_SAMPLES),
            );
            fields.push(("x", floats(xs)));
            fields.push(("y", floats(ys)));
            fields.push(("z", Value::List(z.into_iter().map(floats).collect())));
        }
        Shape::Implicit(lhs, rhs) => {
            let f = c.core.sub(lhs, rhs)?;
            let tape = Tape::compile(&f, &vars)?;
            region_fields(
                &Test::Zero(&tape),
                &ranges,
                samples.unwrap_or(DEFAULT_REGION_SAMPLES),
                &mut fields,
            );
        }
        Shape::Region => {
            let tape = Tape::compile(&e, &vars)?;
            region_fields(
                &Test::Holds(&tape),
                &ranges,
                samples.unwrap_or(DEFAULT_REGION_SAMPLES),
                &mut fields,
            );
        }
    }
    Ok(dict(vec![("series", Value::List(vec![dict(fields)]))]))
}

fn region_fields(
    test: &Test<'_>,
    ranges: &[([Expr; 2], [f64; 2])],
    samples: usize,
    fields: &mut Vec<(&str, Value)>,
) {
    let r = sample::region(test, ranges[0].1, ranges[1].1, samples);
    let rows = r
        .cells
        .chunks(r.n)
        .map(|row| Value::List(row.iter().map(|&s| Value::int_u64(s as u64)).collect()))
        .collect();
    fields.push(("x", pair(r.x)));
    fields.push(("y", pair(r.y)));
    fields.push(("cells", Value::List(rows)));
    let uncertain = r.cells.iter().filter(|&&s| s == Cell::Uncertain).count();
    let notes = if uncertain > 0 {
        vec![Value::str(&format!(
            "{uncertain} cells undecided near unbounded values"
        ))]
    } else {
        vec![]
    };
    fields.push(("notes", Value::List(notes)));
}
