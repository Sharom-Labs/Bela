//! Beam plots: shear force, bending moment, slope, deflection and shear
//! stress over the beam (per direction for `Beam3D`), the four-panel
//! loading results, and the influence-line diagrams.

use super::slim_ph3_objects::{Object as B, global, kw, tuple};
use crate::{Ctx, NativeError, Result, Value};
use bela_core::Error;
fn value_error(message: impl Into<String>) -> NativeError {
    Error::InvalidArgument(message.into()).into()
}
fn unbound_local_error(message: impl Into<String>) -> NativeError {
    Error::UnboundLocal(message.into()).into()
}

fn plot_fn<'c>(c: &'c Ctx<'c>) -> Result<B<'c>> {
    global(c, "sympy.plotting.plot", "plot")
}

fn plot_grid<'c>(c: &'c Ctx<'c>, plots: Vec<B<'c>>) -> Result<B<'c>> {
    let n = plots.len();
    let mut args: Vec<B<'c>> = vec![B::new(c, Value::int(n as i64)), B::new(c, Value::int(1))];
    args.extend(plots);
    global(c, "sympy.plotting.plotgrid", "PlotGrid")?.call1(tuple(c, args)?)
}

fn subs_or_empty<'c>(c: &'c Ctx<'c>, subs: Option<&B<'c>>) -> Result<B<'c>> {
    match subs {
        Some(s) if !s.is_none() => Ok(s.clone()),
        _ => kw(c, &[]),
    }
}

/// Every symbol of `e` but `skip` must be given a value in `subs`.
fn require_values(e: &B<'_>, skip: &B<'_>, subs: &B<'_>, message: &str) -> Result<()> {
    let symbol = global(e.context(), "sympy", "Symbol")?;
    for sym in e.call_method1("atoms", (symbol,))?.try_iter()? {
        let sym = sym?;
        if !sym.eq(skip)? && !subs.contains(&sym)? {
            return Err(value_error(format!(
                "{message} of {} was not passed.",
                sym.str()?
            )));
        }
    }
    Ok(())
}

/// The beam length, substituted when `subs` gives it.
fn length<'c>(this: &B<'c>, subs: &B<'c>) -> Result<B<'c>> {
    let l = this.getattr("length")?;
    if subs.contains(&l)? {
        subs.get_item(&l)
    } else {
        Ok(l)
    }
}

struct Curve {
    method: &'static str,
    title: &'static str,
    ylabel: &'static str,
    color: &'static str,
}

const CURVES: &[(&str, Curve)] = &[
    (
        "shear_force",
        Curve {
            method: "shear_force",
            title: "Shear Force",
            ylabel: r"$\mathrm{V}$",
            color: "g",
        },
    ),
    (
        "bending_moment",
        Curve {
            method: "bending_moment",
            title: "Bending Moment",
            ylabel: r"$\mathrm{M}$",
            color: "b",
        },
    ),
    (
        "slope",
        Curve {
            method: "slope",
            title: "Slope",
            ylabel: r"$\theta$",
            color: "m",
        },
    ),
    (
        "deflection",
        Curve {
            method: "deflection",
            title: "Deflection",
            ylabel: r"$\delta$",
            color: "r",
        },
    ),
    (
        "shear_stress",
        Curve {
            method: "shear_stress",
            title: "Shear Stress",
            ylabel: r"$\tau$",
            color: "r",
        },
    ),
];

fn curve(kind: &str) -> Result<&'static Curve> {
    CURVES
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, c)| c)
        .ok_or_else(|| value_error(format!("unknown beam plot {kind}")))
}

fn line<'c>(this: &B<'c>, curve_spec: &Curve, subs: &B<'c>, show: Option<bool>) -> Result<B<'c>> {
    let c = this.context();
    let expr = this.call_method0(curve_spec.method)?;
    let x = this.getattr("variable")?;
    let message = if curve_spec.method == "shear_stress" {
        "value"
    } else {
        "Value"
    };
    require_values(&expr, &x, subs, message)?;
    let l = length(this, subs)?;
    let kw = kw(c, &[])?;
    kw.set_item("title", curve_spec.title)?;
    kw.set_item("xlabel", r"$\mathrm{x}$")?;
    kw.set_item("ylabel", curve_spec.ylabel)?;
    kw.set_item("line_color", curve_spec.color)?;
    if let Some(s) = show {
        kw.set_item("show", s)?;
    }
    let range = tuple(c, [x, B::new(c, Value::int(0)), l])?;
    plot_fn(c)?.call((expr.call_method1("subs", (subs,))?, range), Some(&kw))
}

/// `Beam.plot_<kind>(self, subs=None)`.
fn _beam_plot<'c>(this: &B<'c>, kind: &str, subs: Option<&B<'c>>) -> Result<B<'c>> {
    let subs = subs_or_empty(this.context(), subs)?;
    line(this, curve(kind)?, &subs, None)
}

/// `Beam.plot_loading_results(self, subs=None)`.
fn _beam_plot_loading_results<'c>(this: &B<'c>, subs: Option<&B<'c>>) -> Result<B<'c>> {
    let c = this.context();
    let subs = subs_or_empty(c, subs)?;
    require_values(
        &this.call_method0("deflection")?,
        &this.getattr("variable")?,
        &subs,
        "Value",
    )?;
    let mut plots = Vec::new();
    for kind in ["shear_force", "bending_moment", "slope", "deflection"] {
        plots.push(line(this, curve(kind)?, &subs, Some(false))?);
    }
    plot_grid(c, plots)
}

/// The influence-line diagrams: `kind` is "reactions", "shear" or "moment".
fn _beam_plot_ild<'c>(this: &B<'c>, kind: &str, subs: Option<&B<'c>>) -> Result<B<'c>> {
    let c = this.context();
    let attr = this.getattr(format!("_ild_{kind}").as_str())?;
    if !attr.is_truthy()? {
        let (what, name) = match kind {
            "reactions" => ("reaction", "reaction"),
            other => (other, other),
        };
        return Err(value_error(format!(
            "I.L.D. {what} equation{} not found. Please use solve_for_ild_{}() to generate the I.L.D. {name} equations.",
            if kind == "reactions" { "s" } else { "" },
            kind
        )));
    }
    let a = this.getattr("ild_variable")?;
    let subs = subs_or_empty(c, subs)?;
    let l = this.getattr("_length")?;
    let plot = plot_fn(c)?;
    let zero = B::new(c, Value::int(0));
    if kind == "reactions" {
        for reaction in attr.try_iter()? {
            require_values(&attr.get_item(reaction?)?, &a, &subs, "Value")?;
        }
        require_values(&l, &a, &subs, "Value")?;
        let mut plots = Vec::new();
        for reaction in attr.try_iter()? {
            let reaction = reaction?;
            let kw = kw(c, &[])?;
            kw.set_item("title", "I.L.D. for Reactions")?;
            kw.set_item("xlabel", &a)?;
            kw.set_item("ylabel", &reaction)?;
            kw.set_item("line_color", "blue")?;
            kw.set_item("show", false)?;
            let range = tuple(
                c,
                [a.clone(), zero.clone(), l.call_method1("subs", (&subs,))?],
            )?;
            plots.push(plot.call(
                (
                    attr.get_item(&reaction)?.call_method1("subs", (&subs,))?,
                    range,
                ),
                Some(&kw),
            )?);
        }
        return plot_grid(c, plots);
    }
    require_values(&attr, &a, &subs, "Value")?;
    require_values(&l, &a, &subs, "Value")?;
    let (title, ylabel) = if kind == "shear" {
        ("I.L.D. for Shear", r"$\mathrm{V}$")
    } else {
        ("I.L.D. for Moment", r"$\mathrm{M}$")
    };
    let kw = kw(c, &[])?;
    kw.set_item("title", title)?;
    kw.set_item("xlabel", r"$\mathrm{a}$")?;
    kw.set_item("ylabel", ylabel)?;
    kw.set_item("line_color", "blue")?;
    kw.set_item("show", true)?;
    let range = tuple(c, [a, zero, l])?;
    plot.call((attr.call_method1("subs", (&subs,))?, range), Some(&kw))
}

/// The per-direction colors and labels of `Beam3D` plots.
fn line3d<'c>(this: &B<'c>, kind: &str, dir: &str, subs: &B<'c>) -> Result<B<'c>> {
    let c = this.context();
    let (i, colors, title, ylabel) = match kind {
        "shear_force" => (0, ["r", "g", "b"], "Shear Force", r"$\mathrm{V(%c)}$"),
        "bending_moment" => (0, ["g", "c", "m"], "Bending Moment", r"$\mathrm{M(%c)}$"),
        "slope" => (0, ["b", "m", "g"], "Slope", r"$\mathrm{\theta(%c)}$"),
        "deflection" => (0, ["m", "r", "c"], "Deflection", r"$\mathrm{\delta(%c)}$"),
        _ => (0, ["r", "g", "b"], "Shear stress", r"$\tau(%c)$"),
    };
    let _ = i;
    let dir_num = match dir {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        // The source leaves `dir_num` unbound for any other direction.
        _ => {
            return Err(unbound_local_error(
                "cannot access local variable 'dir_num' where it is not associated with a value",
            ));
        }
    };
    let expr = this.call_method0(kind)?.get_item(dir_num)?;
    let x = this.getattr("variable")?;
    require_values(&expr, &x, subs, "Value")?;
    let l = length(this, subs)?;
    let d = dir.chars().next().unwrap_or('x');
    let kw = kw(c, &[])?;
    kw.set_item("show", false)?;
    kw.set_item("title", format!("{title} along {d} direction"))?;
    kw.set_item("xlabel", r"$\mathrm{X}$")?;
    kw.set_item("ylabel", ylabel.replace("%c", &d.to_string()))?;
    kw.set_item("line_color", colors[dir_num])?;
    let range = tuple(c, [x, B::new(c, Value::int(0)), l])?;
    plot_fn(c)?.call((expr.call_method1("subs", (subs,))?, range), Some(&kw))
}

/// `Beam3D.plot_<kind>(self, dir="all", subs=None)`.
fn _beam3d_plot<'c>(this: &B<'c>, kind: &str, dir: &str, subs: Option<&B<'c>>) -> Result<B<'c>> {
    let c = this.context();
    let subs = subs_or_empty(c, subs)?;
    let dir = dir.to_lowercase();
    if ["x", "y", "z"].contains(&dir.as_str()) {
        return line3d(this, kind, &dir, &subs)?.call_method0("show");
    }
    let mut plots = Vec::new();
    for d in ["x", "y", "z"] {
        plots.push(line3d(this, kind, d, &subs)?);
    }
    plot_grid(c, plots)
}

/// `Beam3D._plot_<kind>(self, dir, subs=None)`.
fn _beam3d_line<'c>(this: &B<'c>, kind: &str, dir: &str, subs: Option<&B<'c>>) -> Result<B<'c>> {
    let subs = subs_or_empty(this.context(), subs)?;
    line3d(this, kind, dir, &subs)
}

/// `Beam3D.plot_loading_results(self, dir="x", subs=None)`.
fn _beam3d_plot_loading_results<'c>(
    this: &B<'c>,
    dir: &str,
    subs: Option<&B<'c>>,
) -> Result<B<'c>> {
    let c = this.context();
    let subs = subs_or_empty(c, subs)?;
    let dir = dir.to_lowercase();
    let mut plots = Vec::new();
    for kind in ["shear_force", "bending_moment", "slope", "deflection"] {
        plots.push(line3d(this, kind, &dir, &subs)?);
    }
    plot_grid(c, plots)
}

use super::slim_ph1_protocol as protocol;
use crate::op::{Lit, opt, pos};
use crate::{Op, Ty};
static PLOT: Op = Op::function(
    "_slim_ph3_beam_plot",
    "sympy_bela._runtime._slim_ph3_beam_plot",
    &[
        pos("this", Ty::Any),
        pos("kind", Ty::Str),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(2));
        _beam_plot(&this, &protocol::text(c, &a.value(1))?, Some(&subs)).map(|v| v.value)
    },
)
.borrow_objects();
static LOADING: Op = Op::function(
    "_slim_ph3_beam_plot_loading_results",
    "sympy_bela._runtime._slim_ph3_beam_plot_loading_results",
    &[pos("this", Ty::Any), opt("subs", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(1));
        _beam_plot_loading_results(&this, Some(&subs)).map(|v| v.value)
    },
)
.borrow_objects();
static ILD: Op = Op::function(
    "_slim_ph3_beam_plot_ild",
    "sympy_bela._runtime._slim_ph3_beam_plot_ild",
    &[
        pos("this", Ty::Any),
        pos("kind", Ty::Str),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(2));
        _beam_plot_ild(&this, &protocol::text(c, &a.value(1))?, Some(&subs)).map(|v| v.value)
    },
)
.borrow_objects();
static PLOT3: Op = Op::function(
    "_slim_ph3_beam3d_plot",
    "sympy_bela._runtime._slim_ph3_beam3d_plot",
    &[
        pos("this", Ty::Any),
        pos("kind", Ty::Str),
        pos("dir", Ty::Str),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(3));
        _beam3d_plot(
            &this,
            &protocol::text(c, &a.value(1))?,
            &protocol::text(c, &a.value(2))?,
            Some(&subs),
        )
        .map(|v| v.value)
    },
)
.borrow_objects();
static LINE3: Op = Op::function(
    "_slim_ph3_beam3d_line",
    "sympy_bela._runtime._slim_ph3_beam3d_line",
    &[
        pos("this", Ty::Any),
        pos("kind", Ty::Str),
        pos("dir", Ty::Str),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(3));
        _beam3d_line(
            &this,
            &protocol::text(c, &a.value(1))?,
            &protocol::text(c, &a.value(2))?,
            Some(&subs),
        )
        .map(|v| v.value)
    },
)
.borrow_objects();
static LOADING3: Op = Op::function(
    "_slim_ph3_beam3d_plot_loading_results",
    "sympy_bela._runtime._slim_ph3_beam3d_plot_loading_results",
    &[
        pos("this", Ty::Any),
        pos("dir", Ty::Str),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = B::new(c, a.value(0));
        let subs = B::new(c, a.value(2));
        _beam3d_plot_loading_results(&this, &protocol::text(c, &a.value(1))?, Some(&subs))
            .map(|v| v.value)
    },
)
.borrow_objects();
static REQUIRE: Op = Op::function(
    "_slim_ph3_beam_plot_require_values",
    "sympy_bela._runtime._slim_ph3_beam_plot_require_values",
    &[
        pos("expression", Ty::Any),
        pos("skip", Ty::Any),
        pos("subs", Ty::Any),
        pos("message", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        require_values(
            &B::new(c, a.value(0)),
            &B::new(c, a.value(1)),
            &B::new(c, a.value(2)),
            &protocol::text(c, &a.value(3))?,
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_ops! {PLOT,LOADING,ILD,PLOT3,LINE3,LOADING3,REQUIRE}
// ClassSpec-only renderer methods keep actual method dispatch available to C;
// rendering itself still requires the real runtime backend.
macro_rules! curves {
    ($beam:ident,$three:ident,$line:ident,$method:literal,$private:literal,$kind:literal) => {
        pub static $beam: Op = Op::method(
            concat!("Beam.", $method),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $method),
            "Beam",
            &[pos("self", Ty::Any), opt("subs", Ty::Any, Lit::None)],
            Ty::Any,
            |c, a| {
                _beam_plot(&B::new(c, a.value(0)), $kind, Some(&B::new(c, a.value(1))))
                    .map(|v| v.value)
            },
        )
        .borrow_objects();
        pub static $three: Op = Op::method(
            concat!("Beam3D.", $method),
            concat!("sympy.physics.continuum_mechanics.beam.Beam3D.", $method),
            "Beam3D",
            &[
                pos("self", Ty::Any),
                opt("dir", Ty::Str, Lit::Str("all")),
                opt("subs", Ty::Any, Lit::None),
            ],
            Ty::Any,
            |c, a| {
                _beam3d_plot(
                    &B::new(c, a.value(0)),
                    $kind,
                    &protocol::text(c, &a.value(1))?,
                    Some(&B::new(c, a.value(2))),
                )
                .map(|v| v.value)
            },
        )
        .borrow_objects();
        pub static $line: Op = Op::method(
            concat!("Beam3D.", $private),
            concat!("sympy.physics.continuum_mechanics.beam.Beam3D.", $private),
            "Beam3D",
            &[
                pos("self", Ty::Any),
                pos("dir", Ty::Str),
                opt("subs", Ty::Any, Lit::None),
            ],
            Ty::Any,
            |c, a| {
                _beam3d_line(
                    &B::new(c, a.value(0)),
                    $kind,
                    &protocol::text(c, &a.value(1))?,
                    Some(&B::new(c, a.value(2))),
                )
                .map(|v| v.value)
            },
        )
        .borrow_objects();
    };
}
curves!(
    SHEAR,
    SHEAR3,
    SHEAR_LINE3,
    "plot_shear_force",
    "_plot_shear_force",
    "shear_force"
);
curves!(
    MOMENT,
    MOMENT3,
    MOMENT_LINE3,
    "plot_bending_moment",
    "_plot_bending_moment",
    "bending_moment"
);
curves!(
    SLOPE,
    SLOPE3,
    SLOPE_LINE3,
    "plot_slope",
    "_plot_slope",
    "slope"
);
curves!(
    DEFLECTION,
    DEFLECTION3,
    DEFLECTION_LINE3,
    "plot_deflection",
    "_plot_deflection",
    "deflection"
);
curves!(
    STRESS,
    STRESS3,
    STRESS_LINE3,
    "plot_shear_stress",
    "_plot_shear_stress",
    "shear_stress"
);
macro_rules! ild_method {
    ($id:ident,$method:literal,$kind:literal) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $method),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $method),
            "Beam",
            &[pos("self", Ty::Any), opt("subs", Ty::Any, Lit::None)],
            Ty::Any,
            |c, a| {
                _beam_plot_ild(&B::new(c, a.value(0)), $kind, Some(&B::new(c, a.value(1))))
                    .map(|v| v.value)
            },
        )
        .borrow_objects();
    };
}
ild_method!(ILD_SHEAR, "plot_ild_shear", "shear");
ild_method!(ILD_MOMENT, "plot_ild_moment", "moment");
ild_method!(ILD_REACTIONS, "plot_ild_reactions", "reactions");
pub static LOADING_METHOD: Op = Op::method(
    "Beam.plot_loading_results",
    "sympy.physics.continuum_mechanics.beam.Beam.plot_loading_results",
    "Beam",
    &[pos("self", Ty::Any), opt("subs", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        _beam_plot_loading_results(&B::new(c, a.value(0)), Some(&B::new(c, a.value(1))))
            .map(|v| v.value)
    },
)
.borrow_objects();
pub static LOADING3_METHOD: Op = Op::method(
    "Beam3D.plot_loading_results",
    "sympy.physics.continuum_mechanics.beam.Beam3D.plot_loading_results",
    "Beam3D",
    &[
        pos("self", Ty::Any),
        opt("dir", Ty::Str, Lit::Str("x")),
        opt("subs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        _beam3d_plot_loading_results(
            &B::new(c, a.value(0)),
            &protocol::text(c, &a.value(1))?,
            Some(&B::new(c, a.value(2))),
        )
        .map(|v| v.value)
    },
)
.borrow_objects();
