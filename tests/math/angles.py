"""Writes `angles.txt`: `python angles.py <cases> <seed> > angles.txt`.

Every line is `name x y answer`, the numbers as the 64 bits they are stored as: `atan2`
of `x` (the height) and `y` (the width), and `hypot` of both, over the whole range of
numbers and around the places where the library takes another way. The answers are
worked out with 60 digits and then rounded once, so they are the closest numbers there
are.
"""

import random
import struct
import sys
from decimal import Decimal as D
from decimal import getcontext

getcontext().prec = 60
getcontext().Emax = 10**9
getcontext().Emin = -(10**9)

PI = D("3.14159265358979323846264338327950288419716939937510582097494459230781640628620899")
LEAST = 5e-324
GREATEST = 1.7976931348623157e308


def bits(x):
    return struct.unpack("<q", struct.pack("<d", x))[0]


def rounded(answer):
    """The closest number, which is endless beyond the largest one."""
    try:
        return float(answer)
    except OverflowError:
        return float("inf")


def atan(x):
    """The angle of a positive tangent."""
    is_steep = x > 1
    if is_steep:
        x = 1 / x
    halvings = 0
    while x > D("0.05"):
        x = x / (1 + (1 + x * x).sqrt())
        halvings += 1
    term = total = x
    n = 1
    while term and abs(term) > D("1e-62") * total:
        term = -term * x * x
        n += 2
        total += term / n
    total *= 2**halvings
    return PI / 2 - total if is_steep else total


def atan2(y, x):
    angle = atan(abs(D(y)) / abs(D(x)))
    if x < 0:
        angle = PI - angle
    return angle if y > 0 else -angle


def hypot(x, y):
    return (D(x) * D(x) + D(y) * D(y)).sqrt()


def main():
    count, rng = int(sys.argv[1]), random.Random(int(sys.argv[2]))
    lines = []

    def sign():
        return rng.choice([-1, 1])

    def of_power(low, high):
        """A number between two powers of two, of either sign."""
        return sign() * rng.uniform(1, 2) * 2.0 ** rng.randint(low, high)

    def tiny():
        """A number without a full exponent."""
        return sign() * LEAST * rng.randint(1, 2**52)

    def beside(x, most):
        """A number a few places from `x`."""
        return struct.unpack("<d", struct.pack("<q", bits(x) + rng.randint(-most, most)))[0]

    def pair():
        """Two numbers that are related in one of the ways that matter."""
        way = rng.randrange(12)
        if way == 0:
            return of_power(-1022, 1023), of_power(-1022, 1023)
        if way == 1:
            return of_power(-3, 3), of_power(-3, 3)
        if way == 2:
            # A quotient at one of the tangents of the table, or in the middle of two.
            x = of_power(-40, 40)
            return beside(x * rng.randint(1, 64) / 64, 3), x
        if way == 3:
            # A quotient around the one below which the angle is the quotient.
            x = of_power(-300, 300)
            return x * rng.uniform(1, 2) * 2.0 ** rng.randint(-33, -27), x
        if way == 4:
            return tiny(), tiny()
        if way == 5:
            return tiny(), of_power(-1022, 1023)
        if way == 6:
            # Around the sizes from which on the numbers are made smaller or larger.
            x = sign() * beside(2.0 ** rng.choice([-500, -400, 500]), 2)
            return x * rng.uniform(0.01, 1), x
        if way == 7:
            x = of_power(500, 1023)
            return x * rng.uniform(0.001, 1), x
        if way == 8:
            x = of_power(-1022, -400)
            return x * rng.uniform(0.001, 1), x
        if way == 9:
            return sign() * rng.choice([GREATEST, LEAST, 2.2250738585072014e-308]), of_power(-1074, 1023)
        if way == 10:
            return rng.uniform(-10, 10), rng.uniform(-10, 10)
        x = of_power(-600, 600)
        return x * rng.uniform(0.9, 1.1), x

    for _ in range(count):
        y, x = pair()
        if rng.random() < 0.5:
            y, x = x, y
        if x == 0 or y == 0:
            continue
        lines.append(f"atan2 {bits(y)} {bits(x)} {bits(rounded(atan2(y, x)))}")
        lines.append(f"hypot {bits(y)} {bits(x)} {bits(rounded(hypot(y, x)))}")
    sys.stdout.write("\n".join(lines) + "\n")


main()
