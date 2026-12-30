"""Writes the answers in `hyperbolic.txt`: `python hyperbolic.py <cases per function> <seed>`,
and with `ranges` before the two numbers those in `hyperbolic_ranges.txt`, so many for each range.

Every line is `name x answer`, the numbers as the 64 bits they are stored as; for a range its
number follows. The
answers are worked out with 100 digits, so that 60 are left where two numbers take each
other away, and then rounded once: they are the closest numbers there are. A name that
ends in `32` is the function of `f32`: `x` is an `f32` and the answer the closest one.
"""

import random
import struct
import sys
from decimal import Decimal as D
from decimal import getcontext

getcontext().prec = 100
getcontext().Emax = 10**9
getcontext().Emin = -(10**9)

# Below this a function is its first terms to more than 60 digits.
TINY = 1e-30
INFINITE = D("1e400")


def bits(x):
    return struct.unpack("<q", struct.pack("<d", x))[0]


def sinh(x):
    if abs(x) < TINY:
        return x + x**3 / 6
    if abs(x) > 720:
        return INFINITE.copy_sign(x)
    return (x.exp() - (-x).exp()) / 2


def cosh(x):
    if abs(x) > 720:
        return INFINITE
    return (x.exp() + (-x).exp()) / 2


def tanh(x):
    if abs(x) < TINY:
        return x - x**3 / 3
    if abs(x) > 100:
        return D(1).copy_sign(x)
    twice = (2 * x).exp()
    return (twice - 1) / (twice + 1)


def exp_m1(x):
    if abs(x) < TINY:
        return x + x * x / 2
    if x > 720:
        return INFINITE
    if x < -300:
        return D(-1)
    return x.exp() - 1


def ln_1p(x):
    if abs(x) < TINY:
        return x - x * x / 2
    return (1 + x).ln()


def asinh(x):
    size = abs(x)
    if size < TINY:
        return x - x**3 / 6
    return (size + (size * size + 1).sqrt()).ln().copy_sign(x)


def acosh(x):
    return (x + (x * x - 1).sqrt()).ln()


def atanh(x):
    if abs(x) < TINY:
        return x + x**3 / 3
    return ((1 + x) / (1 - x)).ln() / 2


def short(x):
    """The `f32` closest to a number that an `f64` holds."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


def closest_short(answer):
    """The `f32` closest to an answer. Rounding twice can miss it by one."""
    near = short(float(answer))
    if near == 0:
        return near
    word = struct.unpack("<i", struct.pack("<f", near))[0]
    beside = [struct.unpack("<f", struct.pack("<i", word + d))[0] for d in (-1, 0, 1)]
    return min(beside, key=lambda c: abs(D(c) - answer))


FUNCTIONS = {
    "sinh": sinh,
    "cosh": cosh,
    "tanh": tanh,
    "exp_m1": exp_m1,
    "ln_1p": ln_1p,
    "asinh": asinh,
    "acosh": acosh,
    "atanh": atanh,
}

# Where a function is worked out in another way than before, and where something no longer
# counts beside the rest, such as e^-x beside e^x. A term too few or a constant with a wrong
# digit shows there first and nowhere else. Below and above each there is a range. The last ones
# of `sinh` and `cosh` are far behind their end.
TURNS = {
    "sinh": [2.0**-27, 2.0**-12, 2.0**-8, 1.0, 18.72, 25.0, 512.0, 6000.0],
    "cosh": [2.0**-27, 2.0**-12, 2.0**-8, 1.0, 18.72, 25.0, 512.0, 6000.0],
    "tanh": [2.0**-27, 2.0**-24, 2.0**-12, 2.0**-9, 2.0**-6, 1.0, 18.72, 20.0],
    "exp_m1": [2.0**-54, 2.0**-27, 2.0**-9, 2.0**-6, 1.0, 37.0, 512.0],
    "ln_1p": [2.0**-54, 2.0**-27, 2.0**-20, 2.0**-12, 0.5, 1.0, 2.0**27, 2.0**53],
    "asinh": [2.0**-26, 2.0**-12, 2.0**-6, 1.0, 2.0**27, 2.0**30],
    "acosh": [1 + 2.0**-26, 1 + 2.0**-12, 1.25, 2.0, 2.0**27, 2.0**30],
    "atanh": [2.0**-27, 2.0**-12, 2.0**-6, 0.5, 1 - 2.0**-12, 1 - 2.0**-26],
}


def ranges(count, rng):
    number = 0
    for name, turns in TURNS.items():
        for turn in turns:
            # What `acosh` and `atanh` take away from their argument says how large the range is.
            size = {"acosh": turn - 1, "atanh": min(turn, 1 - turn)}.get(name, turn)
            sizes = [size, -size] if name in ("exp_m1", "ln_1p") else [size]
            for at in sizes:
                middle = turn if at > 0 else -turn
                for low, high in ((middle - at * 0.4, middle), (middle, middle + at * 0.4)):
                    if name == "ln_1p" and min(low, high) <= -1:
                        continue
                    number += 1
                    for _ in range(count):
                        x = rng.uniform(low, high)
                        if name not in ("exp_m1", "ln_1p", "acosh"):
                            x *= rng.choice([-1, 1])
                        answer = float(FUNCTIONS[name](D(x)))
                        print(name, bits(x), bits(answer), number)


def main():
    if sys.argv[1] == "ranges":
        return ranges(int(sys.argv[2]), random.Random(int(sys.argv[3])))
    count, rng = int(sys.argv[1]), random.Random(int(sys.argv[2]))
    lines = []

    def add(name, x, f):
        if name == "atanh" and abs(x) >= 1 or name == "ln_1p" and x <= -1:
            return
        lines.append(f"{name} {bits(x)} {bits(float(f(D(x))))}")
        if 1e-30 < abs(x) < 80 and rng.random() < 0.4:
            x = short(x)
            least = {"acosh": 1, "ln_1p": -0.9999999, "atanh": -0.9999999}.get(name, -80)
            if least <= x and (name != "atanh" or x < 0.9999999):
                lines.append(f"{name}32 {bits(x)} {bits(closest_short(f(D(x))))}")

    def any_size(low, high):
        """A number between two powers of two, of either sign."""
        return rng.choice([-1, 1]) * rng.uniform(1, 2) * 2.0 ** rng.randint(low, high)

    def beside(x):
        """A number a few steps from `x`, where one way to work it out ends."""
        near = struct.unpack("<d", struct.pack("<q", bits(x) + rng.randint(-3, 3)))[0]
        return near if abs(near) <= 1.7976931348623157e308 else x

    def tiny():
        return rng.choice([-1, 1]) * 5e-324 * rng.randint(1, 2**53)

    def pick(*ways):
        return rng.choice(ways)()

    def both(x):
        return rng.choice([-1, 1]) * x

    # Where a function changes the way it is worked out, and where it ends.
    edges = {
        "sinh": [1e-9, 0.00390625, 25.0, 512.0, 709.0, 709.782712893384, 710.0, 710.4758600739439],
        "cosh": [1e-9, 25.0, 512.0, 709.0, 709.782712893384, 710.0, 710.4758600739439],
        "tanh": [1e-17, 7.450580596923828e-09, 0.001953125, 1.0, 19.061547465398498, 20.0],
        "exp_m1": [5.551115123125783e-17, 1e-10, 0.002707606174112698, 0.6931471805599453, 512.0, 709.782712893384],
        "ln_1p": [9.5367431640625e-07, 1e-10, 1.0, 1e16, 1.7976931348623157e308],
        "asinh": [1.4901161193847656e-08, 1e-5, 1.0, 1073741824.0, 1e300, 1.7976931348623157e308],
        "acosh": [1.0000000000000002, 1.0000001, 2.0, 1073741824.0, 1e300, 1.7976931348623157e308],
        "atanh": [7.450580596923828e-09, 1e-5, 0.5, 0.9999999999999999],
    }
    for name, f in [("sinh", sinh), ("cosh", cosh), ("tanh", tanh)]:
        for x in edges[name]:
            for way in (x, -x, beside(x), -beside(x), beside(x)):
                add(name, way, f)
    for name, f in [("exp_m1", exp_m1), ("ln_1p", ln_1p), ("asinh", asinh), ("atanh", atanh)]:
        for x in edges[name]:
            for way in (x, beside(x), beside(x)):
                add(name, way, f)
            if name != "ln_1p" or x < 1:
                for way in (-x, -beside(x)):
                    add(name, way, f)
    for x in edges["acosh"]:
        add("acosh", x, acosh)
        add("acosh", max(beside(x), 1.0000000000000002), acosh)
    for x in [-40.0, -37.42994775023705, -0.6931471805599453, -745.0, -1e300]:
        add("exp_m1", x, exp_m1)
        add("exp_m1", beside(x), exp_m1)
    for x in [-0.9999999999999999, -0.5, -0.25, -0.2928932188134524]:
        add("ln_1p", x, ln_1p)
        add("ln_1p", beside(x) if x > -0.9999 else x, ln_1p)

    for _ in range(count):
        x = pick(
            lambda: rng.uniform(-25, 25),
            lambda: rng.uniform(-2, 2),
            lambda: any_size(-60, 0),
            lambda: any_size(-1022, -60),
            lambda: both(rng.uniform(25, 710.4758600739439)),
            lambda: both(rng.uniform(709.7, 711)),
            tiny,
        )
        add("sinh", x, sinh)
        add("cosh", x, cosh)
        x = pick(
            lambda: rng.uniform(-20, 20),
            lambda: rng.uniform(-1, 1),
            lambda: any_size(-60, 0),
            lambda: any_size(-1022, -60),
            lambda: any_size(4, 1023),
            tiny,
        )
        add("tanh", x, tanh)
        x = pick(
            lambda: rng.uniform(-40, 710),
            lambda: rng.uniform(-2, 2),
            lambda: any_size(-60, 0),
            lambda: any_size(-1022, -60),
            lambda: rng.uniform(709.7, 710),
            lambda: -abs(any_size(5, 1023)),
            tiny,
        )
        add("exp_m1", x, exp_m1)
        x = pick(
            lambda: rng.uniform(-1, 3),
            lambda: abs(any_size(-60, 1023)),
            lambda: any_size(-60, -1),
            lambda: any_size(-1022, -60),
            lambda: -1 + abs(any_size(-53, -1)),
            tiny,
        )
        add("ln_1p", x, ln_1p)
        x = pick(
            lambda: rng.uniform(-3, 3),
            lambda: any_size(-60, 0),
            lambda: any_size(-1022, -60),
            lambda: any_size(0, 40),
            lambda: any_size(40, 1023),
            tiny,
        )
        add("asinh", x, asinh)
        x = pick(
            lambda: rng.uniform(1, 3),
            lambda: 1 + 2.0**-52 * rng.randint(1, 2 ** rng.randint(1, 52)),
            lambda: abs(any_size(0, 40)),
            lambda: abs(any_size(40, 1023)),
        )
        add("acosh", x, acosh)
        x = pick(
            lambda: rng.uniform(-1, 1),
            lambda: any_size(-60, -1),
            lambda: any_size(-1022, -60),
            lambda: both(1 - 2.0**-53 * rng.randint(1, 2 ** rng.randint(1, 52))),
            tiny,
        )
        add("atanh", x, atanh)
    sys.stdout.write("\n".join(lines) + "\n")


main()
