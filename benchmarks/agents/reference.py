"""The answers to `problems.txt`, and the inputs the programs are judged with.

    python reference.py <folder>     # writes p1-01.in, p1-01.out, ..

The answers come from slow, plain ways or from Python's exact numbers wherever possible, not from
the methods a fast program needs. `selftest` compares them with even plainer ones.
"""

from __future__ import annotations

import itertools
import math
import random
import sys
from fractions import Fraction
from pathlib import Path

LIMIT = 10**9
sys.set_int_max_str_digits(0)


def p1(text: str) -> str:
    n = int(text)
    count = best = start = run = 0
    sums = [0]
    while len(sums) <= n:
        sums = [a + b for a in range(10) for b in sums] if len(sums) > 1 else list(range(10))
    for i in range(1, n + 1):
        if i % sums[i] == 0:
            count += 1
            run += 1
            if run > best:
                best, start = run, i - run + 1
        else:
            run = 0
    return f"{count} {best} {start}"


def p2(text: str) -> str:
    n, a, b, c, d = map(int, text.split())
    inside = [0] * (n + 1)
    for y in range(1, n + 1):
        inside[y] = (c * y - 1) // d - a * y // b
    for y in range(1, n + 1):
        if inside[y]:
            for z in range(2 * y, n + 1, y):
                inside[z] -= inside[y]
    return str(sum(inside))


def p3(text: str) -> str:
    head, *rest = text.strip().splitlines()
    k, n, m = map(int, head.split())
    c, a = (list(map(int, line.split())) for line in rest)

    def times(x: list[list[int]], y: list[list[int]]) -> list[list[int]]:
        return [[sum(p * q for p, q in zip(row, col)) % m for col in zip(*y)] for row in x]

    step = [c] + [[int(i == j) for j in range(k)] for i in range(k - 1)]
    power = [[int(i == j) % m for j in range(k)] for i in range(k)]
    e = n
    while e:
        if e & 1:
            power = times(power, step)
        step = times(step, step)
        e >>= 1
    return str(sum(p * q for p, q in zip(power[k - 1], reversed(a))) % m)


def is_prime(n: int) -> bool:
    if n < 2:
        return False
    small = (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37)
    if any(n % p == 0 for p in small):
        return n in small
    d, s = n - 1, 0
    while d % 2 == 0:
        d, s = d // 2, s + 1
    for a in small:
        x = pow(a, d, n)
        if x in (1, n - 1):
            continue
        for _ in range(s - 1):
            x = x * x % n
            if x == n - 1:
                break
        else:
            return False
    return True


def from_primes(primes: list[int]) -> tuple[int, str]:
    """A number and the line it should give, made from its factors: nothing to factorise."""
    assert all(is_prime(p) for p in primes)
    n = math.prod(primes)
    assert 2 <= n <= 4 * 10**18
    parts = [f"{p}^{primes.count(p)}" if primes.count(p) > 1 else str(p) for p in sorted(set(primes))]
    return n, f"{n} = " + " * ".join(parts)


def p5(text: str) -> str:
    total, f = 0, 1
    for i in range(1, int(text) + 1):
        f *= i
        total += f
    digits = str(total)
    return f"{len(digits)} {sum(map(int, digits))}"


def p6(text: str) -> str:
    points = [tuple(map(float, line.split())) for line in text.strip().splitlines()[1:]]
    # The centre by halving in x and, inside of that, in y: the largest distance is convex.
    def far(x: float, y: float) -> float:
        return max((x - p) ** 2 + (y - q) ** 2 for p, q in hull)

    def lowest(f, lo: float, hi: float) -> tuple[float, float]:
        for _ in range(90):
            a, b = lo + (hi - lo) / 3, hi - (hi - lo) / 3
            if f(a) <= f(b):
                hi = b
            else:
                lo = a
        return f((lo + hi) / 2), (lo + hi) / 2

    hull = corners(points)
    ys = [q for _, q in hull]
    xs = [p for p, _ in hull]
    best, _ = lowest(lambda x: lowest(lambda y: far(x, y), min(ys), max(ys))[0], min(xs), max(xs))
    return f"{math.sqrt(best):.6f}"


def corners(points: list) -> list:
    """The corners of the hull, which alone decide how large the circle is."""
    points = sorted(set(points))
    if len(points) < 3:
        return points

    def half(ps: list) -> list:
        out: list = []
        for p in ps:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    return half(points) + half(points[::-1])


def p7(text: str) -> str:
    rows = text.split()[2:]
    free = frozenset((r, c) for r, row in enumerate(rows) for c, x in enumerate(row) if x == ".")
    # Always cover the first free cell. What is left is the same for many ways.
    ways = {free: 1}
    total = 0
    while ways:
        after: dict[frozenset, int] = {}
        for left, n in ways.items():
            if not left:
                total += n
                continue
            r, c = min(left)
            for other in ((r, c + 1), (r + 1, c)):
                if other in left:
                    rest = left - {(r, c), other}
                    after[rest] = after.get(rest, 0) + n
        ways = after
    assert total < 2**63
    return str(total)


class Bad(Exception):
    pass


def p8_line(line: str) -> str:
    tokens, i = [], 0
    while i < len(line):
        if line[i].isdigit():
            j = i
            while j < len(line) and line[j].isdigit():
                j += 1
            tokens.append(int(line[i:j]))
            i = j
        elif line[i] in "+-*/()":
            tokens.append(line[i])
            i += 1
        elif line[i] == " ":
            i += 1
        else:
            return "syntax error"
    at = 0
    by_zero = False

    def take(what: str) -> bool:
        nonlocal at
        if at < len(tokens) and tokens[at] == what:
            at += 1
            return True
        return False

    def small(x: Fraction) -> Fraction:
        assert abs(x.numerator) < LIMIT and x.denominator < LIMIT, line
        return x

    def factor() -> Fraction:
        nonlocal at
        if take("-"):
            return -factor()
        if take("("):
            x = total()
            if not take(")"):
                raise Bad
            return x
        if at < len(tokens) and isinstance(tokens[at], int):
            at += 1
            return small(Fraction(tokens[at - 1]))
        raise Bad

    def term() -> Fraction:
        nonlocal by_zero
        x = factor()
        while True:
            if take("*"):
                x = small(x * factor())
            elif take("/"):
                y = factor()
                by_zero |= y == 0
                x = small(x / y) if y else Fraction(1)
            else:
                return x

    def total() -> Fraction:
        x = term()
        while True:
            if take("+"):
                x = small(x + term())
            elif take("-"):
                x = small(x - term())
            else:
                return x

    try:
        x = total()
        if at < len(tokens):
            raise Bad
    except Bad:
        return "syntax error"
    return "division by zero" if by_zero else str(x)


def p8(text: str) -> str:
    return "\n".join(p8_line(line) for line in text.splitlines())


def prime_near(n: int, rng: random.Random) -> int:
    n = rng.randrange(n, n + n // 50) | 1
    while not is_prime(n):
        n += 2
    return n


def expression(rng: random.Random, depth: int) -> str:
    if depth == 0 or rng.random() < 0.2:
        return str(rng.randrange(0, 13))
    shape = rng.randrange(10)
    if shape < 7:
        gap = rng.choice(["", " "])
        return expression(rng, depth - 1) + gap + rng.choice("+-*/") + gap + expression(rng, depth - 1)
    if shape < 9:
        return "(" + expression(rng, depth - 1) + ")"
    return "-" + rng.choice(["(" + expression(rng, depth - 1) + ")", str(rng.randrange(1, 9))])


def spoiled(rng: random.Random, line: str) -> str:
    at = rng.randrange(len(line) + 1)
    return line[:at] + rng.choice("+*/()x-") + line[at:]


def cases() -> dict[str, list[tuple[str, str]]]:
    rng = random.Random(20261229)
    out: dict[str, list[tuple[str, str]]] = {}
    out["p1"] = [(str(n), p1(str(n))) for n in (1, 9, 11, 20, 1000, 131071, 602102, 5000000)]

    texts = ["8 1 3 1 2", "1 0 1 1 1", "5 0 1 1 1", "2 1 3 2 3", "1000 1 7 1 6", "4999 333333 1000000 500001 1000000",
             "300000 2 5 3 7", "1000000 0 1 1 1", "1000000 999998 999999 999999 1000000"]
    out["p2"] = [(t, p2(t)) for t in texts]

    texts = ["2 10 1000\n1 1\n0 1", "1 0 1\n5\n7", "1 5 7\n-2\n3", "3 2 100\n1 2 3\n4 5 -6",
             "2 1000000000000000000 1999999973\n1 1\n0 1", "2 999999999999999999 2000000000\n-1000000000 999999999\n-1000000000 1000000000"]
    for k in (5, 12, 12):
        big = [rng.randrange(-10**9, 10**9 + 1) for _ in range(2 * k)]
        texts.append(f"{k} {rng.randrange(10**17, 10**18)} {rng.randrange(1_900_000_000, 2_000_000_000)}\n"
                     + " ".join(map(str, big[:k])) + "\n" + " ".join(map(str, big[k:])))
    out["p3"] = [(t, p3(t)) for t in texts]

    groups = [
        [[2, 2, 2, 3, 3, 5], [7], [2], [2, 3]],
        [[2] * 61, [3] * 38, [1000003, 1000003], [999983, 1000003, 1000003]],
        [[prime_near(3 * 10**18, rng)], [prime_near(10**18, rng)], [prime_near(2**31, rng)]],
        [[prime_near(10**9, rng), prime_near(2 * 10**9, rng)] for _ in range(4)],
        [[prime_near(1_900_000_000, rng)] * 2, [prime_near(1_400_000, rng)] * 3],
        [[prime_near(10**6, rng), prime_near(10**6, rng), prime_near(10**6, rng)] for _ in range(3)],
        [[2, 2, 3, prime_near(3 * 10**8, rng), prime_near(10**9, rng)] for _ in range(20)],
    ]
    out["p4"] = []
    for group in groups:
        lines = [from_primes(sorted(primes)) for primes in group]
        out["p4"].append(("\n".join(str(n) for n, _ in lines), "\n".join(line for _, line in lines)))

    out["p5"] = [(str(n), p5(str(n))) for n in (1, 2, 5, 13, 20, 21, 100, 777, 2000)]

    def points(ps: list) -> str:
        return f"{len(ps)}\n" + "\n".join(f"{x} {y}" for x, y in ps)

    around = [(round(5000 * math.cos(i), 3), round(5000 * math.sin(i), 3)) for i in range(2000)]
    texts = [points([(0, 0), (4, 0), (0, 3)]), points([(5, -7)]), points([(1, 1), (1, 1), (1, 1)]),
             points([(-3, 0), (3, 0)]), points([(i, 2 * i) for i in range(50)]),
             points([(0, 0), (10, 0), (5, 1), (5, -1)]), points([(-1.5, 2.25), (3.75, -0.5), (0.1, 9999.9)]),
             points([(rng.randrange(-10**4, 10**4), rng.randrange(-10**4, 10**4)) for _ in range(2000)]), points(around)]
    out["p6"] = [(t, p6(t)) for t in texts]

    def board(r: int, c: int, blocked: float) -> str:
        rows = ["".join("#" if rng.random() < blocked else "." for _ in range(c)) for _ in range(r)]
        return f"{r} {c}\n" + "\n".join(rows)

    texts = [board(2, 3, 0), "1 1\n.", "2 2\n##\n##", "1 12\n............", "3 3\n...\n.#.\n...", "3 3\n...\n...\n..#",
             board(8, 8, 0), board(12, 12, 0), board(11, 12, 0)]
    while len(texts) < 12:
        t = board(12, 11, 0.06)
        if p7(t) != "0":
            texts.append(t)
    out["p7"] = [(t, p7(t)) for t in texts]

    fixed = ["1/2 + 1/3", "(2 -", "1/(2-2)", "2 * -(1 - 3)", "--2", "1 - 2 - 3", "8 / 4 / 2", "2 + 3 * 4", "-3 * -3", "0/5",
             "5/0 +", "1 2", "()", "1 + + 2", "2 - -2", " 7 ", "((((9))))", "4 * (1/2 - 1/3) / 2", "-(1/2)", "3 $ 4", "+1", "1/3*3",
             "-2/4", "6/-4", "1/(1/0)", "0/0 )", "12/(3-3*1)", "999999999", "(1", "1)"]
    out["p8"] = [("\n".join(fixed), p8("\n".join(fixed)))]
    while len(out["p8"]) < 6:
        lines: list[str] = []
        while len(lines) < 100:
            line = expression(rng, 4)
            if rng.random() < 0.15:
                line = spoiled(rng, line)
            try:
                p8_line(line)
            except AssertionError:
                continue
            lines.append(line)
        out["p8"].append(("\n".join(lines), p8("\n".join(lines))))
    return out


def selftest() -> None:
    """Compares the answers with ones that follow the words of the problem."""
    for n in range(1, 200):
        fair = [i for i in range(1, n + 1) if i % sum(map(int, str(i))) == 0]
        runs = [(len(list(g)), None) for _, g in itertools.groupby(enumerate(fair), lambda x: x[1] - x[0])]
        got = p1(str(n)).split()
        assert int(got[0]) == len(fair) and int(got[1]) == max(r[0] for r in runs)
        s = int(got[2])
        assert all(i in fair for i in range(s, s + int(got[1])))
    rng = random.Random(1)
    for _ in range(300):
        n, b, d = rng.randrange(1, 40), rng.randrange(1, 30), rng.randrange(1, 30)
        a, c = rng.randrange(0, b + 1), rng.randrange(0, d + 1)
        if Fraction(a, b) >= Fraction(c, d):
            continue
        every = {Fraction(x, y) for y in range(1, n + 1) for x in range(0, y + 1)}
        want = sum(Fraction(a, b) < f < Fraction(c, d) for f in every)
        assert p2(f"{n} {a} {b} {c} {d}") == str(want)
    for _ in range(300):
        k, n, m = rng.randrange(1, 6), rng.randrange(0, 30), rng.randrange(1, 100)
        c, a = ([rng.randrange(-9, 10) for _ in range(k)] for _ in range(2))
        s = list(a)
        while len(s) <= n:
            s.append(sum(x * y for x, y in zip(c, reversed(s[-k:]))))
        assert p3(f"{k} {n} {m}\n{' '.join(map(str, c))}\n{' '.join(map(str, a))}") == str(s[n] % m)
    for _ in range(60):
        ps = [(rng.randrange(-9, 10), rng.randrange(-9, 10)) for _ in range(rng.randrange(1, 7))]
        best = min(r for r in circles(ps) if r is not None)
        got = float(p6(f"{len(ps)}\n" + "\n".join(f"{x} {y}" for x, y in ps)))
        assert abs(got - best) < 1e-5, (ps, got, best)
    for solve, text, want in ((p1, "20", "13 10 1"), (p2, "8 1 3 1 2", "3"), (p3, "2 10 1000\n1 1\n0 1", "55"),
                              (p5, "5", "3 9"), (p6, "3\n0 0\n4 0\n0 3", "2.500000"),
                              (p7, "2 3\n...\n...", "3"),
                              (p8, "1/2 + 1/3\n(2 -\n1/(2-2)", "5/6\nsyntax error\ndivision by zero")):
        assert solve(text) == want, (solve.__name__, solve(text))
    assert from_primes([2, 2, 2, 3, 3, 5]) == (360, "360 = 2^3 * 3^2 * 5")
    assert p7("8 8\n" + "\n".join(["." * 8] * 8)) == "12988816"
    for line, want in (("2 + 3 * 4", "14"), ("1 - 2 - 3", "-4"), ("8/4/2", "1"), ("-2/4", "-1/2"), ("5/0 +", "syntax error")):
        assert p8_line(line) == want


def circles(ps: list) -> list:
    """The radius of every circle through two or three points that holds all of them."""
    out = [0.0] if len(set(ps)) == 1 else []

    def holds(cx: float, cy: float, r: float) -> bool:
        return all(math.hypot(x - cx, y - cy) <= r + 1e-9 for x, y in ps)

    for a, b in itertools.combinations(ps, 2):
        cx, cy, r = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, math.dist(a, b) / 2
        out.append(r if holds(cx, cy, r) else None)
    for a, b, c in itertools.combinations(ps, 3):
        d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
        if d:
            sq = [p[0] ** 2 + p[1] ** 2 for p in (a, b, c)]
            cx = (sq[0] * (b[1] - c[1]) + sq[1] * (c[1] - a[1]) + sq[2] * (a[1] - b[1])) / d
            cy = (sq[0] * (c[0] - b[0]) + sq[1] * (a[0] - c[0]) + sq[2] * (b[0] - a[0])) / d
            r = math.dist((cx, cy), a)
            out.append(r if holds(cx, cy, r) else None)
    return out


def main() -> None:
    selftest()
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, all_cases in cases().items():
        for i, (text, answer) in enumerate(all_cases, 1):
            (folder / f"{name}-{i:02}.in").write_text(text + "\n", encoding="utf-8", newline="\n")
            (folder / f"{name}-{i:02}.out").write_text(answer + "\n", encoding="utf-8", newline="\n")
        print(name, len(all_cases))


if __name__ == "__main__":
    main()
