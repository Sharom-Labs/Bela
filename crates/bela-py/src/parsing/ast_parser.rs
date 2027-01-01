//! `sympy.parsing.ast_parser.parse_expr`: the string is parsed by Python's
//! `ast`, numbers become `Integer`/`Float` calls and unknown names `Symbol`
//! calls (SymPy's `Transform` node transformer), and the tree is evaluated.
use super::*;
use pyo3::types::{PyDict, PyList};

struct Transform<'py> {
    ast: Bound<'py, PyModule>,
    node: Obj<'py>,
    local_dict: Obj<'py>,
    global_dict: Obj<'py>,
}

impl<'py> Transform<'py> {
    fn name(&self, id: &str) -> PyResult<Obj<'py>> {
        self.ast
            .getattr("Name")?
            .call1((id, self.ast.getattr("Load")?.call0()?))
    }
    /// `fix_missing_locations(Call(func=Name(f, Load()), args=args, keywords=[]))`.
    fn call(&self, f: &str, args: Vec<Obj<'py>>) -> PyResult<Obj<'py>> {
        let py = self.ast.py();
        let kw = PyDict::new(py);
        kw.set_item("func", self.name(f)?)?;
        kw.set_item("args", PyList::new(py, args)?)?;
        kw.set_item("keywords", PyList::empty(py))?;
        let node = self.ast.getattr("Call")?.call((), Some(&kw))?;
        self.ast.getattr("fix_missing_locations")?.call1((node,))
    }

    /// `NodeTransformer.visit`: the `visit_*` method of the node's class,
    /// else `generic_visit`.
    fn visit(&self, node: Obj<'py>) -> PyResult<Option<Obj<'py>>> {
        let py = node.py();
        let kind = node.get_type().name()?.to_string();
        match kind.as_str() {
            "Constant" => {
                let value = node.getattr("value")?;
                let builtins = PyModule::import(py, "builtins")?;
                if value.is_instance(&builtins.getattr("int")?)? {
                    return self.call("Integer", vec![node]).map(Some);
                } else if value.is_instance(&builtins.getattr("float")?)? {
                    return self.call("Float", vec![node]).map(Some);
                }
                Ok(Some(node))
            }
            "Name" => {
                let id = node.getattr("id")?;
                if self.local_dict.contains(&id)? {
                    return Ok(Some(node));
                } else if self.global_dict.contains(&id)? {
                    let obj = self.global_dict.get_item(&id)?;
                    let basic = sy(py, "Basic")?;
                    let ty = PyModule::import(py, "builtins")?.getattr("type")?;
                    if obj.is_instance(&basic)? || obj.is_instance(&ty)? || obj.is_callable() {
                        return Ok(Some(node));
                    }
                } else if id.eq("True")? || id.eq("False")? {
                    return Ok(Some(node));
                }
                let constant = self.ast.getattr("Constant")?.call1((id,))?;
                self.call("Symbol", vec![constant]).map(Some)
            }
            "Lambda" => {
                let mut args = vec![];
                for arg in node.getattr("args")?.getattr("args")?.try_iter()? {
                    if let Some(a) = self.visit(arg?)? {
                        args.push(a);
                    }
                }
                let body = self.visit(node.getattr("body")?)?;
                let load = self.ast.getattr("Load")?.call0()?;
                let tup = self
                    .ast
                    .getattr("Tuple")?
                    .call1((PyList::new(py, args)?, load))?;
                let n = self.call(
                    "Lambda",
                    vec![tup, body.unwrap_or_else(|| py.None().into_bound(py))],
                )?;
                Ok(Some(n))
            }
            _ => self.generic_visit(node).map(Some),
        }
    }

    fn generic_visit(&self, node: Obj<'py>) -> PyResult<Obj<'py>> {
        let ast_class = &self.node;
        let fields: Vec<String> = node.getattr("_fields")?.extract()?;
        for field in fields {
            let Ok(old) = node.getattr(field.as_str()) else {
                continue;
            };
            if let Ok(list) = old.cast::<PyList>() {
                let mut new_values = vec![];
                for value in list.iter() {
                    if value.is_instance(ast_class)? {
                        match self.visit(value)? {
                            None => continue,
                            Some(v) if !v.is_instance(ast_class)? => {
                                new_values.extend(v.try_iter()?.collect::<PyResult<Vec<_>>>()?);
                                continue;
                            }
                            Some(v) => new_values.push(v),
                        }
                    } else {
                        new_values.push(value);
                    }
                }
                list.set_slice(0, list.len(), PyList::new(node.py(), new_values)?.as_any())?;
            } else if old.is_instance(ast_class)? {
                match self.visit(old)? {
                    None => node.delattr(field.as_str())?,
                    Some(v) => node.setattr(field.as_str(), v)?,
                }
            }
        }
        Ok(node)
    }
}

#[pyfunction]
fn _ast_parse_expr<'py>(s: &Obj<'py>, local_dict: &Obj<'py>) -> PyResult<Obj<'py>> {
    let py = s.py();
    let builtins = PyModule::import(py, "builtins")?;
    let global_dict = PyDict::new(py);
    builtins.getattr("exec")?.call1((
        "from sympy_bela.sympy import *; from sympy_bela import owens_t",
        &global_dict,
    ))?;
    let ast = PyModule::import(py, "ast")?;
    let kw = PyDict::new(py);
    kw.set_item("mode", "eval")?;
    let tree = match ast
        .getattr("parse")?
        .call((s.call_method0("strip")?,), Some(&kw))
    {
        Ok(t) => t,
        Err(e) if e.is_instance_of::<pyo3::exceptions::PySyntaxError>(py) => {
            let repr = s.repr()?.to_string();
            let err = PyModule::import(py, "sympy_bela.core.sympify")?
                .getattr("SympifyError")?
                .call1((format!("Cannot parse {repr}."),))?;
            return Err(PyErr::from_value(err));
        }
        Err(e) => return Err(e),
    };
    let t = Transform {
        node: ast.getattr("AST")?,
        ast,
        local_dict: local_dict.clone(),
        global_dict: global_dict.clone().into_any(),
    };
    let tree = t.visit(tree)?.unwrap_or_else(|| py.None().into_bound(py));
    let code = builtins
        .getattr("compile")?
        .call1((tree, "<string>", "eval"))?;
    builtins
        .getattr("eval")?
        .call1((code, global_dict, local_dict))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_ast_parse_expr, m)?)?;
    Ok(())
}
