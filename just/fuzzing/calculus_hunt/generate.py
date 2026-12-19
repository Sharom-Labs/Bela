"""Then stress historical mechanisms and mutate scalar calculus test shapes."""

import random
from dataclasses import replace

from run import baseline


def hard(seed, size):
    r = random.Random(seed ^ 0x312A)
    for i, old in enumerate(baseline(seed, size)):
        k = i // 9 % 10
        a, b, c = r.sample(range(1, 30), 3)
        case = replace(old, id=f"hard-{seed}-{i:04}", shape="grammar")
        if k >= 8:
            yield case
            continue
        u = f"(x-{a})"
        bounds = ("1", str(2 + b % 3))
        shape = "grammar"
        if case.op == "integrate":
            if k < 2:
                text, shape = (
                    f"{1 + a % 3}*log(({u if k else 'x'})**({u if k else 'x'}))",
                    "logpower",
                )
            elif k < 4:
                text, shape = f"(x+{a % 3})*exp(a+b*x)", "degenerate"
            elif k < 6:
                text, shape = f"cot(p)/(x-{a % 4})-{b**2}", "lost-pole"
            elif k == 6:
                text = f"Piecewise((x**2+{b}, x<{a % 3}), (sin(x),True))"
            else:
                text = f"(x+{a})/sqrt(x+{a}+{b})"
        elif case.op == "definite":
            text = (
                f"sin({a % 5 + 1}*x)+{b}*x",
                f"exp(x/{b})+x**2",
                f"(x+{a})**3",
                f"log(x+{a})",
                f"1/(x**2+{b * b})",
                f"sqrt(x+{a})",
                f"cos({a % 3 + 1}*x)",
                f"(x-{a})**2+I*x",
            )[k]
        elif case.op == "diff":
            if k < 3:
                text, shape = f"h(sqrt(z+{a % 4}),sqrt(x+{b % 4}))", "mixed"
            else:
                text = [
                    f"sin(exp(x/{a}))",
                    f"exp(-x**2/{b})/({a}+x)",
                    "log(x**x)",
                    f"log({a}+sqrt(x+{b}))",
                    f"cos({a}*x)**3",
                ][k - 3]
        elif case.op == "simplify" and k < 3:
            text, shape = (
                f"{'ff' if k != 1 else 'rf'}(zoo*(n+Rational({1 + a % 2},2)),1+sqrt(p))",
                "factorial",
            )
        elif case.op in ("simplify", "trigsimp"):
            text = (
                f"{b}*(sin({u})**2+cos({u})**2)",
                f"sqrt((x-{a})**2)/(x-{a})",
                f"sin({u})/cos({u})",
                f"log(exp(x-{a}))",
                f"(cos({u})-1)*(cos({u})+1)+sin({u})**2",
                f"({u}**2-{b * b})/({u}-{b})",
                f"cosh({u})**2-sinh({u})**2",
                f"cos({u})**2+sin({u})**2+cos({u})",
            )[k]
        elif case.op in ("expand", "factor"):
            text = (
                f"({u}+I*{b})**{2 + c % 4}",
                f"({u}**2+{b})**3",
                f"({u}-{b})*({u}+{b})",
                f"(x+sqrt({b}))**2",
                f"({u}+{b})**2*({u}-{c})",
                f"({u}+{b}*I)**2+{c}",
                f"(x+1/{a})**3",
                f"(({u})**2-{b * b})**2",
            )[k]
        else:
            text = (
                f"({u}**2-{b * b})/({u}-{b})",
                f"1/({u}+{b})+1/({u}-{b})",
                f"(x**2+{b})/(x+I*{c})-x",
                f"(1/(x-{a})-1/(x-{a + 1}))",
                f"({u}**3+{b**3})/({u}+{b})",
                f"({u}**2+{b})/({u}+{c})+{c}/({u}-{c})",
                f"1/(1+1/({u}+{b}))",
                f"1/({u}+{c})**2-1/({u}-{c})**2",
            )[k]
        yield replace(case, text=text, shape=shape, bounds=bounds)
