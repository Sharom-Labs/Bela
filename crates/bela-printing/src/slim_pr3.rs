//! Layout shared by the miscellaneous printers and their runtime adapters.

/// Python's position-tuple spelling used in Graphviz identifiers.
pub fn position(pos: &[usize]) -> String {
    match pos {
        [] => "()".into(),
        [p] => format!("({p},)"),
        _ => format!(
            "({})",
            pos.iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn dot_document(style: &str, nodes: &[String], edges: &[String]) -> String {
    format!(
        "digraph{{\n\n# Graph style\n{style}\n\n#########\n# Nodes #\n#########\n\n{}\n\n#########\n# Edges #\n#########\n\n{}\n}}",
        nodes.join("\n"),
        edges.join("\n")
    )
}

pub fn tree_node(class: &str, text: &str) -> String {
    format!("{class}: {text}\n")
}

pub mod tableform;

pub mod native;
