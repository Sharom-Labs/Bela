//! Traversal order, eager/lazy boundaries and live callbacks, shared by hosts.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Shape},
    iter, slot,
};
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! { PRE_INIT, PRE_ITER, PRE_NEXT, SKIP, WALK_INIT, WALK_ITER, WALK_NEXT, POST, ITERARGS, FREEARGS, BOTTOM_UP, USE, AR3_ADAPTER_POSTORDER_TRAVERSAL, }
crate::register_classes! { PREORDER, WALK, }
crate::register_shapes! { PRE_SHAPE, WALK_SHAPE, }
pub static PREORDER: ClassSpec = ClassSpec {
    key: "sympy.core.traversal.preorder_traversal",
    name: "preorder_traversal",
    module: "sympy.core.traversal",
    properties: &[],
    methods: &[&PRE_INIT, &PRE_ITER, &PRE_NEXT, &SKIP],
};
pub static PRE_SHAPE: Shape = Shape {
    class: &PREORDER,
    mro: &[],
    layout: Layout::Slots {
        names: &["_stack", "_pending", "_has_pending", "_keys", "_skip_flag"],
        dict: false,
    },
};
pub static WALK: ClassSpec = ClassSpec {
    key: "sympy.core.traversal._Walk",
    name: "_Walk",
    module: "sympy.core.traversal",
    properties: &[],
    methods: &[&WALK_INIT, &WALK_ITER, &WALK_NEXT],
};
pub static WALK_SHAPE: Shape = Shape {
    class: &WALK,
    mro: &[],
    layout: Layout::Slots {
        names: &["_stack", "_target"],
        dict: false,
    },
};
/// Project only the standalone iterator's transport, retaining its native
/// cursor/aliases. Public Python iterators keep their original carrier/layout.
pub fn exported_iterator(object: &crate::shared::SharedObject) -> Result<Option<Value>> {
    let value = Value::Shared(object.clone());
    let Some(state) = crate::object::instance::of(&value) else {
        return Ok(None);
    };
    if ![PREORDER.key, WALK.key].contains(&crate::object::instance::spec(&state)?.key) {
        return Ok(None);
    }
    Ok(Some(crate::object::generator::generator(
        vec![value],
        |c, values| {
            let native = Ctx::new(c.core, &crate::NativeHost);
            let state = crate::object::instance::of(&values[0]).expect("native cursor");
            let op = if crate::object::instance::spec(&state)?.key == PREORDER.key {
                &PRE_NEXT
            } else {
                &WALK_NEXT
            };
            let args = crate::bind(
                op,
                vec![values[0].clone()],
                std::iter::empty::<(&str, Value)>(),
            )?;
            match op.run(&native, &args) {
                Err(error) if crate::exception_class(&error) == Some("StopIteration") => Ok(None),
                result => result.map(Some),
            }
        },
    )))
}
macro_rules! method {
    ($id:ident, $name:literal, $owner:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            concat!($owner, ".", $name),
            concat!("sympy_bela._runtime.co2.core.traversal.", $owner, ".", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
macro_rules! function {
    ($id:ident, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy_bela._runtime.co2.core.traversal.", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(
    PRE_INIT,
    "__init__",
    "preorder_traversal",
    &[
        pos("self", Ty::Any),
        pos("node", Ty::Any),
        opt("keys", Ty::Any, Lit::None)
    ],
    |c, a| {
        let this = a.value(0);
        for (field, value) in [
            ("_stack", fresh(vec![a.value(1)])),
            ("_pending", Value::None),
            ("_has_pending", Value::Bool(false)),
            ("_keys", a.value(2)),
            ("_skip_flag", Value::Bool(false)),
        ] {
            attr::set(c, &this, field, value)?;
        }
        Ok(Value::None)
    }
);
method!(
    PRE_ITER,
    "__iter__",
    "preorder_traversal",
    &[pos("self", Ty::Any)],
    |_, a| Ok(a.value(0))
);
method!(
    PRE_NEXT,
    "__next__",
    "preorder_traversal",
    &[pos("self", Ty::Any)],
    pre_next
);
method!(
    SKIP,
    "skip",
    "preorder_traversal",
    &[pos("self", Ty::Any)],
    |c, a| {
        if c.host.exports_containers()
            && c.host
                .optional_attribute(&a.value(0), "_skip_flag")?
                .is_none()
        {
            return attr::call(c, &a.value(0), "skip", vec![]);
        }
        attr::set(c, &a.value(0), "_skip_flag", Value::Bool(true))?;
        Ok(Value::None)
    }
);
method!(
    WALK_INIT,
    "__init__",
    "_Walk",
    &[
        pos("self", Ty::Any),
        pos("e", Ty::Any),
        varargs("target", Ty::Any)
    ],
    |c, a| {
        attr::set(c, &a.value(0), "_stack", fresh(vec![a.value(1)]))?;
        attr::set(c, &a.value(0), "_target", Value::Tuple(a.varargs.clone()))?;
        Ok(Value::None)
    }
);
method!(
    WALK_ITER,
    "__iter__",
    "_Walk",
    &[pos("self", Ty::Any)],
    |_, a| Ok(a.value(0))
);
method!(
    WALK_NEXT,
    "__next__",
    "_Walk",
    &[pos("self", Ty::Any)],
    walk_next
);
function!(
    POST,
    "postorder_traversal",
    &[pos("node", Ty::Any), opt("keys", Ty::Any, Lit::None)],
    |c, a| {
        let mut out = Vec::new();
        postorder(c, &a.value(0), &a.value(1), &mut out)?;
        iter::of(c, &fresh(out))
    }
);
function!(ITERARGS, "iterargs", &[pos("expr", Ty::Any)], |c, a| {
    let mut queue = vec![a.value(0)];
    let mut i = 0;
    while i < queue.len() {
        let kids = args(c, &queue[i])?;
        queue.extend(kids);
        i += 1;
    }
    iter::of(c, &fresh(queue))
});
function!(
    FREEARGS,
    "iterfreeargs",
    &[
        pos("expr", Ty::Any),
        opt("_first", Ty::Any, Lit::Bool(true))
    ],
    |c, a| {
        let first = c.host.strict_bool(&a.value(1), "_first")?;
        if !c.host.exports_containers() && first {
            let nodes = c.core.iterfreeargs(&c.convert(&a.value(0))?)?;
            return iter::of(c, &fresh(nodes.into_iter().map(Value::Expr).collect()));
        }
        let mut out = Vec::new();
        freeargs(c, &a.value(0), first, &mut out)?;
        iter::of(c, &fresh(out))
    }
);
function!(
    BOTTOM_UP,
    "bottom_up",
    &[
        pos("rv", Ty::Any),
        pos("F", Ty::Any),
        opt("atoms", Ty::Any, Lit::Bool(false)),
        opt("nonbasic", Ty::Any, Lit::Bool(false))
    ],
    |c, a| {
        let atoms = c.host.strict_bool(&a.value(2), "atoms")?;
        let nonbasic = c.host.strict_bool(&a.value(3), "nonbasic")?;
        bottom_up(c, &a.value(0), &a.value(1), atoms, nonbasic)
    }
);
function!(
    USE,
    "use",
    &[
        pos("expr", Ty::Any),
        pos("func", Ty::Any),
        opt("level", Ty::Int, Lit::Int(0)),
        opt("args", Ty::Any, Lit::EmptyTuple),
        opt("kwargs", Ty::Any, Lit::EmptyDict)
    ],
    |c, a| {
        let level = a.int(c, 2)?;
        let expression = c.host.sympify(c.core, &a.value(0))?;
        use_at(c, &expression, level, &a.value(1), &a.value(3), &a.value(4))
    }
);
fn fresh(values: Vec<Value>) -> Value {
    Value::Shared(crate::object::list::new(values).object())
}
fn args(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    items(c, &attr::get(c, value, "args")?)
}
pub fn children(c: &Ctx<'_>, node: &Value, keys: &Value) -> Result<Vec<Value>> {
    let basic = c
        .host
        .module_value("sympy.core.basic", "Basic", Value::Class("Basic".into()))?;
    if c.host.instance_of(node, &basic)? {
        let mut arguments = attr::get(c, node, "args")?;
        if !nil(c, &keys) && c.truthy(keys).unwrap_or(true) {
            let default = c.host.same_object(keys, &Value::Bool(true));
            let ordered = crate::ops::find("ordered").expect("ordered table entry");
            let bound = crate::bind(
                ordered,
                vec![
                    arguments,
                    if default { Value::None } else { keys.clone() },
                    Value::Bool(default),
                    Value::Bool(false),
                ],
                std::iter::empty::<(&str, Value)>(),
            )?;
            arguments = ordered.run(c, &bound)?;
        }
        return items(c, &arguments);
    }
    if c.host.iterable(node)? {
        return items(c, node);
    }
    Ok(vec![])
}
fn extend_reversed(c: &Ctx<'_>, stack: &Value, values: Vec<Value>) -> Result<()> {
    attr::call(
        c,
        stack,
        "extend",
        vec![Value::List(values.into_iter().rev().collect())],
    )?;
    Ok(())
}
fn pop(c: &Ctx<'_>, stack: &Value) -> Result<Option<Value>> {
    if slot::len(c, stack)? == 0 {
        return Ok(None);
    }
    Ok(Some(attr::call(c, stack, "pop", vec![])?))
}
fn pre_next(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.exports_containers() && c.host.optional_attribute(&this, "_stack")?.is_none() {
        return attr::call(c, &this, "__next__", vec![]);
    }
    let stack = attr::get(c, &this, "_stack")?;
    preorder_step(&mut NativePreorder { c, this, stack })?
        .ok_or_else(|| Error::StopIteration.into())
}
fn walk_next(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.exports_containers() && c.host.optional_attribute(&a.value(0), "_stack")?.is_none() {
        return attr::call(c, &a.value(0), "__next__", vec![]);
    }
    let stack = attr::get(c, &a.value(0), "_stack")?;
    let target = attr::get(c, &a.value(0), "_target")?;
    walk_step(&mut NativeWalk { c, stack, target })?.ok_or_else(|| Error::StopIteration.into())
}
fn postorder(c: &Ctx<'_>, node: &Value, keys: &Value, out: &mut Vec<Value>) -> Result<()> {
    // A list can contain itself.
    bela_core::recursion::light(|| -> Result<()> {
        for child in children(c, node, keys)? {
            postorder(c, &child, keys, out)?;
        }
        Ok(())
    })??;
    out.push(node.clone());
    Ok(())
}
fn freeargs(c: &Ctx<'_>, expression: &Value, first: bool, out: &mut Vec<Value>) -> Result<()> {
    let mut queue = vec![expression.clone()];
    let mut i = 0;
    while i < queue.len() {
        let mut node = queue[i].clone();
        i += 1;
        out.push(node.clone());
        if first && c.host.optional_attribute(&node, "bound_symbols")?.is_some() {
            let variables = attr::get(c, &node, "canonical_variables")?;
            let void = items(c, &attr::call(c, &variables, "values", vec![])?)?;
            let mut inner = Vec::new();
            freeargs(
                c,
                &attr::call(c, &node, "as_dummy", vec![])?,
                false,
                &mut inner,
            )?;
            for value in &inner {
                if !c.truthy(&attr::call(c, value, "has", void.clone())?)? {
                    out.push(value.clone());
                }
            }
            if let Some(last) = inner.pop() {
                node = last;
            }
        }
        queue.extend(args(c, &node)?);
    }
    Ok(())
}
pub fn bottom_up(
    c: &Ctx<'_>,
    value: &Value,
    function: &Value,
    atoms: bool,
    nonbasic: bool,
) -> Result<Value> {
    let Ok(arguments) = attr::get(c, value, "args") else {
        if nonbasic {
            return match c.host.call_object(function, vec![value.clone()]) {
                Err(error) if c.host.is_type_error(&error) => Ok(value.clone()),
                result => result,
            };
        }
        return Ok(value.clone());
    };
    if nil(c, &arguments) {
        return Ok(value.clone());
    }
    if c.truthy(&arguments)? {
        let iterator = iter::of(c, &arguments)?;
        let mut new = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            new.push(bottom_up(c, &value, function, atoms, nonbasic)?);
        }
        let new = Value::Tuple(new);
        let value = if !c.host.eq(&new, &arguments)? {
            c.host
                .call_object(&attr::get(c, value, "func")?, items(c, &new)?)?
        } else {
            value.clone()
        };
        return c.host.call_object(function, vec![value]);
    }
    if atoms {
        return c.host.call_object(function, vec![value.clone()]);
    }
    Ok(value.clone())
}
fn call_star(
    c: &Ctx<'_>,
    function: &Value,
    expression: &Value,
    star: &Value,
    keywords: &Value,
) -> Result<Value> {
    let iterator = iter::of(c, star).map_err(|_| {
        Error::Type(format!(
            "Value after * must be an iterable, not {}",
            c.host.type_name(star)
        ))
    })?;
    let mut args = vec![expression.clone()];
    while let Some(value) = c.host.next_object(&iterator)? {
        args.push(value);
    }
    let dict = c
        .host
        .module_value("builtins", "dict", Value::Class("dict".into()))?;
    let mapping = if c.host.instance_of(keywords, &dict)? {
        keywords.clone()
    } else if c.host.optional_attribute(keywords, "keys")?.is_some() {
        let state = crate::object::dict::new(crate::object::dict::Flavor::Dict);
        let value = Value::Shared(state.object());
        attr::call(c, &value, "update", vec![keywords.clone()])?;
        value
    } else {
        let message = if bela_core::cpython::minor() >= 15 {
            format!(
                "Value after ** must be a mapping, not {}",
                c.host.type_name(keywords)
            )
        } else {
            format!(
                "{} argument after ** must be a mapping, not {}",
                base::function_str(c, function),
                c.host.type_name(keywords)
            )
        };
        return Err(Error::Type(message).into());
    };
    let Some(crate::context::Items::Mapping(fields)) = c.items(&mapping)? else {
        return Err(Error::Type("keywords must be a mapping".into()).into());
    };
    let keywords = fields
        .into_iter()
        .map(|(key, value)| {
            Ok((
                c.string_value(&key)
                    .ok_or_else(|| Error::Type("keywords must be strings".into()))?,
                value,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    c.host.call_kw_preserving(function, args, keywords)
}
fn use_at(
    c: &Ctx<'_>,
    expression: &Value,
    level: i64,
    function: &Value,
    args_: &Value,
    keywords: &Value,
) -> Result<Value> {
    use_tree(
        &mut NativeUse {
            c,
            function,
            args: args_,
            keywords,
        },
        expression,
        level,
    )
}

/// Storage is a codec: the traversal policy is shared and monomorphized.
pub trait PreorderState {
    type Node;
    type Error;
    fn take_pending(&mut self) -> std::result::Result<Option<Self::Node>, Self::Error>;
    fn take_skip(&mut self) -> std::result::Result<bool, Self::Error>;
    fn expand(&mut self, node: Self::Node) -> std::result::Result<(), Self::Error>;
    fn pop(&mut self) -> std::result::Result<Option<Self::Node>, Self::Error>;
    fn remember(&mut self, node: &Self::Node) -> std::result::Result<(), Self::Error>;
}
pub fn preorder_step<S: PreorderState>(
    state: &mut S,
) -> std::result::Result<Option<S::Node>, S::Error> {
    if let Some(node) = state.take_pending()? {
        if !state.take_skip()? {
            state.expand(node)?;
        }
    }
    let node = state.pop()?;
    if let Some(node) = &node {
        state.remember(node)?;
    }
    Ok(node)
}
pub trait WalkState {
    type Node;
    type Error;
    fn pop(&mut self) -> std::result::Result<Option<Self::Node>, Self::Error>;
    fn matches(&mut self, node: &Self::Node) -> std::result::Result<bool, Self::Error>;
    fn expand(&mut self, node: &Self::Node) -> std::result::Result<(), Self::Error>;
}
pub fn walk_step<S: WalkState>(state: &mut S) -> std::result::Result<Option<S::Node>, S::Error> {
    while let Some(node) = state.pop()? {
        if state.matches(&node)? {
            state.expand(&node)?;
            return Ok(Some(node));
        }
    }
    Ok(None)
}
struct NativePreorder<'a, 'h> {
    c: &'a Ctx<'h>,
    this: Value,
    stack: Value,
}
impl PreorderState for NativePreorder<'_, '_> {
    type Node = Value;
    type Error = crate::NativeError;
    fn take_pending(&mut self) -> Result<Option<Value>> {
        if !self
            .c
            .truthy(&attr::get(self.c, &self.this, "_has_pending")?)?
        {
            return Ok(None);
        }
        let node = attr::get(self.c, &self.this, "_pending")?;
        attr::set(self.c, &self.this, "_pending", Value::None)?;
        attr::set(self.c, &self.this, "_has_pending", Value::Bool(false))?;
        Ok(Some(node))
    }
    fn take_skip(&mut self) -> Result<bool> {
        let skipped = self
            .c
            .truthy(&attr::get(self.c, &self.this, "_skip_flag")?)?;
        if skipped {
            attr::set(self.c, &self.this, "_skip_flag", Value::Bool(false))?;
        }
        Ok(skipped)
    }
    fn expand(&mut self, node: Value) -> Result<()> {
        extend_reversed(
            self.c,
            &self.stack,
            children(self.c, &node, &attr::get(self.c, &self.this, "_keys")?)?,
        )
    }
    fn pop(&mut self) -> Result<Option<Value>> {
        pop(self.c, &self.stack)
    }
    fn remember(&mut self, node: &Value) -> Result<()> {
        attr::set(self.c, &self.this, "_pending", node.clone())?;
        attr::set(self.c, &self.this, "_has_pending", Value::Bool(true))
    }
}
struct NativeWalk<'a, 'h> {
    c: &'a Ctx<'h>,
    stack: Value,
    target: Value,
}
impl WalkState for NativeWalk<'_, '_> {
    type Node = Value;
    type Error = crate::NativeError;
    fn pop(&mut self) -> Result<Option<Value>> {
        pop(self.c, &self.stack)
    }
    fn matches(&mut self, node: &Value) -> Result<bool> {
        self.c.host.instance_of(node, &self.target)
    }
    fn expand(&mut self, node: &Value) -> Result<()> {
        extend_reversed(self.c, &self.stack, args(self.c, node)?)
    }
}

pub trait UseState {
    type Node;
    type Error;
    fn apply(&mut self, node: &Self::Node) -> std::result::Result<Self::Node, Self::Error>;
    fn is_atom(&mut self, node: &Self::Node) -> std::result::Result<bool, Self::Error>;
    fn unchanged(&mut self, node: &Self::Node) -> Self::Node;
    fn children(&mut self, node: &Self::Node) -> std::result::Result<Vec<Self::Node>, Self::Error>;
    fn rebuild(
        &mut self,
        node: &Self::Node,
        args: Vec<Self::Node>,
    ) -> std::result::Result<Self::Node, Self::Error>;
}
pub fn use_tree<S: UseState>(
    state: &mut S,
    expression: &S::Node,
    level: i64,
) -> std::result::Result<S::Node, S::Error> {
    if level == 0 {
        return state.apply(expression);
    }
    if state.is_atom(expression)? {
        return Ok(state.unchanged(expression));
    }
    let mut new = Vec::new();
    for arg in state.children(expression)? {
        new.push(use_tree(state, &arg, level - 1)?);
    }
    state.rebuild(expression, new)
}
struct NativeUse<'a, 'h> {
    c: &'a Ctx<'h>,
    function: &'a Value,
    args: &'a Value,
    keywords: &'a Value,
}
impl UseState for NativeUse<'_, '_> {
    type Node = Value;
    type Error = crate::NativeError;
    fn apply(&mut self, node: &Value) -> Result<Value> {
        call_star(self.c, self.function, node, self.args, self.keywords)
    }
    fn is_atom(&mut self, node: &Value) -> Result<bool> {
        self.c.truthy(&attr::get(self.c, node, "is_Atom")?)
    }
    fn unchanged(&mut self, node: &Value) -> Value {
        node.clone()
    }
    fn children(&mut self, node: &Value) -> Result<Vec<Value>> {
        args(self.c, node)
    }
    fn rebuild(&mut self, node: &Value, args: Vec<Value>) -> Result<Value> {
        self.c.host.call_object(&self.c.host.class_of(node)?, args)
    }
}

// Legacy adapter metadata; share the registered kernel and protocol flags.
pub static AR3_ADAPTER_POSTORDER_TRAVERSAL: Op = {
    let mut op = Op::function_alias(&POST, "_adapter.ar3.postorder_traversal", "sympy_bela._runtime.adapter.ar3.postorder_traversal").source_documentation(Some("\nDo a postorder traversal of a tree.\n\nThis generator recursively yields nodes that it has visited in a postorder\nfashion. That is, it descends through the tree depth-first to yield all of\na node's children's postorder traversal before yielding the node itself.\n\nParameters\n==========\n\nnode : SymPy expression\n    The expression to traverse.\nkeys : (default None) sort key(s)\n    The key(s) used to sort args of Basic objects. When None, args of Basic\n    objects are processed in arbitrary order. If key is defined, it will\n    be passed along to ordered() as the only key(s) to use to sort the\n    arguments; if ``key`` is simply True then the default keys of\n    ``ordered`` will be used (node count and default_sort_key).\n\nYields\n======\nsubtree : SymPy expression\n    All of the subtrees in the tree.\n\nExamples\n========\n\n>>> from sympy import postorder_traversal\n>>> from sympy.abc import w, x, y, z\n\nThe nodes are returned in the order that they are encountered unless key\nis given; simply passing key=True will guarantee that the traversal is\nunique.\n\n>>> list(postorder_traversal(w + (x + y)*z)) # doctest: +SKIP\n[z, y, x, x + y, z*(x + y), w, w + z*(x + y)]\n>>> list(postorder_traversal(w + (x + y)*z, keys=True))\n[w, z, x, y, x + y, z*(x + y), w + z*(x + y)]\n\n\n"));
    op.bind_policy.diagnostic_name = Some("postorder_traversal");
    op
};
