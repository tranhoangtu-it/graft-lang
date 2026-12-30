"""Writes `short.txt`: `python short.py <cases per function> <seed> > short.txt`.

Every line is `name x y z answer` for a function of `f32`, the numbers as the 32 bits they
are stored as. The answers are worked out with 60 digits and more and rounded once, so
they are the closest numbers there are.
"""

import math
import random
import struct
import sys
from decimal import ROUND_HALF_EVEN
from decimal import Decimal as D

from answers import acos, asin, atan, atan2, sin_cos

LN2, LN10 = D(2).ln(), D(10).ln()
GREATEST = (2 - 2.0**-23) * 2.0**127


def bits(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def of_bits(b):
    return struct.unpack("<f", struct.pack("<I", b))[0]


def rounded(answer):
    """The closest `f32`, and an even one from the middle."""
    power = math.frexp(float(answer))[1] - 1
    step = D(2) ** (max(power, -126) - 23)
    value = float((answer / step).to_integral_value(ROUND_HALF_EVEN) * step)
    if abs(value) > GREATEST:
        return math.copysign(math.inf, value)
    return math.copysign(value, answer)


def root(x):
    size = (abs(x).ln() / 3).exp()
    return size if x > 0 else -size


OF_ONE = {
    "exp": (lambda x: x.exp(), (-104, 89)),
    "exp2": (lambda x: (x * LN2).exp(), (-151, 129)),
    "ln": (lambda x: x.ln(), None),
    "log2": (lambda x: x.ln() / LN2, None),
    "log10": (lambda x: x.ln() / LN10, None),
    "sqrt": (lambda x: x.sqrt(), None),
    "cbrt": (root, (-1000, 1000)),
    "sin": (lambda x: sin_cos(float(x))[0], (-1000, 1000)),
    "cos": (lambda x: sin_cos(float(x))[1], (-1000, 1000)),
    "tan": (lambda x: sin_cos(float(x))[0] / sin_cos(float(x))[1], (-1000, 1000)),
    "asin": (asin, (-1, 1)),
    "acos": (acos, (-1, 1)),
    "atan": (atan, (-10, 10)),
}


def main():
    count, rng = int(sys.argv[1]), random.Random(int(sys.argv[2]))

    def add(name, numbers, answer):
        numbers = numbers + [0.0] * (3 - len(numbers))
        print(name, *map(bits, numbers), bits(rounded(answer)))

    def any_size():
        """A number of any size, also one without a full exponent, of either sign."""
        while True:
            x = of_bits(rng.getrandbits(32))
            if math.isfinite(x) and x != 0:
                return x

    def within(low, high):
        return of_bits(bits(rng.uniform(low, high)))

    for _ in range(count):
        for name, (function, limits) in OF_ONE.items():
            x = any_size() if rng.random() < 0.4 else within(*(limits or (0.01, 10)))
            if limits is None:
                x = abs(x)
            if name in ("exp", "exp2") and abs(x) > 200 or name in ("asin", "acos") and abs(x) > 1:
                x = 1 / x
            x = of_bits(bits(x))
            if x != 0:
                add(name, [x], function(D(x)))

        near = rng.random() < 0.5
        x, y, z = (within(-10, 10) if near else any_size() for _ in range(3))
        if x and y:
            add("atan2", [x, y], atan2(D(x), D(y)))
            add("hypot", [x, y], (D(x) * D(x) + D(y) * D(y)).sqrt())
        if D(x) * D(y) + D(z):
            add("mul_add", [x, y, z], D(x) * D(y) + D(z))
        # A product of 25 bits, in the middle between two numbers, and a rest far below.
        odd = float(rng.randint(2**23 // 3 + 1, 2**24 // 3 - 1) * 2 + 1)
        rest = of_bits(bits(rng.choice([-1, 1]) * rng.uniform(1, 2) * 2.0 ** rng.randint(-120, -32)))
        add("mul_add", [3.0, odd, rest], 3 * D(odd) + D(rest))

        x, y = abs(any_size()) if rng.random() < 0.4 else within(0.01, 100), within(-8, 8)
        add("powf", [x, y], (D(x).ln() * D(y)).exp())


main()
