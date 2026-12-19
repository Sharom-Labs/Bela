HOMES = {}
MODULE_OPS = {}

MODULE_OPS.update(
    {
        "strategies.identity": "strategies.core",
        "branch.identity": "strategies.branch.core",
        "strategies.assoc": "strategies.util",
        "rl.unpack": "strategies.rl",
    }
)
