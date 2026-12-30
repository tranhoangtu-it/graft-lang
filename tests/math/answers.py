"""Writes the answers in `answers.txt`: `python answers.py <cases per function> <seed>`.

Every line is `name x y answer`, the numbers as the 64 bits they are stored as. The
answers are worked out with 60 digits and more and then rounded once, so they are the
closest numbers there are.

`python answers.py 300 1 closest` writes `closest.txt`: more cases for the powers and
logarithms, which give the closest number in all of them.

`python answers.py 200 1 angles` writes `near_angles.txt`: large numbers beside a multiple of a
right angle, where little is left once the whole angles are taken away, and small ones around
the size below which the angle and its tangent are the same number.
"""

import random
import struct
import sys
from decimal import Decimal as D
from decimal import getcontext
from fractions import Fraction

getcontext().prec = 60
getcontext().Emax = 10**9
getcontext().Emin = -(10**9)
# Bits behind the point for whole angles, enough for the largest number, and for the
# part of one that is left.
BITS = 2400
REST = 260


def bits(x):
    return struct.unpack("<q", struct.pack("<d", x))[0]


def arctan_of_inverse(n, one):
    term = one // n
    total, k, sign = term, 1, -1
    while term:
        term //= n * n
        k += 2
        total += sign * (term // k)
        sign = -sign
    return total


ONE = 1 << (BITS + 32)
PI = (4 * (4 * arctan_of_inverse(5, ONE) - arctan_of_inverse(239, ONE))) >> 32
PI_DECIMAL = D(PI >> (BITS - REST)) / D(1 << REST)


def sin_cos(x):
    if abs(x) < 1e-20:
        return D(x) - D(x) ** 3 / 6, D(1) - D(x) ** 2 / 2
    f = Fraction(x)
    whole = (f.numerator << BITS) // f.denominator
    half = PI >> 1
    turns = (whole + (half >> 1)) // half
    r = (whole - turns * half) >> (BITS - REST)
    one = 1 << REST

    def series(term, k):
        total = term
        square = r * r >> REST
        while term:
            term = -(term * square >> REST) // ((k + 1) * (k + 2))
            k += 2
            total += term
        return total

    s, c = series(r, 1), series(one, 0)
    s, c = [(s, c), (c, -s), (-s, -c), (-c, s)][turns & 3]
    return D(s) / D(one), D(c) / D(one)


def atan(x):
    size = abs(x)
    is_steep = size > 1
    if is_steep:
        size = 1 / size
    halvings = 0
    while size > D("0.05"):
        size = size / (1 + (1 + size * size).sqrt())
        halvings += 1
    term = total = size
    n = 1
    while term and abs(term) > D("1e-62") * total:
        term = -term * size * size
        n += 2
        total += term / n
    total *= 2**halvings
    if is_steep:
        total = PI_DECIMAL / 2 - total
    return total if x > 0 else -total


def asin(x):
    if abs(x) == 1:
        return PI_DECIMAL / 2 * x
    return atan(x / ((1 - x) * (1 + x)).sqrt())


def acos(x):
    if abs(x) < D("0.9"):
        return PI_DECIMAL / 2 - asin(x)
    small = asin(((1 - x) * (1 + x)).sqrt())
    return small if x > 0 else PI_DECIMAL - small


def atan2(y, x):
    angle = atan(y / x)
    if x < 0:
        angle += PI_DECIMAL if y >= 0 else -PI_DECIMAL
    return angle


def main():
    count, rng = int(sys.argv[1]), random.Random(int(sys.argv[2]))
    lines = []

    def add(name, x, y, answer):
        lines.append(f"{name} {bits(x)} {bits(y)} {bits(float(answer))}")

    def any_size(low, high):
        """A number between two powers of ten, of either sign."""
        power = rng.randint(int(low * 3.32), int(high * 3.32))
        return rng.choice([-1, 1]) * rng.uniform(1, 2) * 2.0**power

    def near_one(closest):
        return 1.0 + rng.choice([-1, 1]) * 2.0 ** -rng.randint(1, closest)

    def pick(*ways):
        return rng.choice(ways)()

    def power():
        x = pick(
            lambda: abs(any_size(-300, 300)),
            lambda: rng.uniform(0.1, 10),
            lambda: near_one(45),
            lambda: float(rng.randint(2, 50)),
        )
        most = 709 / abs(float(D(x).ln()))
        y = pick(
            lambda: rng.uniform(-most, most),
            lambda: float(rng.randint(-20, 20)),
            lambda: rng.choice([0.5, 1 / 3, -0.5]),
        )
        if abs(y) <= most:
            add("pow", x, y, (D(y) * D(x).ln()).exp())

    if sys.argv[3:] == ["angles"]:
        for _ in range(count):
            x = float(D(rng.randint(2**20, 2 ** rng.randint(21, 48))) * PI_DECIMAL / 2)
            s, c = sin_cos(x)
            add("sin", x, 0.0, s)
            add("cos", x, 0.0, c)
            add("tan", x, 0.0, s / c)
            x = rng.uniform(1, 2) * 2.0 ** rng.randint(-32, -16)
            s, c = sin_cos(x)
            add("tan", x, 0.0, s / c)
            y = rng.uniform(1, 2) * 2.0 ** rng.randint(-20, 20)
            add("atan2", x * y, y, atan(D(x * y) / D(y)))
        sys.stdout.write("\n".join(lines) + "\n")
        return

    if sys.argv[3:] == ["closest"]:
        for _ in range(count):
            x = pick(lambda: rng.uniform(-745, 709), lambda: rng.uniform(-2, 2), lambda: any_size(-20, 0))
            add("exp", x, 0.0, D(x).exp())
            x = pick(lambda: rng.uniform(-1074, 1023), lambda: rng.uniform(-2, 2), lambda: any_size(-20, 0))
            add("exp2", x, 0.0, (D(x) * D(2).ln()).exp())
            x = pick(
                lambda: abs(any_size(-307, 307)),
                lambda: near_one(50),
                lambda: rng.uniform(0.5, 3),
                lambda: 5e-324 * rng.randint(1, 2**50),
            )
            add("ln", x, 0.0, D(x).ln())
            add("log2", x, 0.0, D(x).ln() / D(2).ln())
            add("log10", x, 0.0, D(x).log10())
            x = pick(lambda: any_size(-307, 307), lambda: rng.uniform(-30, 30), lambda: 5e-324 * rng.randint(1, 2**50))
            root = abs(D(x)) ** (D(1) / 3)
            add("cbrt", x, 0.0, root if x > 0 else -root)
            power()
        sys.stdout.write("\n".join(lines) + "\n")
        return

    for _ in range(count):
        x = pick(lambda: rng.uniform(-745, 709), lambda: rng.uniform(-2, 2), lambda: any_size(-20, 0))
        add("exp", x, 0.0, D(x).exp())

        x = pick(
            lambda: abs(any_size(-307, 307)),
            lambda: near_one(50),
            lambda: rng.uniform(0.5, 3),
            lambda: 5e-324 * rng.randint(1, 2**50),
        )
        add("ln", x, 0.0, D(x).ln())
        add("log2", x, 0.0, D(x).ln() / D(2).ln())
        add("log10", x, 0.0, D(x).log10())

        x = pick(
            lambda: rng.uniform(-10, 10),
            lambda: rng.uniform(-1e6, 1e6),
            lambda: float(rng.randint(1, 10**6)) * 1.5707963267948966,
            lambda: any_size(-300, 0),
            lambda: any_size(6, 307),
        )
        s, c = sin_cos(x)
        add("sin", x, 0.0, s)
        add("cos", x, 0.0, c)
        add("tan", x, 0.0, s / c)

        x = pick(lambda: any_size(-300, 300), lambda: rng.uniform(-5, 5))
        add("atan", x, 0.0, atan(D(x)))
        y, x = any_size(-3, 3), any_size(-3, 3)
        add("atan2", y, x, atan2(D(y), D(x)))

        x = pick(lambda: rng.uniform(-1, 1), lambda: any_size(-30, -1), lambda: near_one(50))
        if abs(x) <= 1:
            add("asin", x, 0.0, asin(D(x)))
            add("acos", x, 0.0, acos(D(x)))

        power()
    sys.stdout.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
