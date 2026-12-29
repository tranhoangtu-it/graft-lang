"""Prints the tables and constants of `src/prelude/pow.gft`.

    python tools/pow_tables.py > tables.txt

Put what it prints in place of the constants in that file, and the numbers it names in
the comments into the code that uses them. Everything is worked out with fractions and
with 80 decimal digits and then rounded once, so each number is the closest one there
is. The script also checks what the code relies on and stops if one of it does not hold.
`tests/math.rs` compares what the functions give with answers of 60 digits.

The scheme is the one of the `pow` in ARM's optimized routines: a logarithm from a table
of 128 numbers `c` such that `z / c - 1` is small and has no rounding in it, and a power
of e from a table of `2^(j/128)`.
"""

import struct
from decimal import Decimal, getcontext
from fractions import Fraction

getcontext().prec = 80

# Both tables have this many entries.
N = 128
# The numbers a logarithm is taken of are 2^k times one from here to twice this, as
# bits: 0.7055. It is chosen so that the interval around 1 gets `c = 1`.
FIRST = 0x3FE6955500000000
# The bits a number needs below these to be exact times another one of 26 bits.
SHORT = 26


def bits(x):
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def number(word):
    return struct.unpack("<d", struct.pack("<Q", word))[0]


def decimal(q):
    return Decimal(q.numerator) / Decimal(q.denominator)


def ln(q):
    return Fraction(decimal(Fraction(q)).ln())


def exp(q):
    return Fraction(decimal(Fraction(q)).exp())


def closest(q):
    """The double closest to a fraction."""
    return float(Fraction(q))


def on_grid(q, step_bits):
    """The multiple of 2^-step_bits closest to a fraction."""
    return Fraction(round(Fraction(q) * 2**step_bits), 2**step_bits)


def short(q):
    """A fraction with only its first 26 bits."""
    q = Fraction(q)
    power = 0
    while abs(q) * 2**power < 2 ** (SHORT - 1):
        power += 1
    return on_grid(q, power)


def two_parts(q):
    """A number as one of 26 bits and a double for the rest."""
    first = short(q)
    return closest(first), closest(Fraction(q) - first)


def words(name, values, per_line):
    print(f"const {name}: vec<i64> = [")
    for at in range(0, len(values), per_line):
        line = ", ".join(f"0x{bits(v):016X}" for v in values[at : at + per_line])
        print(f"    {line},")
    print("];")


def constant(name, value, why):
    print(f"// {why}")
    print(f"const {name}: f64 = {value!r};")


def logarithm_table():
    """For each of the 128 parts of the numbers from 0.7055 to 1.411: 1/c, and ln c as
    a multiple of 2^-43 and what that lacks."""
    values = []
    most = Fraction(0)
    for i in range(N):
        low = Fraction(number(FIRST + (i << 45)))
        high = Fraction(number(FIRST + ((i + 1) << 45)))
        center = (low + high) / 2
        # 1/c has 8 bits behind the point at most, and 7 where z is below 1 and has
        # one bit more itself. So z / c - 1 is a multiple of 2^-60 below 2^-7.
        if center < 1:
            inverse = Fraction(round(N / center), N)
        else:
            inverse = Fraction(round(2 * N / center), 2 * N)
        exact = ln(1 / inverse)
        main = on_grid(exact, 43)
        values += [closest(inverse), closest(main), closest(exact - main)]
        assert Fraction(closest(inverse)) == inverse and Fraction(closest(main)) == main
        for z in (low, high):
            most = max(most, abs(z * inverse - 1))
            assert abs(z * inverse - 1) < Fraction(1, N)
    one = (bits(1.0) - FIRST) >> 45
    assert values[3 * one : 3 * one + 3] == [1.0, 0.0, 0.0], "1 must have c = 1"
    return values, most


def power_table():
    """2^(j/128) as the closest double, with j << 45 taken from its bits so that adding
    n << 45 gives 2^(n/128), and before it what the double lacks, as a part of itself."""
    values = []
    for j in range(N):
        exact = exp(ln(2) * j / N)
        scale = closest(exact)
        tail = closest(exact / Fraction(scale) - 1)
        values += [tail, number(bits(scale) - (j << 45))]
    return values


def check_series(most, terms, wanted_bits):
    """ln(1 + r) = r - r^2/2 + r^3/3 ... is cut after r^terms. What is left out is less
    than the next term, as a part of r."""
    left_out = most**terms / (terms + 1)
    assert left_out < Fraction(1, 2**wanted_bits), float(left_out)
    return left_out


def main():
    table, most = logarithm_table()
    print("// ---- from tools/pow_tables.py ----")
    print(f"// |z / c - 1| is at most {float(most):.6f}.")
    left_out = check_series(most, 10, 75)
    print(f"// Cut after r^10, the series lacks at most {float(left_out):.2e} of r.")
    # e^r - 1 - r is cut after r^7 for an r of at most ln 2 / 256 and a little.
    reach = Fraction(28, 10000)
    assert ln(2) / (2 * N) < reach
    lacks = reach**8 / 40320 * 2
    assert lacks < Fraction(1, 2**80)
    print(f"// Cut after r^7, e^r lacks at most {float(lacks):.2e} for |r| < {float(reach)}.")
    print()

    ln2 = ln(2)
    high = on_grid(ln2, 42)
    constant("__LN2_HIGH", closest(high), "ln 2 as a multiple of 2^-42, so that 1100 times it is exact, and the rest.")
    print(f"const __LN2_LOW: f64 = {closest(ln2 - high)!r};")
    assert Fraction(closest(high)) == high
    print()
    step = ln2 / N
    step_high = on_grid(step, 42)
    constant("__STEPS", closest(1 / step), "128 / ln 2, and ln 2 / 128 as a multiple of 2^-42 and the rest.")
    print(f"const __STEP_HIGH: f64 = {closest(step_high)!r};")
    print(f"const __STEP_LOW: f64 = {closest(step - step_high)!r};")
    assert Fraction(closest(step_high)) == step_high
    # 2^18 steps times the high part have 53 bits.
    assert step_high * 2**42 < 2**35
    print()
    for name, value, why in [
        ("__LN2", ln2, "ln 2"),
        ("__PER_LN2", 1 / ln2, "1 / ln 2"),
        ("__PER_LN10", 1 / ln(10), "1 / ln 10"),
        ("__THIRD", Fraction(1, 3), "1 / 3"),
    ]:
        first, rest = two_parts(value)
        constant(f"{name}_FIRST", first, f"{why} with 26 bits, and the rest.")
        print(f"const {name}_REST: f64 = {rest!r};")
        assert abs(Fraction(first) + Fraction(rest) - value) < abs(value) / 2**78
        print()

    print("// 1/c, ln c as a multiple of 2^-43, and what that lacks, for each of 128 parts.")
    words("__LN_TABLE", table, 3)
    print()
    print("// What 2^(j/128) lacks as a part of itself, and its bits less j << 45.")
    words("__EXP_TABLE", power_table(), 4)


main()
