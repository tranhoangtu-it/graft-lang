"""Prints the table `__ANGLES` of `src/prelude/math.gft`: `python tools/angle_tables.py`.

For each of the tangents 0, 1/32, ..., 1 it gives the angle as the closest number there
is and what that number lacks, both as the 64 bits they are stored as. The angles are
worked out with 70 digits.
"""

import struct
from decimal import Decimal as D
from decimal import getcontext

getcontext().prec = 70
STEPS = 32


def atan(x):
    """The angle of a tangent from 0 to 1: halved until its series ends quickly."""
    halvings = 0
    while x > D("0.01"):
        x = x / (1 + (1 + x * x).sqrt())
        halvings += 1
    term = total = x
    n = 1
    while abs(term) > D("1e-75"):
        term = -term * x * x
        n += 2
        total += term / n
    return total * 2**halvings


def bits(x):
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def main():
    lines = []
    for i in range(STEPS + 1):
        angle = atan(D(i) / STEPS)
        high = float(angle)
        low = float(angle - D(high))
        lines.append(f"0x{bits(high):016X}, 0x{bits(low):016X},")
    for at in range(0, len(lines), 2):
        print("    " + " ".join(lines[at : at + 2]))


main()
