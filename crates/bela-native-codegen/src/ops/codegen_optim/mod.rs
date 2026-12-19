//! `sympy.codegen.rewriting.Optimization` and `ReplaceOptim` on the generic
//! object model: plain dict-layout classes whose constructor chains to its
//! base with `super().__init__(**kwargs)` (`object::base`, the live-binding
//! helper of contract A6.1). Each kernel follows SymPy's source call site
//! by call site.
use crate::object::attr;
use crate::object::base::{self, Base};
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Lit, Ty, opt, pos, varargs, varkw};
use crate::{Op, Value};

crate::register_ops! {
    OPTIMIZATION_INIT, OPTIMIZATION_CHEAPEST, REPLACE_OPTIM_INIT, REPLACE_OPTIM_CALL,
}
crate::register_classes! { OPTIMIZATION, REPLACE_OPTIM, }
crate::register_shapes! { REPLACE_OPTIM_SHAPE, }

pub static OPTIMIZATION: ClassSpec = ClassSpec {
    key: "sympy.codegen.rewriting.Optimization",
    name: "Optimization",
    module: "sympy.codegen.rewriting",
    properties: &[],
    methods: &[&OPTIMIZATION_INIT, &OPTIMIZATION_CHEAPEST],
};

pub static REPLACE_OPTIM: ClassSpec = ClassSpec {
    key: "sympy.codegen.rewriting.ReplaceOptim",
    name: "ReplaceOptim",
    module: "sympy.codegen.rewriting",
    properties: &[],
    methods: &[&REPLACE_OPTIM_INIT, &REPLACE_OPTIM_CALL],
};

static REPLACE_OPTIM_SHAPE: Shape = Shape {
    class: &REPLACE_OPTIM,
    mro: &[&OPTIMIZATION],
    layout: Layout::Dict,
};

/// `Optimization.__init__(self, cost_function=None, priority=1)`.
pub static OPTIMIZATION_INIT: Op = Op::method(
    "Optimization.__init__",
    "sympy.codegen.rewriting.Optimization.__init__",
    "Optimization",
    &[
        pos("self", Ty::Any),
        opt("cost_function", Ty::Any, Lit::None),
        opt("priority", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        attr::set(c, &this, "cost_function", a.value(1))?;
        attr::set(c, &this, "priority", a.value(2))?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// `Optimization.cheapest(self, *args)`: `min(args, key=self.cost_function)`.
pub static OPTIMIZATION_CHEAPEST: Op = Op::method(
    "Optimization.cheapest",
    "sympy.codegen.rewriting.Optimization.cheapest",
    "Optimization",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let key = attr::get(c, &a.value(0), "cost_function")?;
        c.host.call_function(
            "builtins",
            "min",
            vec![Value::Tuple(a.varargs.clone())],
            vec![("key".into(), key)],
        )
    },
)
.borrow_objects();

/// `ReplaceOptim.__init__(self, query, value, **kwargs)`.
pub static REPLACE_OPTIM_INIT: Op = Op::method(
    "ReplaceOptim.__init__",
    "sympy.codegen.rewriting.ReplaceOptim.__init__",
    "ReplaceOptim",
    &[
        pos("self", Ty::Any),
        pos("query", Ty::Any),
        pos("value", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        // `super().__init__(**kwargs)`
        base::call_super(
            c,
            &this,
            Base::Native(&REPLACE_OPTIM),
            "__init__",
            vec![],
            a.varkw.clone(),
        )?;
        attr::set(c, &this, "query", a.value(1))?;
        attr::set(c, &this, "value", a.value(2))?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// `ReplaceOptim.__call__(self, expr)`: `expr.replace(self.query, self.value)`.
pub static REPLACE_OPTIM_CALL: Op = Op::method(
    "ReplaceOptim.__call__",
    "sympy.codegen.rewriting.ReplaceOptim.__call__",
    "ReplaceOptim",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let query = attr::get(c, &this, "query")?;
        let value = attr::get(c, &this, "value")?;
        attr::call(c, &a.value(1), "replace", vec![query, value])
    },
)
.borrow_objects();
