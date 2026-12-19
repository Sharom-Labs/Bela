//! Shared Xy-pic drawing policy, portable layout state and live formatters.
use super::categories_context_tier2::{diagram, with_cat};
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, copy, instance, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use std::cell::RefCell;
use bela_categories::OrdMap;
use bela_categories::grid::Grid;
use bela_categories::grid::ObjGrid;
use bela_categories::xypic::ArrowString;
use bela_categories::xypic::Latex;
use bela_categories::xypic::Settings;
use bela_core::{Error, Expr};

pub static XYPICDIAGRAMDRAWER_DRAW: Op = Op::method(
    "XypicDiagramDrawer.draw",
    "sympy.categories.diagram_drawing.XypicDiagramDrawer.draw",
    "XypicDiagramDrawer",
    &[
        pos("self", Ty::Any),
        pos("diagram", Ty::Any),
        pos("grid", Ty::Any),
        opt("masked", Ty::Any, Lit::None),
        opt("diagram_format", Ty::Any, Lit::Str("")),
    ],
    Ty::Any,
    draw,
)
.borrow_objects();
pub static XYPIC_DRAW_DIAGRAM: Op = Op::function(
    "xypic_draw_diagram",
    "sympy.categories.diagram_drawing.xypic_draw_diagram",
    &[
        pos("diagram", Ty::Any),
        opt("masked", Ty::Any, Lit::None),
        opt("diagram_format", Ty::Any, Lit::Str("")),
        opt("groups", Ty::Any, Lit::None),
        varkw("hints"),
    ],
    Ty::Any,
    draw_diagram,
)
.borrow_objects();

fn integer(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    c.host
        .index_integer(value)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn mapping(c: &Ctx<'_>, value: Value) -> Result<Value> {
    copy::adopt_snapshot(c, value)
}
fn pairs(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    let mapping = mapping(c, value.clone())?;
    let items = attr::call(c, &mapping, "items", vec![])?;
    iter::items(c, &items)?
        .iter()
        .map(|item| {
            let pair = super::fact_kb9::unpack(c, item, 2)?;
            Ok((pair[0].clone(), pair[1].clone()))
        })
        .collect()
}
fn read_grid(c: &Ctx<'_>, value: &Value) -> Result<(ObjGrid, OrdMap<Expr, Expr>)> {
    let width = integer(c, &attr::get(c, value, "width")?)?;
    let height = integer(c, &attr::get(c, value, "height")?)?;
    if width < 0 || height < 0 {
        return Err(Error::InvalidArgument("negative grid dimensions".into()).into());
    }
    let mut grid = Grid::new(width as usize, height as usize);
    for row in 0..height {
        for col in 0..width {
            let cell = slot::get_item(
                c,
                value,
                &Value::Tuple(vec![Value::int(row), Value::int(col)]),
            )?;
            let cell = if c.host.same_object(&cell, &Value::None) {
                None
            } else {
                Some(c.convert(&cell)?)
            };
            grid.set(row, col, cell)?;
        }
    }
    let mut morphisms = OrdMap::new();
    for (key, value) in pairs(c, &attr::get(c, value, "morphisms")?)? {
        morphisms.insert(c.convert(&key)?, c.convert(&value)?);
    }
    Ok((grid, morphisms))
}

struct Printer<'a, 'c> {
    c: &'a Ctx<'c>,
    error: &'a RefCell<Option<crate::error::NativeError>>,
}
impl Printer<'_, '_> {
    fn print(&self, node: Expr) -> bela_core::Result<String> {
        let result = if self.c.host.exports_containers() {
            // A runtime printer binding can carry user printing hooks. C uses
            // the same core printer directly, without a runtime import.
            self.c
                .host
                .call_function(
                    "sympy_bela.printing.latex",
                    "latex",
                    vec![Value::Expr(node)],
                    vec![],
                )
                .and_then(|value| self.c.host.to_str(&value))
        } else {
            let mut printer = bela_printing::latex::LatexPrinter::new(Default::default());
            Ok(printer.doprint(&node))
        };
        result.map_err(|error| {
            *self.error.borrow_mut() = Some(error);
            Error::InvalidArgument("latex failed".into())
        })
    }
}
impl Latex for Printer<'_, '_> {
    fn object(&self, node: &Expr) -> bela_core::Result<String> {
        self.print(node.clone())
    }
    fn name(&self, name: &str) -> bela_core::Result<String> {
        self.print(self.c.core.symbol(name))
    }
}
fn arrow_object(c: &Ctx<'_>, arrow: &ArrowString) -> Result<Value> {
    let amount = arrow
        .curving_amount
        .map(Value::int)
        .unwrap_or_else(|| Value::str(""));
    let object = c.host.call_function(
        "sympy_bela.categories.diagram_drawing",
        "ArrowStringDescription",
        vec![
            Value::str(&arrow.unit),
            Value::str(&arrow.curving),
            amount,
            Value::str(&arrow.looping_start),
            Value::str(&arrow.looping_end),
            Value::str(&arrow.horizontal_direction),
            Value::str(&arrow.vertical_direction),
            Value::str(&arrow.label_position),
            Value::str(&arrow.label),
        ],
        vec![],
    )?;
    attr::set(
        c,
        &object,
        "label_displacement",
        Value::str(&arrow.label_displacement),
    )?;
    attr::set(c, &object, "arrow_style", Value::str(&arrow.arrow_style))?;
    attr::set(
        c,
        &object,
        "forced_label_position",
        Value::Bool(arrow.forced_label_position),
    )?;
    Ok(object)
}
fn read_arrow(c: &Ctx<'_>, object: &Value) -> Result<ArrowString> {
    super::slim_lv1_categories::read_arrow(c, |name| attr::get(c, object, name), &|v| {
        super::slim_lv1_categories::numeric_arrow_amount(c, v)
    })
}
fn render(
    c: &Ctx<'_>,
    drawer: &Value,
    objects: &Expr,
    grid: &ObjGrid,
    morphisms: &OrdMap<Expr, Expr>,
    masked: &Value,
    format: &Value,
) -> Result<Value> {
    let masked = if c.host.truthy(masked)? {
        iter::items(c, masked)?
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![]
    };
    let objects = c.core.set_elements(objects)?;
    let format = c.host.to_str(format)?;
    let error = RefCell::new(None);
    let settings = || -> bela_core::Result<Settings> {
        (|| -> Result<Settings> {
            Ok(Settings {
                unit: c.host.to_str(&attr::get(c, drawer, "unit")?)?,
                default_curving_amount: integer(
                    c,
                    &attr::get(c, drawer, "default_curving_amount")?,
                )?,
                default_curving_step: integer(c, &attr::get(c, drawer, "default_curving_step")?)?,
            })
        })()
        .map_err(|failure| {
            *error.borrow_mut() = Some(failure);
            Error::InvalidArgument("drawer settings failed".into())
        })
    };
    let printer = Printer { c, error: &error };
    let mut formatter = |arrow: &mut ArrowString, props: &Expr| -> bela_core::Result<()> {
        let result = (|| -> Result<()> {
            let object = arrow_object(c, arrow)?;
            if c.host
                .truthy(&attr::get(c, drawer, "default_arrow_formatter")?)?
            {
                let default = attr::get(c, drawer, "default_arrow_formatter")?;
                c.host.call(&default, vec![object.clone()])?;
            }
            for prop in c.core.set_elements(props)? {
                let name = attr::get(c, &Value::Expr(prop), "name")?;
                let formatters = mapping(c, attr::get(c, drawer, "arrow_formatters")?)?;
                if slot::contains(c, &formatters, &name)? {
                    let formatters = mapping(c, attr::get(c, drawer, "arrow_formatters")?)?;
                    let callback = slot::get_item(c, &formatters, &name)?;
                    c.host.call(&callback, vec![object.clone()])?;
                }
            }
            *arrow = read_arrow(c, &object)?;
            Ok(())
        })();
        result.map_err(|failure| {
            *error.borrow_mut() = Some(failure);
            Error::InvalidArgument("arrow formatter failed".into())
        })
    };
    let result = with_cat(c.core, |cat| {
        cat.xypic_draw_live(
            &settings,
            &objects,
            grid,
            morphisms,
            &masked,
            &format,
            &printer,
            &mut formatter,
        )
    });
    if let Some(error) = error.into_inner() {
        return Err(error);
    }
    Ok(Value::str(&result?))
}
fn draw(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let diagram = diagram(c, &a.value(1))?;
    let (grid, morphisms) = read_grid(c, &a.value(2))?;
    render(
        c,
        &a.value(0),
        &diagram.objects,
        &grid,
        &morphisms,
        &a.value(3),
        &a.value(4),
    )
}
fn draw_diagram(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Resolve live constructors, as the source convenience function does.
    let grid = c.host.call_function(
        "sympy_bela.categories.diagram_drawing",
        "DiagramGrid",
        vec![a.value(0), a.value(3)],
        a.varkw.clone(),
    )?;
    let drawer = c.host.call_function(
        "sympy_bela.categories.diagram_drawing",
        "XypicDiagramDrawer",
        vec![],
        vec![],
    )?;
    attr::call(
        c,
        &drawer,
        "draw",
        vec![a.value(0), grid, a.value(1), a.value(2)],
    )
}

// Portable class codecs: Python retains its existing runtime classes; C gets
// ordinary owned native instances with the same mutable attribute protocol.
macro_rules! drawing_class {
    ($spec:ident, $shape:ident, $name:literal, $methods:expr) => {
        pub static $spec: ClassSpec = ClassSpec {
            key: concat!("sympy.categories.diagram_drawing.", $name),
            name: $name,
            module: "sympy.categories.diagram_drawing",
            properties: &[],
            methods: $methods,
        };
        static $shape: Shape = Shape {
            class: &$spec,
            mro: &[],
            layout: Layout::Dict,
        };
    };
}
drawing_class!(
    DRAWER,
    DRAWER_SHAPE,
    "XypicDiagramDrawer",
    &[&DRAWER_NEW, &XYPICDIAGRAMDRAWER_DRAW]
);
drawing_class!(ARROW, ARROW_SHAPE, "ArrowStringDescription", &[&ARROW_NEW]);
drawing_class!(GRID, GRID_SHAPE, "DiagramGrid", &[&GRID_NEW, &GRID_GETITEM]);
fn new_object(spec: &'static ClassSpec) -> Value {
    Value::Shared(instance::new(spec, spec.identity()).object())
}
pub static DRAWER_NEW: Op = Op::method(
    "_NativeXypicDrawer.__new__",
    "sympy_bela._probes.xypic_drawer_new",
    "_NativeXypicDrawer",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, _a| {
        let object = new_object(&DRAWER);
        for (name, value) in [
            ("unit", Value::str("mm")),
            ("default_curving_amount", Value::int(3)),
            ("default_curving_step", Value::int(4)),
            ("arrow_formatters", mapping(c, Value::Dict(vec![]))?),
            ("default_arrow_formatter", Value::None),
        ] {
            attr::set(c, &object, name, value)?;
        }
        Ok(object)
    },
)
.staticmethod();
pub static ARROW_NEW: Op = Op::method(
    "_NativeArrowString.__new__",
    "sympy_bela._probes.xypic_arrow_new",
    "_NativeArrowString",
    &[
        pos("cls", Ty::Any),
        pos("unit", Ty::Any),
        pos("curving", Ty::Any),
        pos("curving_amount", Ty::Any),
        pos("looping_start", Ty::Any),
        pos("looping_end", Ty::Any),
        pos("horizontal_direction", Ty::Any),
        pos("vertical_direction", Ty::Any),
        pos("label_position", Ty::Any),
        pos("label", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let object = new_object(&ARROW);
        for (index, name) in [
            "unit",
            "curving",
            "curving_amount",
            "looping_start",
            "looping_end",
            "horizontal_direction",
            "vertical_direction",
            "label_position",
            "label",
        ]
        .iter()
        .enumerate()
        {
            attr::set(c, &object, name, a.value(index + 1))?;
        }
        attr::set(c, &object, "label_displacement", Value::str(""))?;
        attr::set(c, &object, "arrow_style", Value::str(""))?;
        attr::set(c, &object, "forced_label_position", Value::Bool(false))?;
        Ok(object)
    },
)
.staticmethod();
pub static GRID_NEW: Op = Op::method(
    "_NativeDiagramGrid.__new__",
    "sympy_bela._probes.xypic_grid_new",
    "_NativeDiagramGrid",
    &[
        pos("cls", Ty::Any),
        pos("diagram", Ty::Any),
        opt("groups", Ty::Any, Lit::None),
        varkw("hints"),
    ],
    Ty::Any,
    |c, a| {
        let field = |name: &str| a.varkw.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone());
        let grid = super::slim_lv1_categories::layout(c, &a.value(1), Some(&a.value(2)),
            (field("layout"), field("transpose")), &|v| super::slim_lv1_categories::hint_fields(c, v))?;
        let object = new_object(&GRID);
        attr::set(c, &object, "width", Value::int(grid.grid.width() as i64))?;
        attr::set(c, &object, "height", Value::int(grid.grid.height() as i64))?;
        let rows = grid
            .grid
            .rows()
            .iter()
            .map(|row| {
                Value::Tuple(
                    row.iter()
                        .map(|cell| cell.clone().map(Value::Expr).unwrap_or(Value::None))
                        .collect(),
                )
            })
            .collect();
        attr::set(c, &object, "_cells", mapping(c, Value::Tuple(rows))?)?;
        attr::set(
            c,
            &object,
            "morphisms",
            mapping(
                c,
                Value::Dict(
                    grid.morphisms
                        .into_items()
                        .into_iter()
                        .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                        .collect(),
                ),
            )?,
        )?;
        Ok(object)
    },
)
.staticmethod();
pub static GRID_GETITEM: Op = Op::method(
    "_NativeDiagramGrid.__getitem__",
    "sympy_bela._probes.xypic_grid_getitem",
    "_NativeDiagramGrid",
    &[pos("self", Ty::Any), pos("ij", Ty::Any)],
    Ty::Any,
    |c, a| {
        let point = super::fact_kb9::unpack(c, &a.value(1), 2)?;
        let rows = attr::get(c, &a.value(0), "_cells")?;
        let row = slot::get_item(c, &rows, &point[0])?;
        slot::get_item(c, &row, &point[1])
    },
);

crate::register_ops! { XYPICDIAGRAMDRAWER_DRAW, XYPIC_DRAW_DIAGRAM, DRAWER_NEW, ARROW_NEW, GRID_NEW, GRID_GETITEM, }
crate::register_classes! { DRAWER, ARROW, GRID, }
crate::register_shapes! { DRAWER_SHAPE, ARROW_SHAPE, GRID_SHAPE, }
