//! The classes of `sympy.codegen` that bela represents as
//! `Compound::Ext` family-97 nodes: the AST nodes
//! (`Token` subclasses and the other `CodegenAST` classes) of `ast.py`,
//! `cnodes.py`, `cxxnodes.py`, `fnodes.py`, `pynodes.py`,
//! `abstract_nodes.py`, `numpy_nodes.py` and `matrix_nodes.py`. (The
//! functions of those modules, `log1p`, `logaddexp`, `isign`, ..., are
//! built-in [`Func`](crate::Func)s.)

macro_rules! classes {
    ($($(#[$doc:meta])* $v:ident = $name:literal in $module:literal : [$($base:literal),*],)*) => {
        /// A class of `sympy.codegen` (see the module documentation).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum CodegenClass {
            $($(#[$doc])* $v,)*
        }

        impl CodegenClass {
            pub const ALL: &'static [CodegenClass] = &[$(CodegenClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self {
                    $(CodegenClass::$v => $name,)*
                }
            }

            /// The module of `sympy.codegen` the class is defined in.
            pub fn module(self) -> &'static str {
                match self {
                    $(CodegenClass::$v => $module,)*
                }
            }

            /// The names of the class's MRO, from the class itself to
            /// `Basic` (SymPy's printers dispatch on them).
            pub fn mro(self) -> &'static [&'static str] {
                match self {
                    $(CodegenClass::$v => &[$name, $($base,)* "Basic"],)*
                }
            }
        }
    };
}

classes! {
    /// `CodegenAST()`: the base class instantiated directly.
    CodegenAST = "CodegenAST" in "ast": [],
    /// `Token()`: the base class instantiated directly.
    Token = "Token" in "ast": ["CodegenAST"],
    BreakToken = "BreakToken" in "ast": ["Token", "CodegenAST"],
    ContinueToken = "ContinueToken" in "ast": ["Token", "CodegenAST"],
    /// `none`, the AST's `None`.
    NoneToken = "NoneToken" in "ast": ["Token", "CodegenAST"],
    /// `Assignment(lhs, rhs)`.
    Assignment = "Assignment" in "ast": ["AssignmentBase", "CodegenAST"],
    AddAugmentedAssignment = "AddAugmentedAssignment" in "ast":
        ["AugmentedAssignment", "AssignmentBase", "CodegenAST"],
    SubAugmentedAssignment = "SubAugmentedAssignment" in "ast":
        ["AugmentedAssignment", "AssignmentBase", "CodegenAST"],
    MulAugmentedAssignment = "MulAugmentedAssignment" in "ast":
        ["AugmentedAssignment", "AssignmentBase", "CodegenAST"],
    DivAugmentedAssignment = "DivAugmentedAssignment" in "ast":
        ["AugmentedAssignment", "AssignmentBase", "CodegenAST"],
    ModAugmentedAssignment = "ModAugmentedAssignment" in "ast":
        ["AugmentedAssignment", "AssignmentBase", "CodegenAST"],
    /// `CodeBlock(*statements)`.
    CodeBlock = "CodeBlock" in "ast": ["CodegenAST"],
    /// `For(target, iterable, body)`.
    For = "For" in "ast": ["Token", "CodegenAST"],
    /// `String(text)`, an atom: its one (hidden) argument is the text as a
    /// `Str`, which SymPy keeps out of `args`.
    String = "String" in "ast": ["Atom", "Token", "CodegenAST"],
    QuotedString = "QuotedString" in "ast": ["String", "Atom", "Token", "CodegenAST"],
    Comment = "Comment" in "ast": ["String", "Atom", "Token", "CodegenAST"],
    /// `Node(attrs)`.
    Node = "Node" in "ast": ["Token", "CodegenAST"],
    /// `Type(name)`.
    Type = "Type" in "ast": ["Token", "CodegenAST"],
    IntBaseType = "IntBaseType" in "ast": ["Type", "Token", "CodegenAST"],
    /// `_SizedIntType(name, nbits)`.
    SizedIntType = "_SizedIntType" in "ast": ["IntBaseType", "Type", "Token", "CodegenAST"],
    SignedIntType = "SignedIntType" in "ast":
        ["_SizedIntType", "IntBaseType", "Type", "Token", "CodegenAST"],
    UnsignedIntType = "UnsignedIntType" in "ast":
        ["_SizedIntType", "IntBaseType", "Type", "Token", "CodegenAST"],
    FloatBaseType = "FloatBaseType" in "ast": ["Type", "Token", "CodegenAST"],
    /// `FloatType(name, nbits, nmant, nexp)`.
    FloatType = "FloatType" in "ast": ["FloatBaseType", "Type", "Token", "CodegenAST"],
    ComplexBaseType = "ComplexBaseType" in "ast": ["FloatBaseType", "Type", "Token", "CodegenAST"],
    /// `ComplexType(name, nbits, nmant, nexp)`.
    ComplexType = "ComplexType" in "ast":
        ["ComplexBaseType", "FloatType", "FloatBaseType", "Type", "Token", "CodegenAST"],
    /// `Attribute(name, parameters)`.
    Attribute = "Attribute" in "ast": ["Token", "CodegenAST"],
    /// `Variable(symbol, type, value, attrs)`.
    Variable = "Variable" in "ast": ["Node", "Token", "CodegenAST"],
    Pointer = "Pointer" in "ast": ["Variable", "Node", "Token", "CodegenAST"],
    /// `Element(symbol, indices, strides, offset)`.
    Element = "Element" in "ast": ["Token", "CodegenAST"],
    /// `Declaration(variable)`.
    Declaration = "Declaration" in "ast": ["Token", "CodegenAST"],
    /// `While(condition, body)`.
    While = "While" in "ast": ["Token", "CodegenAST"],
    /// `Scope(body)`.
    Scope = "Scope" in "ast": ["Token", "CodegenAST"],
    /// `Stream(name)`.
    Stream = "Stream" in "ast": ["Token", "CodegenAST"],
    /// `Print(print_args, format_string, file)`.
    Print = "Print" in "ast": ["Token", "CodegenAST"],
    /// `FunctionPrototype(return_type, name, parameters, attrs)`.
    FunctionPrototype = "FunctionPrototype" in "ast": ["Node", "Token", "CodegenAST"],
    /// `FunctionDefinition(return_type, name, parameters, body, attrs)`.
    FunctionDefinition = "FunctionDefinition" in "ast":
        ["FunctionPrototype", "Node", "Token", "CodegenAST"],
    /// `Return(return)`.
    Return = "Return" in "ast": ["Token", "CodegenAST"],
    /// `FunctionCall(name, function_args)`, an `Expr`.
    FunctionCall = "FunctionCall" in "ast": ["Token", "CodegenAST", "Expr"],
    /// `Raise(exception)`.
    Raise = "Raise" in "ast": ["Token", "CodegenAST"],
    /// `RuntimeError_(message)`.
    RuntimeError = "RuntimeError_" in "ast": ["Token", "CodegenAST"],
    // -- cnodes --
    /// `CommaOperator(*args)`.
    CommaOperator = "CommaOperator" in "cnodes": [],
    /// `Label(name, body)`.
    Label = "Label" in "cnodes": ["Node", "Token", "CodegenAST"],
    /// `goto(label)`.
    Goto = "goto" in "cnodes": ["Token", "CodegenAST"],
    PreDecrement = "PreDecrement" in "cnodes": [],
    PostDecrement = "PostDecrement" in "cnodes": [],
    PreIncrement = "PreIncrement" in "cnodes": [],
    PostIncrement = "PostIncrement" in "cnodes": [],
    /// `struct(name, declarations)`.
    Struct = "struct" in "cnodes": ["Node", "Token", "CodegenAST"],
    Union = "union" in "cnodes": ["struct", "Node", "Token", "CodegenAST"],
    // -- cxxnodes --
    /// `using(type, alias)`.
    Using = "using" in "cxxnodes": ["Token", "CodegenAST"],
    // -- fnodes --
    /// `Program(name, body)`.
    Program = "Program" in "fnodes": ["Token", "CodegenAST"],
    /// `use_rename(local, original)`.
    UseRename = "use_rename" in "fnodes": ["Token", "CodegenAST"],
    /// `use(namespace, rename, only)`.
    Use = "use" in "fnodes": ["Token", "CodegenAST"],
    /// `Module(name, declarations, definitions)`.
    Module = "Module" in "fnodes": ["Token", "CodegenAST"],
    /// `Subroutine(name, parameters, body, attrs)`.
    Subroutine = "Subroutine" in "fnodes": ["Node", "Token", "CodegenAST"],
    /// `SubroutineCall(name, subroutine_args)`.
    SubroutineCall = "SubroutineCall" in "fnodes": ["Token", "CodegenAST"],
    /// `Do(body, counter, first, last, step, concurrent)`.
    Do = "Do" in "fnodes": ["Token", "CodegenAST"],
    /// `ArrayConstructor(elements)`.
    ArrayConstructor = "ArrayConstructor" in "fnodes": ["Token", "CodegenAST"],
    /// `ImpliedDoLoop(expr, counter, first, last, step)`.
    ImpliedDoLoop = "ImpliedDoLoop" in "fnodes": ["Token", "CodegenAST"],
    /// `Extent()` (assumed shape) or `Extent(low, high)`.
    Extent = "Extent" in "fnodes": [],
    /// `GoTo(labels, expr)`.
    GoTo = "GoTo" in "fnodes": ["Token", "CodegenAST"],
    /// `FortranReturn(return_value)`.
    FortranReturn = "FortranReturn" in "fnodes": ["Token", "CodegenAST"],
    /// `sum_(array, dim, mask)`, an `Expr`.
    SumF = "sum_" in "fnodes": ["Token", "CodegenAST", "Expr"],
    /// `product_(array, dim, mask)`, an `Expr`.
    ProductF = "product_" in "fnodes": ["Token", "CodegenAST", "Expr"],
    /// `_literal(value)`, a `Float` printed as a Fortran literal: its one
    /// (hidden) argument is the `Float`.
    Literal = "_literal" in "fnodes": ["Float", "Number", "AtomicExpr", "Atom", "Expr"],
    LiteralSp = "literal_sp" in "fnodes":
        ["_literal", "Float", "Number", "AtomicExpr", "Atom", "Expr"],
    LiteralDp = "literal_dp" in "fnodes":
        ["_literal", "Float", "Number", "AtomicExpr", "Atom", "Expr"],
    // -- abstract_nodes, pynodes --
    /// `abstract_nodes.List(*items)`, a `Tuple`.
    List = "List" in "abstract_nodes": ["Tuple"],
    /// `pynodes.List(*items)`.
    PyList = "List" in "pynodes": ["List", "Tuple"],
    /// `NumExprEvaluate(expr)`.
    NumExprEvaluate = "NumExprEvaluate" in "pynodes": ["Token", "CodegenAST"],
    // -- numpy_nodes --
    /// `amin(array, axis)`.
    Amin = "amin" in "numpy_nodes": ["Token", "CodegenAST"],
    /// `amax(array, axis)`.
    Amax = "amax" in "numpy_nodes": ["Token", "CodegenAST"],
    // -- matrix_nodes --
    /// `MatrixSolve(matrix, vector)`, a `MatrixExpr`.
    MatrixSolve = "MatrixSolve" in "matrix_nodes": ["Token", "CodegenAST", "MatrixExpr", "Expr"],
}

impl CodegenClass {
    /// The class of a SymPy class name (`List` is `abstract_nodes.List`).
    pub fn from_name(name: &str) -> Option<CodegenClass> {
        CodegenClass::ALL.iter().copied().find(|c| c.name() == name)
    }

    /// The class of a module and class name.
    pub fn from_module_name(module: &str, name: &str) -> Option<CodegenClass> {
        CodegenClass::ALL
            .iter()
            .copied()
            .find(|c| c.name() == name && c.module() == module)
    }

    /// The key the bindings register the class's Python class under: its
    /// name, but for `pynodes.List`, whose name is `abstract_nodes.List`'s.
    pub fn registry_key(self) -> &'static str {
        match self {
            CodegenClass::PyList => "pynodes.List",
            c => c.name(),
        }
    }

    /// Whether instances are instances of `other` (`isinstance`).
    pub fn is_subclass(self, other: CodegenClass) -> bool {
        match other {
            CodegenClass::PyList => self == other,
            CodegenClass::List => self.is_list(),
            // The other class names are unique.
            _ => self.mro().contains(&other.name()),
        }
    }

    /// Whether the class is a `CodegenAST` (a token, an assignment or a
    /// code block).
    pub fn is_codegen_ast(self) -> bool {
        self.mro().contains(&"CodegenAST")
    }

    /// Whether the class is a `Token`.
    pub fn is_token(self) -> bool {
        self.mro().contains(&"Token")
    }

    /// `String` and its subclasses `QuotedString` and `Comment`, atoms
    /// whose text is not among SymPy's arguments.
    pub fn is_string(self) -> bool {
        matches!(
            self,
            CodegenClass::String | CodegenClass::QuotedString | CodegenClass::Comment
        )
    }

    /// The Fortran literals (`_literal`, `literal_sp`, `literal_dp`).
    pub fn is_literal(self) -> bool {
        matches!(
            self,
            CodegenClass::Literal | CodegenClass::LiteralSp | CodegenClass::LiteralDp
        )
    }

    /// Whether the node's one argument is not among SymPy's (the text of a
    /// string, the value of a literal).
    pub fn hides_args(self) -> bool {
        self.is_string() || self.is_literal()
    }

    /// The `Type` classes.
    pub fn is_type(self) -> bool {
        self.mro().contains(&"Type")
    }

    /// The `FloatType` classes (`FloatType`, `ComplexType`).
    pub fn is_float_type(self) -> bool {
        matches!(self, CodegenClass::FloatType | CodegenClass::ComplexType)
    }

    /// `Variable` and `Pointer`.
    pub fn is_variable(self) -> bool {
        matches!(self, CodegenClass::Variable | CodegenClass::Pointer)
    }

    /// `Assignment` and the augmented assignments (`AssignmentBase`).
    pub fn is_assignment(self) -> bool {
        self.mro().contains(&"AssignmentBase")
    }

    /// The augmented assignments.
    pub fn is_aug_assignment(self) -> bool {
        self.mro().contains(&"AugmentedAssignment")
    }

    /// The binary operator of an augmented assignment (`binop`).
    pub fn binop(self) -> Option<&'static str> {
        Some(match self {
            CodegenClass::AddAugmentedAssignment => "+",
            CodegenClass::SubAugmentedAssignment => "-",
            CodegenClass::MulAugmentedAssignment => "*",
            CodegenClass::DivAugmentedAssignment => "/",
            CodegenClass::ModAugmentedAssignment => "%",
            _ => return None,
        })
    }

    /// The augmented assignment of a binary operator (`augassign_classes`).
    pub fn from_binop(op: &str) -> Option<CodegenClass> {
        Some(match op {
            "+" => CodegenClass::AddAugmentedAssignment,
            "-" => CodegenClass::SubAugmentedAssignment,
            "*" => CodegenClass::MulAugmentedAssignment,
            "/" => CodegenClass::DivAugmentedAssignment,
            "%" => CodegenClass::ModAugmentedAssignment,
            _ => return None,
        })
    }

    /// The assignment operator (`op`).
    pub fn op(self) -> Option<String> {
        match self {
            CodegenClass::Assignment => Some(":=".into()),
            c => c.binop().map(|b| format!("{b}=")),
        }
    }

    /// Whether instances are `Expr`s (`FunctionCall`, `sum_`, `product_`,
    /// `MatrixSolve`).
    pub fn is_expr(self) -> bool {
        self.mro().contains(&"Expr")
    }

    /// Whether this is a `List` (a `Tuple`).
    pub fn is_list(self) -> bool {
        matches!(self, CodegenClass::List | CodegenClass::PyList)
    }

    /// SymPy's `is_Atom`: the classes without fields (`Token.is_Atom`) and
    /// the strings.
    pub fn is_atom(self) -> bool {
        self.is_string() || self.is_token() && super::fields::fields(self).is_empty()
    }
}
