//! Shared-table operations of `sympy.physics.quantum.circuitplot` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassAttrs, ClassSpec};
use crate::object::{attr, dict, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::ops::polys::elements::operators::{Arith, binary};
use crate::value::Value;
use bela_core::Error;

/// `__init__(self, c, nqubits, **kwargs)`
pub static CIRCUITPLOT_DUNDER_INIT: Op = Op::method(
    "CircuitPlot.__init__",
    "sympy.physics.quantum.circuitplot.CircuitPlot.__init__",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("c", Ty::Any),
        pos("nqubits", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    circuitplot_dunder_init,
)
.borrow_objects();

fn circuitplot_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for name in ["np", "matplotlib"] {
        if !c.truthy(&global(c, name)?)? {
            return Err(Error::Import("numpy or matplotlib not available.".into()).into());
        }
    }
    attr::set(c, &this, "circuit", a.value(1))?;
    let args = attr::get(c, &attr::get(c, &this, "circuit")?, "args")?;
    attr::set(c, &this, "ngates", Value::int(slot::len(c, &args)? as i64))?;
    attr::set(c, &this, "nqubits", a.value(2))?;
    attr::call(
        c,
        &this,
        "update",
        vec![Value::Dict(
            a.varkw
                .iter()
                .map(|(k, v)| (Value::str(k), v.clone()))
                .collect(),
        )],
    )?;
    for name in [
        "_create_grid",
        "_create_figure",
        "_plot_wires",
        "_plot_gates",
        "_finish",
    ] {
        attr::call(c, &this, name, vec![])?;
    }
    Ok(Value::None)
}

/// `_create_grid(self)`
pub static CIRCUITPLOT_CREATE_GRID: Op = Op::method(
    "CircuitPlot._create_grid",
    "sympy.physics.quantum.circuitplot.CircuitPlot._create_grid",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_create_grid,
)
.borrow_objects();

fn circuitplot_create_grid(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let scale = attr::get(c, &this, "scale")?;
    let mut grids = Vec::new();
    for count in ["nqubits", "ngates"] {
        let arange = attr::get(c, &global(c, "np")?, "arange")?;
        let stop = binary(c, Arith::Mul, &attr::get(c, &this, count)?, &scale)?;
        grids.push(c.host.call_kw(
            &arange,
            vec![Value::Float(0.0), stop, scale.clone()],
            vec![("dtype".into(), global(c, "float")?)],
        )?);
    }
    attr::set(c, &this, "_wire_grid", grids.remove(0))?;
    attr::set(c, &this, "_gate_grid", grids.remove(0))?;
    Ok(Value::None)
}

/// `_create_figure(self)`
pub static CIRCUITPLOT_CREATE_FIGURE: Op = Op::method(
    "CircuitPlot._create_figure",
    "sympy.physics.quantum.circuitplot.CircuitPlot._create_figure",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_create_figure,
)
.borrow_objects();

fn circuitplot_create_figure(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let figure_function = attr::get(c, &global(c, "pyplot")?, "figure")?;
    let width = binary(
        c,
        Arith::Mul,
        &attr::get(c, &this, "ngates")?,
        &attr::get(c, &this, "scale")?,
    )?;
    let height = binary(
        c,
        Arith::Mul,
        &attr::get(c, &this, "nqubits")?,
        &attr::get(c, &this, "scale")?,
    )?;
    let figure = c.host.call_kw(
        &figure_function,
        vec![],
        vec![
            ("figsize".into(), pair(width, height)),
            ("facecolor".into(), Value::str("w")),
            ("edgecolor".into(), Value::str("w")),
        ],
    )?;
    attr::set(c, &this, "_figure", figure)?;
    let ax = attr::call_kw(
        c,
        &attr::get(c, &this, "_figure")?,
        "add_subplot",
        vec![Value::int(1), Value::int(1), Value::int(1)],
        vec![("frameon".into(), Value::Bool(true))],
    )?;
    attr::call(c, &ax, "set_axis_off", vec![])?;
    let offset = binary(
        c,
        Arith::Mul,
        &Value::Float(0.5),
        &attr::get(c, &this, "scale")?,
    )?;
    for (grid, method) in [("_gate_grid", "set_xlim"), ("_wire_grid", "set_ylim")] {
        let function = attr::get(c, &ax, method)?;
        let first = grid_item(c, &this, grid, Value::int(0))?;
        let low = binary(c, Arith::Sub, &first, &offset)?;
        let last = grid_item(c, &this, grid, Value::int(-1))?;
        let high = binary(c, Arith::Add, &last, &offset)?;
        c.host.call_object(&function, vec![low, high])?;
    }
    attr::call(c, &ax, "set_aspect", vec![Value::str("equal")])?;
    attr::set(c, &this, "_axes", ax)?;
    Ok(Value::None)
}

/// `_plot_wires(self)`
pub static CIRCUITPLOT_PLOT_WIRES: Op = Op::method(
    "CircuitPlot._plot_wires",
    "sympy.physics.quantum.circuitplot.CircuitPlot._plot_wires",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_plot_wires,
)
.borrow_objects();

fn circuitplot_plot_wires(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let start = grid_item(c, &this, "_gate_grid", Value::int(0))?;
    let stop = grid_item(c, &this, "_gate_grid", Value::int(-1))?;
    let xstart = binary(c, Arith::Sub, &start, &attr::get(c, &this, "scale")?)?;
    let xstop = binary(c, Arith::Add, &stop, &attr::get(c, &this, "scale")?)?;
    let n = c.host.index_integer(&attr::get(c, &this, "nqubits")?)?;
    let mut i = bela_core::Integer::from(0);
    while i < n {
        let y = grid_item(c, &this, "_wire_grid", Value::Int(i.clone()))?;
        let second_y = grid_item(c, &this, "_wire_grid", Value::Int(i.clone()))?;
        line(
            c,
            &this,
            pair(xstart.clone(), xstop.clone()),
            pair(y.clone(), second_y),
        )?;
        let labels = attr::get(c, &this, "labels")?;
        if c.truthy(&labels)? {
            let get_init = attr::get(c, &attr::get(c, &this, "inits")?, "get")?;
            let label = slot::get_item(c, &attr::get(c, &this, "labels")?, &Value::Int(i.clone()))?;
            let init = c.host.call_object(&get_init, vec![label])?;
            let extra = if c.truthy(&init)? {
                Value::Float(0.25)
            } else {
                Value::int(0)
            };
            let text_function = attr::get(c, &attr::get(c, &this, "_axes")?, "text")?;
            let buffer = attr::get(c, &this, "label_buffer")?;
            let x = binary(
                c,
                Arith::Sub,
                &binary(c, Arith::Sub, &xstart, &buffer)?,
                &extra,
            )?;
            let render = if c.host.exports_containers() {
                Some(global(c, "render_label")?)
            } else {
                None
            };
            let label = slot::get_item(c, &attr::get(c, &this, "labels")?, &Value::Int(i.clone()))?;
            let inits = attr::get(c, &this, "inits")?;
            let text = if let Some(render) = render {
                c.host.call_object(&render, vec![label, inits])?
            } else {
                render_label_impl(c, &label, &inits)?
            };
            c.host.call_kw(
                &text_function,
                vec![x, y, text],
                vec![
                    ("size".into(), attr::get(c, &this, "fontsize")?),
                    ("color".into(), Value::str("k")),
                    ("ha".into(), Value::str("center")),
                    ("va".into(), Value::str("center")),
                ],
            )?;
        }
        i = i.add(&bela_core::Integer::from(1));
    }
    attr::call(c, &this, "_plot_measured_wires", vec![])?;
    Ok(Value::None)
}

/// `_plot_measured_wires(self)`
pub static CIRCUITPLOT_PLOT_MEASURED_WIRES: Op = Op::method(
    "CircuitPlot._plot_measured_wires",
    "sympy.physics.quantum.circuitplot.CircuitPlot._plot_measured_wires",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_plot_measured_wires,
)
.borrow_objects();

fn circuitplot_plot_measured_wires(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let measurements = attr::call(c, &this, "_measurements", vec![])?;
    let stop = grid_item(c, &this, "_gate_grid", Value::int(-1))?;
    let dy = Value::Float(0.04);
    let it = iter::of(c, &measurements)?;
    while let Some(wire) = c.host.next_item(&it)? {
        let grid = attr::get(c, &this, "_gate_grid")?;
        let gate = slot::get_item(c, &measurements, &wire)?;
        let start = slot::get_item(c, &grid, &gate)?;
        let end = binary(c, Arith::Add, &stop, &attr::get(c, &this, "scale")?)?;
        let y = binary(
            c,
            Arith::Add,
            &grid_item(c, &this, "_wire_grid", wire.clone())?,
            &dy,
        )?;
        let second_y = binary(
            c,
            Arith::Add,
            &grid_item(c, &this, "_wire_grid", wire)?,
            &dy,
        )?;
        line(c, &this, pair(start, end), pair(y, second_y))?;
    }
    let gates = attr::call(c, &this, "_gates", vec![])?;
    let it = iter::of(c, &gates)?;
    let mut i = 0;
    while let Some(gate) = c.host.next_item(&it)? {
        let controlled = if c.host.exports_containers() {
            let classes = Value::Tuple(vec![global(c, "CGate")?, global(c, "CGateS")?]);
            c.host.instance_of(&gate, &classes)?
        } else {
            is_instance(c, &gate, "CGate")? || is_instance(c, &gate, "CGateS")?
        };
        if controlled {
            let controls = attr::get(c, &gate, "controls")?;
            let targets = attr::get(c, &gate, "targets")?;
            let wires = binary(c, Arith::Add, &controls, &targets)?;
            let iterator = iter::of(c, &wires)?;
            while let Some(wire) = c.host.next_item(&iterator)? {
                if slot::contains(c, &measurements, &wire)? {
                    let now = grid_item(c, &this, "_gate_grid", Value::int(i))?;
                    let grid = attr::get(c, &this, "_gate_grid")?;
                    let gate_idx = slot::get_item(c, &measurements, &wire)?;
                    let then = slot::get_item(c, &grid, &gate_idx)?;
                    if c.host.compare(">", &now, &then)? {
                        let low = extreme(c, &wires, true)?;
                        let high = extreme(c, &wires, false)?;
                        let first = grid_item(c, &this, "_gate_grid", Value::int(i))?;
                        let first = binary(c, Arith::Sub, &first, &dy)?;
                        let second = grid_item(c, &this, "_gate_grid", Value::int(i))?;
                        let second = binary(c, Arith::Sub, &second, &dy)?;
                        line(c, &this, pair(first, second), pair(low, high))?;
                    }
                }
            }
        }
        i += 1;
    }
    Ok(Value::None)
}

/// `_gates(self)`
pub static CIRCUITPLOT_GATES: Op = Op::method(
    "CircuitPlot._gates",
    "sympy.physics.quantum.circuitplot.CircuitPlot._gates",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_gates,
)
.borrow_objects();

fn circuitplot_gates(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let circuit = attr::get(c, &this, "circuit")?;
    let mut gates = Vec::new();
    if is_instance(c, &circuit, "Mul")? {
        let reverse = if c.host.exports_containers() {
            Some(global(c, "reversed")?)
        } else {
            None
        };
        let circuit = attr::get(c, &this, "circuit")?;
        let args = attr::get(c, &circuit, "args")?;
        let reversed = if let Some(reverse) = reverse {
            c.host.call_object(&reverse, vec![args])?
        } else {
            let mut args = crate::context::readers::list(c, &args)?;
            args.reverse();
            Value::List(args)
        };
        let iterator = iter::of(c, &reversed)?;
        while let Some(g) = c.host.next_item(&iterator)? {
            if is_instance(c, &g, "Gate")? {
                gates.push(g);
            }
        }
    } else if is_instance(c, &attr::get(c, &this, "circuit")?, "Gate")? {
        gates.push(attr::get(c, &this, "circuit")?);
    }
    Ok(Value::Shared(list::new(gates).object()))
}

/// `_plot_gates(self)`
pub static CIRCUITPLOT_PLOT_GATES: Op = Op::method(
    "CircuitPlot._plot_gates",
    "sympy.physics.quantum.circuitplot.CircuitPlot._plot_gates",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_plot_gates,
)
.borrow_objects();

fn circuitplot_plot_gates(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let gates = attr::call(c, &this, "_gates", vec![])?;
    let iterator = iter::of(c, &gates)?;
    let mut i = 0;
    while let Some(gate) = c.host.next_item(&iterator)? {
        attr::call(c, &gate, "plot_gate", vec![this.clone(), Value::int(i)])?;
        i += 1;
    }
    Ok(Value::None)
}

/// `_measurements(self)`
pub static CIRCUITPLOT_MEASUREMENTS: Op = Op::method(
    "CircuitPlot._measurements",
    "sympy.physics.quantum.circuitplot.CircuitPlot._measurements",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_measurements,
)
.borrow_objects();

fn circuitplot_measurements(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let gates = attr::call(c, &a.value(0), "_gates", vec![])?;
    let iterator = iter::of(c, &gates)?;
    let mut i = 0;
    while let Some(gate) = c.host.next_item(&iterator)? {
        let measured = match c.host.optional_attribute(&gate, "measurement")? {
            Some(value) => c.truthy(&value)?,
            None => false,
        };
        if measured {
            let targets = attr::get(c, &gate, "targets")?;
            let targets = iter::of(c, &targets)?;
            while let Some(target) = c.host.next_item(&targets)? {
                if !slot::contains(c, &result, &target)?
                    || c.host
                        .compare(">", &slot::get_item(c, &result, &target)?, &Value::int(i))?
                {
                    slot::set_item(c, &result, target, Value::int(i))?;
                }
            }
        }
        i += 1;
    }
    Ok(result)
}

/// `_finish(self)`
pub static CIRCUITPLOT_FINISH: Op = Op::method(
    "CircuitPlot._finish",
    "sympy.physics.quantum.circuitplot.CircuitPlot._finish",
    "CircuitPlot",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuitplot_finish,
)
.borrow_objects();

fn circuitplot_finish(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let figure = attr::get(c, &a.value(0), "_figure")?;
    let objects = attr::call(c, &figure, "findobj", vec![])?;
    let objects = iter::of(c, &objects)?;
    while let Some(object) = c.host.next_item(&objects)? {
        attr::call(c, &object, "set_clip_on", vec![Value::Bool(false)])?;
    }
    Ok(Value::None)
}

/// `control_line(self, gate_idx, min_wire, max_wire)`
pub static CIRCUITPLOT_CONTROL_LINE: Op = Op::method(
    "CircuitPlot.control_line",
    "sympy.physics.quantum.circuitplot.CircuitPlot.control_line",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("min_wire", Ty::Any),
        pos("max_wire", Ty::Any),
    ],
    Ty::Any,
    circuitplot_control_line,
)
.borrow_objects();

fn circuitplot_control_line(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let first_x = grid_item(c, &this, "_gate_grid", a.value(1))?;
    let second_x = grid_item(c, &this, "_gate_grid", a.value(1))?;
    let low = grid_item(c, &this, "_wire_grid", a.value(2))?;
    let high = grid_item(c, &this, "_wire_grid", a.value(3))?;
    line(c, &this, pair(first_x, second_x), pair(low, high))?;
    Ok(Value::None)
}

/// `control_point(self, gate_idx, wire_idx)`
pub static CIRCUITPLOT_CONTROL_POINT: Op = Op::method(
    "CircuitPlot.control_point",
    "sympy.physics.quantum.circuitplot.CircuitPlot.control_point",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("wire_idx", Ty::Any),
    ],
    Ty::Any,
    circuitplot_control_point,
)
.borrow_objects();

fn circuitplot_control_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (x, y) = coordinates(c, &this, a.value(1), a.value(2))?;
    let radius = attr::get(c, &this, "control_radius")?;
    let constructor = global(c, "Circle")?;
    let radius = binary(c, Arith::Mul, &radius, &attr::get(c, &this, "scale")?)?;
    circle(c, &this, constructor, (x, y), radius, "k", true)?;
    Ok(Value::None)
}

/// `not_point(self, gate_idx, wire_idx)`
pub static CIRCUITPLOT_NOT_POINT: Op = Op::method(
    "CircuitPlot.not_point",
    "sympy.physics.quantum.circuitplot.CircuitPlot.not_point",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("wire_idx", Ty::Any),
    ],
    Ty::Any,
    circuitplot_not_point,
)
.borrow_objects();

fn circuitplot_not_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (x, y) = coordinates(c, &this, a.value(1), a.value(2))?;
    let radius = attr::get(c, &this, "not_radius")?;
    let constructor = global(c, "Circle")?;
    circle(
        c,
        &this,
        constructor,
        (x.clone(), y.clone()),
        radius.clone(),
        "w",
        false,
    )?;
    let constructor = global(c, "Line2D")?;
    let low = binary(c, Arith::Sub, &y, &radius)?;
    let high = binary(c, Arith::Add, &y, &radius)?;
    let line = make_line(c, &this, constructor, pair(x.clone(), x), pair(low, high))?;
    attr::call(c, &attr::get(c, &this, "_axes")?, "add_line", vec![line])?;
    Ok(Value::None)
}

/// `one_qubit_box(self, t, gate_idx, wire_idx)`
pub static CIRCUITPLOT_ONE_QUBIT_BOX: Op = Op::method(
    "CircuitPlot.one_qubit_box",
    "sympy.physics.quantum.circuitplot.CircuitPlot.one_qubit_box",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("t", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("wire_idx", Ty::Any),
    ],
    Ty::Any,
    circuitplot_one_qubit_box,
)
.borrow_objects();

fn circuitplot_one_qubit_box(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (x, y) = coordinates(c, &this, a.value(2), a.value(3))?;
    let text_function = attr::get(c, &attr::get(c, &this, "_axes")?, "text")?;
    let bbox = Value::Dict(vec![
        (Value::str("ec"), Value::str("k")),
        (Value::str("fc"), Value::str("w")),
        (Value::str("fill"), Value::Bool(true)),
        (Value::str("lw"), attr::get(c, &this, "linewidth")?),
    ]);
    c.host.call_kw(
        &text_function,
        vec![x, y, a.value(1)],
        vec![
            ("color".into(), Value::str("k")),
            ("ha".into(), Value::str("center")),
            ("va".into(), Value::str("center")),
            ("bbox".into(), bbox),
            ("size".into(), attr::get(c, &this, "fontsize")?),
        ],
    )?;
    Ok(Value::None)
}

/// `swap_point(self, gate_idx, wire_idx)`
pub static CIRCUITPLOT_SWAP_POINT: Op = Op::method(
    "CircuitPlot.swap_point",
    "sympy.physics.quantum.circuitplot.CircuitPlot.swap_point",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("wire_idx", Ty::Any),
    ],
    Ty::Any,
    circuitplot_swap_point,
)
.borrow_objects();

fn circuitplot_swap_point(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (x, y) = coordinates(c, &this, a.value(1), a.value(2))?;
    let d = attr::get(c, &this, "swap_delta")?;
    let constructor = global(c, "Line2D")?;
    let xdata = pair(
        binary(c, Arith::Sub, &x, &d)?,
        binary(c, Arith::Add, &x, &d)?,
    );
    let low = binary(c, Arith::Sub, &y, &d)?;
    let high = binary(c, Arith::Add, &y, &d)?;
    let first = make_line(c, &this, constructor, xdata, pair(low, high))?;
    let constructor = global(c, "Line2D")?;
    let xdata = pair(
        binary(c, Arith::Sub, &x, &d)?,
        binary(c, Arith::Add, &x, &d)?,
    );
    let high = binary(c, Arith::Add, &y, &d)?;
    let low = binary(c, Arith::Sub, &y, &d)?;
    let second = make_line(c, &this, constructor, xdata, pair(high, low))?;
    attr::call(c, &attr::get(c, &this, "_axes")?, "add_line", vec![first])?;
    attr::call(c, &attr::get(c, &this, "_axes")?, "add_line", vec![second])?;
    Ok(Value::None)
}

/// `two_qubit_box(self, t, gate_idx, wire_idx)`
pub static CIRCUITPLOT_TWO_QUBIT_BOX: Op = Op::method(
    "CircuitPlot.two_qubit_box",
    "sympy.physics.quantum.circuitplot.CircuitPlot.two_qubit_box",
    "CircuitPlot",
    &[
        pos("self", Ty::Any),
        pos("t", Ty::Any),
        pos("gate_idx", Ty::Any),
        pos("wire_idx", Ty::Any),
    ],
    Ty::Any,
    circuitplot_two_qubit_box,
)
.borrow_objects();

fn circuitplot_two_qubit_box(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for name in ["_gate_grid", "_wire_grid"] {
        let value = attr::get(c, &a.value(0), name)?;
        c.host.print_line(&c.host.to_str(&value)?)?;
    }
    Ok(Value::None)
}

/// `update(self, kwargs)`
pub static CIRCUITPLOT_UPDATE: Op = Op::method(
    "CircuitPlot.update",
    "sympy.physics.quantum.circuitplot.CircuitPlot.update",
    "CircuitPlot",
    &[pos("self", Ty::Any), pos("kwargs", Ty::Any)],
    Ty::Any,
    circuitplot_update,
)
.borrow_objects();

fn circuitplot_update(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let fields = if !c.host.exports_containers()
        && let Some(state) = crate::object::instance::of(&this)
    {
        Value::Shared(crate::object::instance::dict(&state)?.object())
    } else {
        attr::get(c, &this, "__dict__")?
    };
    attr::call(c, &fields, "update", vec![a.value(1)])?;
    Ok(Value::None)
}

crate::register_ops! {
    CIRCUITPLOT_DUNDER_INIT,
    CIRCUITPLOT_CREATE_GRID,
    CIRCUITPLOT_CREATE_FIGURE,
    CIRCUITPLOT_PLOT_WIRES,
    CIRCUITPLOT_PLOT_MEASURED_WIRES,
    CIRCUITPLOT_GATES,
    CIRCUITPLOT_PLOT_GATES,
    CIRCUITPLOT_MEASUREMENTS,
    CIRCUITPLOT_FINISH,
    CIRCUITPLOT_CONTROL_LINE,
    CIRCUITPLOT_CONTROL_POINT,
    CIRCUITPLOT_NOT_POINT,
    CIRCUITPLOT_ONE_QUBIT_BOX,
    CIRCUITPLOT_SWAP_POINT,
    CIRCUITPLOT_TWO_QUBIT_BOX,
    CIRCUITPLOT_UPDATE,
    RENDER_LABEL,
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.quantum.circuitplot.CircuitPlot",
    name: "CircuitPlot",
    module: "sympy.physics.quantum.circuitplot",
    properties: &[],
    methods: &[
        &CIRCUITPLOT_DUNDER_INIT,
        &CIRCUITPLOT_CREATE_GRID,
        &CIRCUITPLOT_CREATE_FIGURE,
        &CIRCUITPLOT_PLOT_WIRES,
        &CIRCUITPLOT_PLOT_MEASURED_WIRES,
        &CIRCUITPLOT_GATES,
        &CIRCUITPLOT_PLOT_GATES,
        &CIRCUITPLOT_MEASUREMENTS,
        &CIRCUITPLOT_FINISH,
        &CIRCUITPLOT_CONTROL_LINE,
        &CIRCUITPLOT_CONTROL_POINT,
        &CIRCUITPLOT_NOT_POINT,
        &CIRCUITPLOT_ONE_QUBIT_BOX,
        &CIRCUITPLOT_SWAP_POINT,
        &CIRCUITPLOT_TWO_QUBIT_BOX,
        &CIRCUITPLOT_UPDATE,
    ],
};
crate::register_classes! { CLASS, }
static DEFAULTS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("scale", || Value::Float(1.0)),
        ("fontsize", || Value::Float(20.0)),
        ("linewidth", || Value::Float(1.0)),
        ("control_radius", || Value::Float(0.05)),
        ("not_radius", || Value::Float(0.15)),
        ("swap_delta", || Value::Float(0.05)),
        ("labels", || Value::Shared(list::new(vec![]).object())),
        ("inits", || {
            Value::Shared(dict::new(dict::Flavor::Dict).object())
        }),
        ("label_buffer", || Value::Float(0.5)),
    ],
};
crate::register_class_attrs! { DEFAULTS, }

fn global(c: &Ctx<'_>, name: &str) -> Result<Value> {
    if c.host.exports_containers() {
        // Source global lookup, without module __getattr__ or late rebinding
        // after argument callbacks. Imported plotting objects remain opaque.
        for module in [CLASS.module, "builtins"] {
            let namespace = c.host.module_value(module, "__dict__", Value::None)?;
            let key = Value::str(name);
            if slot::contains(c, &namespace, &key)? {
                return slot::get_item(c, &namespace, &key);
            }
        }
    } else if matches!(name, "np" | "matplotlib") {
        return Ok(Value::None);
    }
    Err(Error::Name(format!("name '{name}' is not defined")).into())
}
fn pair(a: Value, b: Value) -> Value {
    Value::Tuple(vec![a, b])
}
fn grid_item(c: &Ctx<'_>, this: &Value, name: &str, index: Value) -> Result<Value> {
    slot::get_item(c, &attr::get(c, this, name)?, &index)
}
fn coordinates(c: &Ctx<'_>, this: &Value, gate: Value, wire: Value) -> Result<(Value, Value)> {
    Ok((
        grid_item(c, this, "_gate_grid", gate)?,
        grid_item(c, this, "_wire_grid", wire)?,
    ))
}
fn line(c: &Ctx<'_>, this: &Value, x: Value, y: Value) -> Result<()> {
    let constructor = global(c, "Line2D")?;
    let line = make_line(c, this, constructor, x, y)?;
    attr::call(c, &attr::get(c, this, "_axes")?, "add_line", vec![line])?;
    Ok(())
}
fn make_line(c: &Ctx<'_>, this: &Value, constructor: Value, x: Value, y: Value) -> Result<Value> {
    let kwargs = vec![
        ("color".into(), Value::str("k")),
        ("lw".into(), attr::get(c, this, "linewidth")?),
    ];
    c.host.call_kw(&constructor, vec![x, y], kwargs)
}
fn circle(
    c: &Ctx<'_>,
    this: &Value,
    constructor: Value,
    coordinates: (Value, Value),
    radius: Value,
    color: &str,
    fill: bool,
) -> Result<()> {
    let kwargs = vec![
        ("ec".into(), Value::str("k")),
        ("fc".into(), Value::str(color)),
        ("fill".into(), Value::Bool(fill)),
        ("lw".into(), attr::get(c, this, "linewidth")?),
    ];
    let circle = c.host.call_kw(
        &constructor,
        vec![pair(coordinates.0, coordinates.1), radius],
        kwargs,
    )?;
    attr::call(c, &attr::get(c, this, "_axes")?, "add_patch", vec![circle])?;
    Ok(())
}
fn extreme(c: &Ctx<'_>, values: &Value, minimum: bool) -> Result<Value> {
    let name = if minimum { "min" } else { "max" };
    if c.host.exports_containers() {
        return c.host.call_object(&global(c, name)?, vec![values.clone()]);
    }
    let iterator = iter::of(c, values)?;
    let mut best = c
        .host
        .next_item(&iterator)?
        .ok_or_else(|| Error::InvalidArgument(format!("{name}() iterable argument is empty")))?;
    while let Some(value) = c.host.next_item(&iterator)? {
        if c.host
            .compare(if minimum { "<" } else { ">" }, &value, &best)?
        {
            best = value;
        }
    }
    Ok(best)
}

fn is_instance(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    if c.host.exports_containers() {
        return c.host.instance_of(value, &global(c, name)?);
    }
    let Value::Expr(e) = value else {
        return Ok(false);
    };
    use bela_physics::quantum::QRole;
    use bela_physics::quantum::registry;
    Ok(match name {
        "Mul" => matches!(e.node(), bela_core::Node::Mul(_)),
        "Gate" => registry::is(e, QRole::Gate),
        "CGate" => registry::is(e, QRole::CGate),
        "CGateS" => registry::is(e, QRole::CGateS),
        _ => false,
    })
}
fn render_label_impl(c: &Ctx<'_>, label: &Value, inits: &Value) -> Result<Value> {
    let inits = crate::object::copy::adopt_snapshot(c, inits.clone())?;
    let init = attr::call(c, &inits, "get", vec![label.clone()])?;
    let present = c.truthy(&init)?;
    if c.host.exports_containers() {
        let (template, args) = if present {
            (
                "$\\left|%s\\right\\rangle=\\left|%s\\right\\rangle$",
                Value::Tuple(vec![label.clone(), init]),
            )
        } else {
            ("$\\left|%s\\right\\rangle$", label.clone())
        };
        return attr::call(c, &Value::str(template), "__mod__", vec![args]);
    }
    let text = if present {
        format!(
            "$\\left|{}\\right\\rangle=\\left|{}\\right\\rangle$",
            c.host.to_str(label)?,
            c.host.to_str(&init)?
        )
    } else {
        let label = match label {
            Value::Tuple(items) if items.is_empty() => {
                return Err(Error::Type("not enough arguments for format string".into()).into());
            }
            Value::Tuple(items) if items.len() > 1 => {
                return Err(Error::Type(
                    "not all arguments converted during string formatting".into(),
                )
                .into());
            }
            Value::Tuple(items) => &items[0],
            label => label,
        };
        format!("$\\left|{}\\right\\rangle$", c.host.to_str(label)?)
    };
    Ok(Value::str(&text))
}

/// `render_label(label, inits={})`
pub static RENDER_LABEL: Op = Op::function(
    "render_label",
    "sympy.physics.quantum.circuitplot.render_label",
    &[pos("label", Ty::Any), opt("inits", Ty::Any, Lit::EmptyDict)],
    Ty::Any,
    render_label,
)
.borrow_objects();

fn render_label(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    render_label_impl(c, &a.value(0), &a.value(1))
}
