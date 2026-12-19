"""Raw AGCA data operations, including truncation and primitive result kinds."""

from _native_case_types import E, T

CASES = [
    ("ModuleElement.add", [None, 2, 3], {}),
    ("ModuleElement.add", [None, T("ab"), T("cd")], {}),
    ("ModuleElement.add", [None, [1], [2, 3]], {}),
    ("ModuleElement.add", [None, E("x"), E("y")], {}),
    ("ModuleElement.mul", [None, 3, 2], {}),
    ("ModuleElement.mul", [None, T("ab"), 3], {}),
    ("ModuleElement.mul", [None, [1, 2], 3], {}),
    ("ModuleElement.mul", [None, (1, 2), -1], {}),
    ("ModuleElement.mul", [None, E("x"), E("y")], {}),
    ("ModuleElement.div", [None, 5, 2], {}),
    ("ModuleElement.div", [None, 0, -2], {}),
    ("ModuleElement.div", [None, E("x"), E("y")], {}),
    ("ModuleElement.div", [None, 1, 0], {}),
    ("ModuleElement.eq", [None, [1, 2], [1, 2]], {}),
    ("ModuleElement.eq", [None, 1, 2], {}),
    ("FreeModuleElement.add", [None, [1, 2, 3], [4, 5]], {}),
    ("FreeModuleElement.add", [None, [], [4]], {}),
    ("FreeModuleElement.add", [None, [E("x"), E("y")], [E("y"), E("x")]], {}),
    ("FreeModuleElement.mul", [None, [1, 2, 3], 2], {}),
    ("FreeModuleElement.mul", [None, [E("x"), E("y")], E("x")], {}),
    ("FreeModuleElement.div", [None, [1, 2, 3], 2], {}),
    ("FreeModuleElement.div", [None, [E("x"), E("y")], E("x")], {}),
    ("FreeModuleElement.div", [None, [], 0], {}),
]
