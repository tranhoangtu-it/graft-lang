"""Hidden tests for `problems.txt`.

    python reference.py <folder>     # writes p1-01.in, p1-01.out, ..

`p1` .. `p8` give the reference answers. `plain1` .. `plain8` solve the same problems again in
a simpler and independent way; `selftest` compares the two on random inputs and checks the
examples. Every function takes the whole input and returns the whole output.
"""

from __future__ import annotations

import heapq
import json
import random
import sys
from bisect import bisect_left, bisect_right
from pathlib import Path

LOWER = "abcdefghijklmnopqrstuvwxyz"
UPPER = LOWER.upper()
DIGITS = "0123456789"


def lines_of(text: str) -> list[str]:
    return text.split("\n")[:-1] if text else []


def join(out: list[str]) -> str:
    return "".join(line + "\n" for line in out)


def word(rng: random.Random, letters: str, lo: int, hi: int) -> str:
    return "".join(rng.choice(letters) for _ in range(rng.randint(lo, hi)))


def names(rng: random.Random, count: int, letters: str = LOWER, lo: int = 1, hi: int = 8) -> list[str]:
    seen: dict[str, None] = {}
    while len(seen) < count:
        seen[word(rng, letters, lo, hi)] = None
    return list(seen)


# ---------------------------------------------------------------- p1

def p1(text: str) -> str:
    first, *rest = lines_of(text)
    G, F, H, D = map(int, first.split())
    inside: dict[str, int] = {}
    out, total = [], 0
    for k, line in enumerate(rest, 1):
        t, what, plate = line.split()
        t = int(t)
        if (what == "in") == (plate in inside):
            out.append(f"error {k}")
        elif what == "in":
            inside[plate] = t
        else:
            stay = t - inside.pop(plate)
            fee = 0
            if stay > G:
                days, r = divmod(stay, 1440)
                c = 0 if r == 0 else F if r <= 60 else F + H * ((r - 31) // 30)
                fee = days * D + min(D, c)
            total += fee
            out.append(f"{plate} {stay} {fee}")
    out += [f"total {total}", f"inside {len(inside)}"]
    out += [f"{p} {inside[p]}" for p in sorted(inside)]
    return join(out)


def plain1(text: str) -> str:
    first, *rest = lines_of(text)
    G, F, H, D = map(int, first.split())
    rows = [line.split() for line in rest]

    def entry(upto: int, plate: str):
        since = None
        for t, what, p in rows[:upto]:
            if p == plate:
                if what == "in" and since is None:
                    since = int(t)
                elif what == "out":
                    since = None
        return since

    out, total = [], 0
    for k, (t, what, p) in enumerate(rows):
        since = entry(k, p)
        if (what == "in") != (since is None):
            out.append(f"error {k + 1}")
        elif what == "out":
            stay = int(t) - since
            fee, left = 0, stay if stay > G else 0
            while left >= 1440:
                fee, left = fee + D, left - 1440
            if left:
                c, covered = F, 60
                while covered < left:
                    c, covered = c + H, covered + 30
                fee += min(c, D)
            total += fee
            out.append(f"{p} {stay} {fee}")
    still = sorted((p, entry(len(rows), p)) for p in {r[2] for r in rows})
    still = [(p, u) for p, u in still if u is not None]
    out += [f"total {total}", f"inside {len(still)}"] + [f"{p} {u}" for p, u in still]
    return join(out)


def rand1(rng, n, plates, span, big=False):
    G = rng.choice([0, 10, 60, rng.randint(0, 60)])
    hi = 1000000 if big else 500
    F, H, D = rng.randint(0, hi), rng.randint(0, hi), rng.randint(1, hi)
    ps = names(rng, plates, UPPER + DIGITS, 1, 8)
    times = sorted(rng.randint(0, span) for _ in range(n))
    inside: set[str] = set()
    rows = []
    for t in times:
        p = rng.choice(ps)
        what = "out" if p in inside else "in"
        if rng.random() < 0.15:
            what = "in" if what == "out" else "out"
        elif what == "in":
            inside.add(p)
        else:
            inside.discard(p)
        rows.append(f"{t} {what} {p}")
    return join([f"{G} {F} {H} {D}"] + rows)


def tests1(rng):
    edges = ["10 100 50 400"]
    t = 0
    for stay in [0, 9, 10, 11, 59, 60, 61, 90, 91, 120, 121, 1439, 1440, 1441, 1450, 1500, 1501, 2880, 2881]:
        edges += [f"{t} in X", f"{t + stay} out X"]
        t += stay
    return [
        "0 5 5 5\n",
        "0 0 0 1\n7 out A\n7 in A\n7 out A\n7 out A\n",
        join(edges),
        "60 1000 0 1\n0 in A\n60 out A\n60 in A\n121 out A\n",
        "0 1000000 1000000 1000000\n0 in Z\n1000000000 out Z\n",
        rand1(rng, 40, 5, 500),
        rand1(rng, 200, 10, 20000),
        rand1(rng, 2000, 100, 100000),
        rand1(rng, 100000, 500, 1000000000, True),
        rand1(rng, 100000, 60000, 1000000000, True),
    ]


# ---------------------------------------------------------------- p2

def p2(text: str) -> str:
    first, *grid = lines_of(text)
    R, C = map(int, first.split())
    across, down, twice = [], [], {}
    number, single = 0, 0
    for r in range(R):
        for c in range(C):
            if grid[r][c] == "#":
                continue
            left = c > 0 and grid[r][c - 1] != "#"
            right = c + 1 < C and grid[r][c + 1] != "#"
            up = r > 0 and grid[r - 1][c] != "#"
            below = r + 1 < R and grid[r + 1][c] != "#"
            if not (left or right or up or below):
                single += 1
            a, d = not left and right, not up and below
            if a or d:
                number += 1
            if a:
                e = grid[r].find("#", c)
                w = grid[r][c:e if e >= 0 else C]
                across.append(f"{number} {w}")
                twice[w] = twice.get(w, 0) + 1
            if d:
                k = r
                while k < R and grid[k][c] != "#":
                    k += 1
                w = "".join(grid[i][c] for i in range(r, k))
                down.append(f"{number} {w}")
                twice[w] = twice.get(w, 0) + 1
    out = ["across", *across, "down", *down, f"single {single}"]
    out += [f"twice {w} {m}" for w, m in sorted(twice.items()) if m > 1]
    return join(out)


def plain2(text: str) -> str:
    first, *grid = lines_of(text)
    R, C = map(int, first.split())

    def runs(rows):
        found = []
        for i, row in enumerate(rows):
            j = 0
            for piece in row.split("#"):
                if len(piece) > 1:
                    found.append((i, j, piece))
                j += len(piece) + 1
        return found

    across = {(r, c): w for r, c, w in runs(grid)}
    down = {(r, c): w for c, r, w in runs(["".join(col) for col in zip(*grid)])}
    num = {cell: i for i, cell in enumerate(sorted(set(across) | set(down)), 1)}
    used = {(r, c + i) for (r, c), w in across.items() for i in range(len(w))}
    used |= {(r + i, c) for (r, c), w in down.items() for i in range(len(w))}
    white = sum(ch != "#" for row in grid for ch in row)
    words = list(across.values()) + list(down.values())
    out = ["across"] + [f"{num[k]} {across[k]}" for k in sorted(across)]
    out += ["down"] + [f"{num[k]} {down[k]}" for k in sorted(down)]
    out += [f"single {white - len(used)}"]
    out += [f"twice {w} {words.count(w)}" for w in sorted(set(words)) if words.count(w) > 1]
    return join(out)


def rand2(rng, R, C, black, letters):
    return join([f"{R} {C}"] + ["".join("#" if rng.random() < black else rng.choice(letters) for _ in range(C)) for _ in range(R)])


def tests2(rng):
    return [
        "1 1\nA\n",
        "1 1\n#\n",
        "1 7\nAB#AB#C\n",
        "5 1\nA\nB\n#\nA\nB\n",
        join(["5 5"] + ["".join("#" if (r + c) % 2 else "Q" for c in range(5)) for r in range(5)]),
        join(["200 200"] + ["A" * 200] * 200),
        rand2(rng, 9, 9, 0.25, "AB"),
        rand2(rng, 15, 15, 0.2, UPPER),
        rand2(rng, 200, 200, 0.33, "AB"),
        rand2(rng, 200, 200, 0.08, UPPER),
    ]


# ---------------------------------------------------------------- p3

def address(s: str) -> int:
    a, b, c, d = map(int, s.split("."))
    return a << 24 | b << 16 | c << 8 | d


def rule(line: str):
    act, proto, src, dst, ports = line.split()

    def net(s):
        if s == "any":
            return 0, 0
        a, n = s.split("/")
        mask = (0xFFFFFFFF << (32 - int(n))) & 0xFFFFFFFF
        return mask, address(a) & mask

    if ports == "any":
        lo, hi = 0, 65535
    else:
        lo, hi = int(ports.split("-")[0]), int(ports.split("-")[-1])
    return act, proto, net(src), net(dst), lo, hi


def p3(text: str) -> str:
    first, *rest = lines_of(text)
    R, P, default = first.split()
    R = int(R)
    rules = [rule(x) for x in rest[:R]]
    hits = [0] * R
    table = {
        pr: [(i, sm, sv, dm, dv, lo, hi) for i, (_, q, (sm, sv), (dm, dv), lo, hi) in enumerate(rules) if q in (pr, "any")]
        for pr in ("tcp", "udp")
    }
    out = []
    for line in rest[R:]:
        pr, s, d, port = line.split()
        s, d, port = address(s), address(d), int(port)
        for i, sm, sv, dm, dv, lo, hi in table[pr]:
            if lo <= port <= hi and s & sm == sv and d & dm == dv:
                hits[i] += 1
                out.append(f"{rules[i][0]} {i + 1}")
                break
        else:
            out.append(f"{default} default")
    for j, (_, pj, sj, dj, lj, hj) in enumerate(rules):
        line = f"rule {j + 1} hits {hits[j]}"
        for i in range(j):
            _, pi, si, di, li, hi = rules[i]
            if (pi in ("any", pj) and li <= lj and hj <= hi
                    and all(a[0] & b[0] == a[0] and b[1] & a[0] == a[1] for a, b in ((si, sj), (di, dj)))):
                line += f" covered {i + 1}"
                break
        out.append(line)
    return join(out)


def plain3(text: str) -> str:
    """Works with intervals of addresses instead of bit masks."""
    first, *rest = lines_of(text)
    R, P, default = first.split()
    R = int(R)

    def span(s):
        if s == "any":
            return 0, 2**32 - 1
        a, n = s.split("/")
        size = 2 ** (32 - int(n))
        base = address(a) // size * size
        return base, base + size - 1

    rules = []
    for line in rest[:R]:
        act, proto, src, dst, ports = line.split()
        pr = (0, 1) if proto == "any" else ((0, 0) if proto == "tcp" else (1, 1))
        pt = (0, 65535) if ports == "any" else (int(ports.split("-")[0]), int(ports.split("-")[-1]))
        rules.append((act, [pr, span(src), span(dst), pt]))
    out, hits = [], [0] * R
    for line in rest[R:]:
        pr, s, d, port = line.split()
        point = [0 if pr == "tcp" else 1, address(s), address(d), int(port)]
        found = [i for i, (_, box) in enumerate(rules) if all(lo <= v <= hi for v, (lo, hi) in zip(point, box))]
        if found:
            hits[found[0]] += 1
            out.append(f"{rules[found[0]][0]} {found[0] + 1}")
        else:
            out.append(f"{default} default")
    for j in range(R):
        by = [i + 1 for i in range(j) if all(a <= c and d <= b for (a, b), (c, d) in zip(rules[i][1], rules[j][1]))]
        out.append(f"rule {j + 1} hits {hits[j]}" + (f" covered {by[0]}" if by else ""))
    return join(out)


def dotted(x: int) -> str:
    return f"{x >> 24 & 255}.{x >> 16 & 255}.{x >> 8 & 255}.{x & 255}"


def rand3(rng, R, P, narrow=False, lengths=(0, 1, 7, 8, 15, 16, 24, 31, 32)):
    bases = [rng.getrandbits(32) for _ in range(4)] + [0, 0xFFFFFFFF, 0x80000000]

    def addr():
        x = rng.choice(bases)
        if rng.random() < 0.6:
            x ^= rng.getrandbits(rng.choice([1, 2, 8, 16, 25]))
        return x

    def net():
        if rng.random() < 0.2 and not narrow:
            return "any"
        return f"{dotted(addr())}/{rng.choice(lengths)}"

    ps = [0, 22, 53, 80, 81, 443, 1000, 65535]

    def ports():
        k = rng.random()
        if k < 0.25 and not narrow:
            return "any"
        a, b = sorted((rng.choice(ps), rng.choice(ps)))
        return str(a) if k < 0.6 else f"{a}-{b}"

    rows = [f"{R} {P} {rng.choice(['allow', 'deny'])}"]
    for _ in range(R):
        rows.append(f"{rng.choice(['allow', 'deny'])} {rng.choice(['tcp', 'udp', 'any'])} {net()} {net()} {ports()}")
    for _ in range(P):
        rows.append(f"{rng.choice(['tcp', 'udp'])} {dotted(addr())} {dotted(addr())} {rng.choice(ps + [rng.randint(0, 65535)])}")
    return join(rows)


def tests3(rng):
    return [
        "0 0 allow\n",
        "0 3 deny\ntcp 1.2.3.4 5.6.7.8 0\nudp 0.0.0.0 255.255.255.255 65535\ntcp 0.0.0.0 0.0.0.0 1\n",
        join(["5 0 allow", "deny any 0.0.0.0/0 any 0-65535", "allow any any 9.9.9.9/0 any",
              "allow tcp any any any", "deny udp 255.255.255.255/32 128.0.0.1/1 65535", "allow any any any any"]),
        join(["4 2 deny", "allow tcp any any 0-10", "allow tcp any any 11-20", "allow tcp any any 0-20",
              "allow any any any 0-20", "tcp 1.1.1.1 2.2.2.2 11", "udp 1.1.1.1 2.2.2.2 11"]),
        rand3(rng, 8, 40),
        rand3(rng, 30, 300),
        rand3(rng, 200, 1000),
        rand3(rng, 200, 100000),
        rand3(rng, 200, 100000, narrow=True, lengths=(24, 31, 32)),
        rand3(rng, 1, 100000),
    ]


# ---------------------------------------------------------------- p4

def read4(text: str):
    first, *rest = lines_of(text)
    R, S, O = map(int, first.split())
    recipes, stock, order = {}, {}, {}
    for line in rest[:R]:
        f = line.split()
        recipes[f[0]] = (int(f[1]), [(f[i + 1], int(f[i])) for i in range(3, len(f), 2)])
    for line in rest[R:R + S]:
        n, q = line.split()
        stock[n] = int(q)
    for line in rest[R + S:]:
        n, q = line.split()
        order[n] = order.get(n, 0) + int(q)
    return recipes, stock, order


def p4(text: str) -> str:
    recipes, stock, order = read4(text)
    items = set(recipes) | set(stock) | set(order)
    for _, parts in recipes.values():
        items.update(i for i, _ in parts)
    users = dict.fromkeys(items, 0)
    for _, parts in recipes.values():
        for i, _ in parts:
            users[i] += 1
    demand = {i: order.get(i, 0) for i in items}
    runs, need = {}, {}
    todo = [i for i in items if not users[i]]
    done = 0
    while todo:
        x = todo.pop()
        done += 1
        need[x] = max(0, demand[x] - stock.get(x, 0))
        assert demand[x] <= 10**18
        if x in recipes:
            y, parts = recipes[x]
            runs[x] = (need[x] + y - 1) // y
            assert runs[x] * y <= 10**18
            for i, q in parts:
                demand[i] += runs[x] * q
                users[i] -= 1
                if not users[i]:
                    todo.append(i)
    assert done == len(items)
    out = [f"buy {i} {need[i]}" for i in sorted(items) if i not in recipes and need[i]]
    made = {i for i in runs if runs[i]}
    waiting = {i: 0 for i in made}
    after: dict[str, list[str]] = {}
    for x in made:
        for i, _ in recipes[x][1]:
            if i in made:
                waiting[x] += 1
                after.setdefault(i, []).append(x)
    heap = [i for i in made if not waiting[i]]
    heapq.heapify(heap)
    while heap:
        x = heapq.heappop(heap)
        out.append(f"make {x} {runs[x]} {runs[x] * recipes[x][0] - need[x]}")
        for u in after.get(x, []):
            waiting[u] -= 1
            if not waiting[u]:
                heapq.heappush(heap, u)
    out += [f"left {i} {stock[i] - demand[i]}" for i in sorted(stock) if stock[i] > demand[i]]
    return join(out + ["done"])


def plain4(text: str) -> str:
    """Repeats the demand computation until nothing changes."""
    recipes, stock, order = read4(text)
    items = set(recipes) | set(stock) | set(order)
    for _, parts in recipes.values():
        items.update(i for i, _ in parts)
    runs = dict.fromkeys(recipes, 0)
    while True:
        demand = {i: order.get(i, 0) for i in items}
        for x, (_, parts) in recipes.items():
            for i, q in parts:
                demand[i] += runs[x] * q
        new = {x: -(-max(0, demand[x] - stock.get(x, 0)) // recipes[x][0]) for x in recipes}
        if new == runs:
            break
        runs = new
    out = [f"buy {i} {demand[i] - stock.get(i, 0)}" for i in sorted(items - set(recipes)) if demand[i] > stock.get(i, 0)]
    pending = sorted(x for x in recipes if runs[x])
    while pending:
        for x in pending:
            if all(i not in pending for i, _ in recipes[x][1]):
                y = recipes[x][0]
                out.append(f"make {x} {runs[x]} {runs[x] * y - (demand[x] - stock.get(x, 0))}")
                pending.remove(x)
                break
    out += [f"left {i} {stock[i] - demand[i]}" for i in sorted(stock) if stock[i] > demand[i]]
    return join(out + ["done"])


def build4(rng, recipes, stock, order):
    rng.shuffle(recipes)
    return join([f"{len(recipes)} {len(stock)} {len(order)}"] + recipes + stock + order)


def rand4(rng, n, made, fan, orders, ymax, qmax, stocks):
    """Items in layers; every ingredient lies in a later layer, so amounts stay small."""
    ns = names(rng, n, LOWER, 1, 6 if n > 100 else 2)
    layers = 8
    layer = [i * layers // n for i in range(n)]
    start = [bisect_left(layer, k + 1) for k in range(layers)]
    recipes = []
    for i in rng.sample(range(n), made):
        lo = start[layer[i]]
        if lo >= n:
            continue
        k = min(rng.randint(1, fan), n - lo)
        parts = rng.sample(range(lo, n), k)
        recipes.append(f"{ns[i]} {rng.randint(1, ymax)} {k} " + " ".join(f"{rng.randint(1, qmax)} {ns[j]}" for j in parts))
    st = [f"{x} {rng.choice([0, rng.randint(1, 50), rng.randint(1, 5000)])}" for x in rng.sample(ns, stocks)]
    top = ns[: n // 2 + 1]
    od = [f"{rng.choice(top)} {rng.randint(1, 100)}" for _ in range(orders)]
    return build4(rng, recipes, st, od)


def tests4(rng):
    chain = names(rng, 20000, LOWER, 3, 8)
    deep = [f"{chain[i]} 1 1 1 {chain[i + 1]}" for i in range(19999)]
    wide_raw = names(rng, 5000, "abc", 6, 10)
    heavy = [f"z{chr(97 + i)} 1 1 1000 z{chr(98 + i)}" for i in range(3)]
    return [
        "0 0 0\n",
        "1 1 1\na 3 1 2 b\na 10\na 10\n",
        "1 1 2\nbox 4 1 3 nail\nnail 2\nbox 1\nbox 4\n",
        build4(rng, ["a 2 2 1 b 1 c", "b 3 1 1 d", "c 5 1 2 d"], ["b 7", "e 0"], ["a 9"]),
        rand4(rng, 12, 8, 3, 5, 5, 5, 5),
        rand4(rng, 200, 150, 5, 100, 10, 4, 60),
        build4(rng, heavy, ["zc 999999999999"], ["za 1000000000"]),
        build4(rng, deep, [f"{chain[10000]} 5"], [f"{chain[0]} 1000000000", f"{chain[19999]} 7"]),
        rand4(rng, 20000, 15000, 6, 20000, 1000, 3, 15000),
        build4(rng, [f"q{chr(97 + i // 26)}{chr(97 + i % 26)} {rng.randint(1, 1000)} 20 " +
                     " ".join(f"{rng.randint(1, 1000)} {x}" for x in rng.sample(wide_raw, 20)) for i in range(676)],
               [f"{x} {rng.randint(0, 10**6)}" for x in wide_raw[:2000]],
               [f"q{chr(97 + rng.randrange(26))}{chr(97 + rng.randrange(26))} {rng.randint(1, 10**8)}" for _ in range(20000)]),
    ]


# ---------------------------------------------------------------- p5

def title(a: int, b: int, sex: str) -> str:
    def pick(x, y):
        return x if sex == "m" else y

    def great(g, w):
        return f"{g}x great-{w}"

    if a == 0:
        if b == 0:
            return "self"
        if b == 1:
            return pick("father", "mother")
        w = pick("grandfather", "grandmother")
        return w if b == 2 else great(b - 2, w)
    if b == 0:
        if a == 1:
            return pick("son", "daughter")
        w = pick("grandson", "granddaughter")
        return w if a == 2 else great(a - 2, w)
    if a == 1:
        if b == 1:
            return pick("brother", "sister")
        w = pick("uncle", "aunt")
        return w if b == 2 else great(b - 2, w)
    if b == 1:
        w = pick("nephew", "niece")
        return w if a == 2 else great(a - 2, w)
    return f"cousin {min(a, b) - 1}" + (f" removed {abs(a - b)}" if a != b else "")


def read5(text: str):
    first, *rest = lines_of(text)
    N, _ = map(int, first.split())
    people = [x.split() for x in rest[:N]]
    sex = {n: s for n, s, _ in people}
    parent = {n: p for n, _, p in people if p != "-"}
    return people, sex, parent, [x.split() for x in rest[N:]]


def p5(text: str) -> str:
    """Heavy-light decomposition."""
    people, sex, parent, asks = read5(text)
    kids: dict[str, list[str]] = {}
    for c, p in parent.items():
        kids.setdefault(p, []).append(c)
    order = [n for n, _, p in people if p == "-"]
    depth = dict.fromkeys(order, 0)
    for x in order:  # grows while being read
        for c in kids.get(x, []):
            depth[c] = depth[x] + 1
            order.append(c)
    assert len(order) == len(people)
    size = dict.fromkeys(order, 1)
    heavy = {}
    for x in reversed(order):
        p = parent.get(x)
        if p is not None:
            size[p] += size[x]
            if p not in heavy or size[x] > size[heavy[p]]:
                heavy[p] = x
    head = {}
    for x in order:
        p = parent.get(x)
        head[x] = head[p] if p is not None and heavy[p] == x else x
    out = []
    for a, b in asks:
        x, y = a, b
        while head[x] != head[y]:
            if depth[head[x]] < depth[head[y]]:
                x, y = y, x
            if head[x] not in parent:  # both chains start at roots
                if head[y] not in parent:
                    x = None
                    break
                x, y = y, x
            x = parent[head[x]]
        if x is None:
            out.append("unrelated")
            continue
        c = x if depth[x] <= depth[y] else y
        out.append(title(depth[a] - depth[c], depth[b] - depth[c], sex[a]))
    return join(out)


def plain5(text: str) -> str:
    _, sex, parent, asks = read5(text)

    def up(x):
        path = [x]
        while path[-1] in parent:
            path.append(parent[path[-1]])
        return path

    out = []
    for a, b in asks:
        pa, pb = up(a), up(b)
        found = next(((i, pb.index(x)) for i, x in enumerate(pa) if x in pb), None)
        out.append("unrelated" if found is None else title(*found, sex[a]))
    return join(out)


def build5(rng, ns, parent_of, asks, shuffle=True):
    rows = [f"{n} {rng.choice('mf')} {ns[parent_of[i]] if parent_of[i] >= 0 else '-'}" for i, n in enumerate(ns)]
    if shuffle:
        rng.shuffle(rows)
    return join([f"{len(ns)} {len(asks)}"] + rows + [f"{ns[a]} {ns[b]}" for a, b in asks])


def rand5(rng, n, q, roots, reach):
    ns = names(rng, n, LOWER, 1, 3 if n < 5000 else 8)
    par = [-1 if i < roots or rng.random() < 0.01 else rng.randint(max(0, i - reach), i - 1) for i in range(n)]
    return build5(rng, ns, par, [(rng.randrange(n), rng.randrange(n)) for _ in range(q)])


def tests5(rng):
    fixed = names(rng, 14)
    fpar = [-1, 0, 1, 2, 3, 4, 0, 6, 7, 8, 9, -1, 11, 1]
    n = 100000
    ns = names(rng, n, LOWER, 4, 10)
    chain = [i - 1 for i in range(n)]
    far = [(rng.choice([rng.randrange(n), n - 1 - rng.randrange(50)]), rng.choice([rng.randrange(50), n - 1 - rng.randrange(50)])) for _ in range(100000)]
    half = n // 2
    two = [-1] + [0 if i in (1, half) else i - 1 for i in range(1, n)]
    fork = [(rng.randrange(half // 2, half), rng.randrange(half + half // 2, n)) for _ in range(100000)]
    star = [-1] + [0] * (n - 1)
    return [
        "1 0\na m -\n",
        "1 1\na f -\na a\n",
        build5(rng, fixed, fpar, [(a, b) for a in range(14) for b in range(14)]),
        rand5(rng, 12, 60, 1, 3),
        rand5(rng, 60, 300, 3, 8),
        rand5(rng, 2000, 5000, 1, 5),
        build5(rng, ns, chain, far),
        build5(rng, ns, two, fork),
        build5(rng, ns, star, far),
        rand5(rng, 100000, 100000, 2, 3),
    ]


# ---------------------------------------------------------------- p6

FACE = "NESW"
STEP = [(-1, 0), (0, 1), (1, 0), (0, -1)]


def read6(text: str):
    first, *rest = lines_of(text)
    H, W, K = map(int, first.split())
    grid = rest[:H]
    bots = []
    for line in rest[H:]:
        r, c, d, prog = line.split()
        bots.append([int(r) - 1, int(c) - 1, FACE.index(d), prog, 0])
    return H, W, grid, bots


def write6(bots, first):
    out = [f"{b[0] + 1} {b[1] + 1} {FACE[b[2]]} {b[4]}" for b in bots]
    return join(out + [f"failed {sum(b[4] for b in bots)}", f"first {first if first else 'none'}"])


def p6(text: str) -> str:
    H, W, grid, bots = read6(text)
    at = {(b[0], b[1]): i for i, b in enumerate(bots)}
    active = list(range(len(bots)))
    first, t = 0, 0
    while active:
        active = [i for i in active if t < len(bots[i][3])]
        target, claims = {}, {}
        turns = []
        for i in active:
            b = bots[i]
            ch = b[3][t]
            if ch == "F":
                dr, dc = STEP[b[2]]
                cell = (b[0] + dr, b[1] + dc)
                target[i] = cell
                claims[cell] = claims.get(cell, 0) + 1
            elif ch in "LR":
                turns.append((i, 3 if ch == "L" else 1))
        result: dict[int, bool] = {}
        for start in target:
            path, seen, i = [], set(), start
            while True:
                if i in result:
                    ok = result[i]
                    break
                if i in seen:
                    ok = True  # closed circle of three or more
                    break
                r, c = target[i]
                if not (0 <= r < H and 0 <= c < W) or grid[r][c] == "#" or claims[target[i]] > 1:
                    ok = False
                    path.append(i)
                    break
                seen.add(i)
                path.append(i)
                j = at.get(target[i])
                if j is None:
                    ok = True
                    break
                if j not in target or target[j] == (bots[i][0], bots[i][1]):
                    ok = False
                    break
                i = j
            for k in path:
                result[k] = ok
        movers = [i for i in target if result[i]]
        for i in movers:
            del at[(bots[i][0], bots[i][1])]
        for i in movers:
            bots[i][0], bots[i][1] = target[i]
            at[target[i]] = i
        for i in target:
            if not result[i]:
                bots[i][4] += 1
                first = first or t + 1
        for i, d in turns:
            bots[i][2] = (bots[i][2] + d) % 4
        t += 1
    return write6(bots, first)


def plain6(text: str) -> str:
    """Removes failing moves until no more can be removed."""
    H, W, grid, bots = read6(text)
    first = 0
    for t in range(max((len(b[3]) for b in bots), default=0)):
        want = {}
        for i, b in enumerate(bots):
            if t < len(b[3]) and b[3][t] == "F":
                want[i] = (b[0] + STEP[b[2]][0], b[1] + STEP[b[2]][1])
        goals = list(want.values())
        moving = {
            i for i, (r, c) in want.items()
            if 0 <= r < H and 0 <= c < W and grid[r][c] != "#" and goals.count((r, c)) == 1
            and not any((b[0], b[1]) == (r, c) and want.get(j) == (bots[i][0], bots[i][1]) for j, b in enumerate(bots))
        }
        changed = True
        while changed:
            changed = False
            for i in list(moving):
                if any((b[0], b[1]) == want[i] and j not in moving for j, b in enumerate(bots)):
                    moving.discard(i)
                    changed = True
        for i, b in enumerate(bots):
            if i in moving:
                b[0], b[1] = want[i]
            elif i in want:
                b[4] += 1
                first = first or t + 1
            elif t < len(b[3]) and b[3][t] in "LR":
                b[2] = (b[2] + (3 if b[3][t] == "L" else 1)) % 4
    return write6(bots, first)


def rand6(rng, H, W, K, walls, lengths, mix="FFFFFLRW", total=200000):
    grid = [["#" if rng.random() < walls else "." for _ in range(W)] for _ in range(H)]
    free = [(r, c) for r in range(H) for c in range(W) if grid[r][c] == "."]
    rows = []
    used = 0
    for r, c in rng.sample(free, min(K, len(free))):
        n = min(rng.randint(*lengths), total - used)
        if n <= 0:
            break
        used += n
        rows.append(f"{r + 1} {c + 1} {rng.choice(FACE)} {word(rng, mix, n, n)}")
    return join([f"{H} {W} {len(rows)}"] + ["".join(x) for x in grid] + rows)


def tests6(rng):
    circle = join(["2 2 4", "..", "..", "1 1 E " + "FR" * 40, "1 2 S " + "FR" * 40,
                   "2 2 W " + "FR" * 40, "2 1 N " + "FR" * 40])
    queue = join(["1 100 60", "." * 100] + [f"1 {i} E " + "F" * 60 for i in range(1, 61)])
    full = []
    for r in range(20):
        for c in range(100):
            d = "E" if r % 2 == 0 and c < 99 else "S" if r % 2 == 0 else "W" if c > 0 else "N"
            full.append(f"{r + 1} {c + 1} {d} " + "F" * 100)
    swirl = join(["20 100 2000"] + ["." * 100] * 20 + full)
    return [
        "1 1 0\n.\n",
        "1 1 1\n.\n1 1 N FRFRFRFLLW\n",
        "1 5 4\n.....\n1 1 E F\n1 3 W F\n1 4 E F\n1 5 W F\n",
        circle,
        queue,
        rand6(rng, 4, 4, 10, 0.1, (1, 30)),
        rand6(rng, 8, 8, 40, 0.05, (10, 100)),
        swirl,
        rand6(rng, 100, 100, 2000, 0.15, (100, 100)),
        rand6(rng, 30, 30, 700, 0.02, (50, 500), "FFFFFFFLR"),
        rand6(rng, 100, 100, 40, 0.0, (5000, 5000)),
    ]


# ---------------------------------------------------------------- p7

SPECIAL = set("\\.[]()|*+?^$")


class Bad(Exception):
    pass


def parse7(pat: str):
    """Tree: ('alt', [parts]), part = list of (atom, operator)."""
    pos = 0

    def peek():
        return pat[pos] if pos < len(pat) else ""

    def take():
        nonlocal pos
        if pos >= len(pat):
            raise Bad
        pos += 1
        return pat[pos - 1]

    def class_char():
        c = take()
        if c == "\\":
            c = take()
            if c not in "\\]-^":
                raise Bad
            return c
        if c in "]-":
            raise Bad
        return c

    def atom():
        c = take()
        if c == "\\":
            d = take()
            if d not in SPECIAL:
                raise Bad
            return ("set", False, [(d, d)])
        if c == ".":
            return ("set", True, [])
        if c in "^$":
            return (c,)
        if c == "(":
            inner = alt()
            if take() != ")":
                raise Bad
            return inner
        if c == "[":
            neg = peek() == "^"
            if neg:
                take()
            members = []
            while peek() != "]":
                lo = hi = class_char()
                if peek() == "-":
                    take()
                    hi = class_char()
                    if lo > hi:
                        raise Bad
                members.append((lo, hi))
            take()
            if not members:
                raise Bad
            return ("set", neg, members)
        if c in SPECIAL:
            raise Bad
        return ("set", False, [(c, c)])

    def alt():
        parts = [[]]
        while peek() not in ("", ")"):
            if peek() == "|":
                take()
                parts.append([])
                continue
            a = atom()
            op = ""
            if peek() and peek() in "*+?":
                if a[0] in "^$":
                    raise Bad
                op = take()
            parts[-1].append((a, op))
        return ("alt", parts)

    tree = alt()
    if pos != len(pat):
        raise Bad
    return tree


def inside(c, node):
    return any(lo <= c <= hi for lo, hi in node[2]) != node[1]


class Nfa:
    def __init__(self, tree):
        self.eps: list[list[tuple[int, str]]] = []
        self.char: list = []
        self.start, self.end = self.build(tree)

    def new(self):
        self.eps.append([])
        self.char.append(None)
        return len(self.eps) - 1

    def build(self, node):
        a, b = self.new(), self.new()
        if node[0] == "set":
            self.char[a] = (node, b)
        elif node[0] in "^$":
            self.eps[a].append((b, node[0]))
        else:
            for part in node[1]:
                at = a
                for atom, op in part:
                    s, e = self.build(atom)
                    before, after = self.new(), self.new()
                    self.eps[at].append((before, ""))
                    self.eps[before].append((s, ""))
                    self.eps[e].append((after, ""))
                    if op and op in "*?":
                        self.eps[before].append((after, ""))
                    if op and op in "*+":
                        self.eps[e].append((s, ""))
                    at = after
                self.eps[at].append((b, ""))
        return a, b

    def closure(self, states, at_start, at_end):
        seen = set(states)
        todo = list(states)
        while todo:
            x = todo.pop()
            for y, cond in self.eps[x]:
                if y not in seen and (cond == "" or (cond == "^" and at_start) or (cond == "$" and at_end)):
                    seen.add(y)
                    todo.append(y)
        return frozenset(seen)


def search7(nfa: Nfa, lines: list[str]):
    cache: dict = {}
    begin: dict = {}

    def fresh(at_start, at_end):
        key = (at_start, at_end)
        if key not in begin:
            begin[key] = nfa.closure([nfa.start], at_start, at_end)
        return begin[key]

    def step(states, c, at_end):
        key = (states, c, at_end)
        if key not in cache:
            moved = [t for s in states if nfa.char[s] and inside(c, nfa.char[s][0]) for t in [nfa.char[s][1]]]
            cache[key] = nfa.closure(moved, False, at_end)
        return cache[key]

    def has(line):
        n = len(line)
        cur = fresh(True, n == 0)
        if nfa.end in cur:
            return True
        for i, c in enumerate(line):
            at_end = i + 1 == n
            cur = step(cur, c, at_end) | fresh(False, at_end)
            if nfa.end in cur:
                return True
        return False

    hits = [i for i, line in enumerate(lines) if has(line)]
    if not hits:
        return "0"
    line = lines[hits[0]]
    n = len(line)
    # leftmost start: every live state remembers the smallest start that reaches it
    best, live = None, {}
    for i in range(n + 1):
        if best is None:
            for s in fresh(i == 0, i == n):
                live.setdefault(s, i)
        if nfa.end in live and (best is None or live[nfa.end] <= best[0]):
            best = (live[nfa.end], i)
        if best is not None:
            live = {s: v for s, v in live.items() if v <= best[0]}
        if i == n or (not live and best is not None):
            break
        by_start: dict = {}
        for s, v in live.items():
            by_start.setdefault(v, set()).add(s)
        live = {}
        for v in sorted(by_start):
            for s in step(frozenset(by_start[v]), line[i], i + 1 == n):
                live.setdefault(s, v)
    return f"{len(hits)} {hits[0] + 1} {best[0] + 1} {best[1] - best[0]}"


def p7(text: str) -> str:
    first, *rest = lines_of(text)
    P, T = map(int, first.split())
    lines = rest[P:]
    assert len(lines) == T
    out = []
    for pat in rest[:P]:
        try:
            tree = parse7(pat)
        except Bad:
            out.append("bad")
            continue
        out.append(search7(Nfa(tree), lines))
    return join(out)


def plain7(text: str) -> str:
    """No automaton: the set of places where a match of a node can end, from a given start."""
    first, *rest = lines_of(text)
    P, _ = map(int, first.split())
    lines = rest[P:]

    def ends(node, line, i, memo):
        key = (id(node), i)
        if key not in memo:
            if node[0] == "set":
                memo[key] = {i + 1} if i < len(line) and inside(line[i], node) else set()
            elif node[0] == "^":
                memo[key] = {i} if i == 0 else set()
            elif node[0] == "$":
                memo[key] = {i} if i == len(line) else set()
            else:
                result = set()
                for part in node[1]:
                    places = {i}
                    for atom, op in part:
                        nxt = set()
                        for p in places:
                            nxt |= ends(atom, line, p, memo)
                        if op and op in "*+":
                            todo = list(nxt)
                            while todo:
                                for q in ends(atom, line, todo.pop(), memo):
                                    if q not in nxt:
                                        nxt.add(q)
                                        todo.append(q)
                        if op and op in "*?":
                            nxt |= places
                        places = nxt
                    result |= places
                memo[key] = result
        return memo[key]

    out = []
    for pat in rest[:P]:
        try:
            tree = parse7(pat)
        except Bad:
            out.append("bad")
            continue
        hits = []
        for number, line in enumerate(lines, 1):
            memo: dict = {}
            for s in range(len(line) + 1):
                e = ends(tree, line, s, memo)
                if e:
                    hits.append((number, s + 1, max(e) - s))
                    break
        out.append(f"{len(hits)} {hits[0][0]} {hits[0][1]} {hits[0][2]}" if hits else "0")
    return join(out)


def random_pattern(rng, depth=0):
    parts = []
    for _ in range(rng.choice([1, 1, 1, 2, 3])):
        items = ""
        for _ in range(rng.randint(0, 3)):
            k = rng.random()
            if k < 0.45:
                a = rng.choice("aabbc ")
            elif k < 0.55:
                a = "."
            elif k < 0.62:
                a = rng.choice(["^", "$"])
            elif k < 0.75:
                a = rng.choice(["[ab]", "[^a]", "[a-c]", "[^ -a]", "[\\]\\-^]", "[b^]", "[\\^\\\\]", "[([.*]"])
            elif k < 0.8:
                a = "\\" + rng.choice("\\.[]()|*+?^$")
            elif depth < 2:
                a = "(" + random_pattern(rng, depth + 1) + ")"
            else:
                a = "c"
            if a not in "^$" and rng.random() < 0.35:
                a += rng.choice("*+?")
            items += a
        parts.append(items)
    return "|".join(parts)


def build7(patterns, texts):
    assert len(patterns) <= 10 and len(texts) <= 2000 and sum(map(len, texts)) <= 100000
    assert all(len(p) <= 60 for p in patterns)
    return join([f"{len(patterns)} {len(texts)}"] + patterns + texts)


def rand7(rng, count, lines, length, letters="aaabbc \\.^]-"):
    pats = []
    while len(pats) < count:
        p = random_pattern(rng)
        if rng.random() < 0.15 and p:
            i = rng.randrange(len(p))
            p = p[:i] + rng.choice("()[]*+?\\-|") + p[i + 1:]
        if len(p) <= 60:
            pats.append(p)
    return build7(pats, [word(rng, letters, 0, length) for _ in range(lines)])


def tests7(rng):
    a = "a" * 100000
    bad = ["a**", "(a", "a)", "]", "[]", "[^]", "[a-]", "[-a]", "[a-c-e]", "[z-a]"]
    bad2 = ["\\n", "abc\\", "*a", "a|+", "(?a)", "^*", "$?", "[a", "a+?", "[\\x]"]
    good = ["", "()", "a|", "|b", "(^)*x", "[^^]", "[[]", "\\[\\]", "(a*)*(b?)+$", "[ --]+"]
    anchors = ["^", "$", "^$", "a^b", "x$|^y", "(^|,)ab($|,)", "$^", "^a*$", ".*", " +$"]
    texts = ["", "ab", "a,ab,b", " lead and trail  ", "x^y$z", "yx", "a^b", "[]", "xx ,ab"]
    mixed = [word(rng, "aab ", 0, 100) for _ in range(1900)]
    return [
        build7(["a", "", ".*", "^$", "x+"], []),
        build7(bad, ["a", "-", "z"]),
        build7(bad2, ["a", "n", "x"]),
        build7(good, texts),
        build7(anchors, texts),
        rand7(rng, 10, 8, 12),
        rand7(rng, 10, 60, 40),
        build7(["(a*)*b", "(a|a)+b", "(a|aa)*$", "a?a?a?a?a?a?a?a?a?a?aaaaaaaaaa", "((a*)+)+c|d",
                "a*a*a*a*a*a*a*a*b", "(.*a)(.*a)(.*a)$", "^(aa)*$", "b|a+", "(a+a+)+b"], [a]),
        build7(["a.....b", "(a|b)*a(a|b)(a|b)(a|b)(a|b)$", "zq", "b$", "^ *a+ ", "(ab|ba){", "[^ab ]",
                "ab+a.ab+a", "(a(b(a(b)?)?)?)+ $", "  "], mixed),
        build7(["xyz", "y[a-x]*z", "^a+xyz$", "a*y", "(a|x)*yz$", "a{3}", "[^a]", "z$", "za", "y.*y"],
               ["a" * 30000 + "b", "a" * 50 + "xyz", "a" * 60000 + "xyz", "", "a" * 5000]),
        rand7(rng, 10, 1500, 60),
    ]


# ---------------------------------------------------------------- p8

def final8(W, H, stack, windows):
    """stack is bottom to top. Sweep over strips of x; covered parts of y are kept merged."""
    boxes = []
    for name in reversed(stack):
        x, y, w, h = windows[name]
        x0, x1, y0, y1 = max(x, 0), min(x + w, W), max(y, 0), min(y + h, H)
        boxes.append((x0, x1, y0, y1) if x0 < x1 and y0 < y1 else None)
    area = [0] * len(boxes)
    xs = sorted({v for b in boxes if b for v in b[:2]})
    live = [(b[0], b[1], b[2], b[3], i) for i, b in enumerate(boxes) if b]
    for left, right in zip(xs, xs[1:]):
        width = right - left
        starts: list[int] = []
        stops: list[int] = []
        for x0, x1, lo, hi, i in live:
            if x0 > left or x1 <= left:
                continue
            a = bisect_left(stops, lo)
            b = bisect_right(starts, hi)
            covered = 0
            for k in range(a, b):
                s, e = starts[k], stops[k]
                covered += (e if e < hi else hi) - (s if s > lo else lo)
            area[i] += width * (hi - lo - covered)
            if a < b:
                if starts[a] < lo:
                    lo = starts[a]
                if stops[b - 1] > hi:
                    hi = stops[b - 1]
            starts[a:b] = [lo]
            stops[a:b] = [hi]
            if starts[0] == 0 and stops[0] == H:
                break
    out = [f"{name} {area[i]}" for i, name in enumerate(reversed(stack))]
    return out + [f"desktop {W * H - sum(area)}"]


def p8(text: str) -> str:
    first, *rest = lines_of(text)
    W, H, _ = map(int, first.split())
    windows: dict[str, list[int]] = {}
    stack: list[str] = []
    out = []
    for k, line in enumerate(rest, 1):
        cmd, *f = line.split()
        if cmd == "click":
            x, y = int(f[0]), int(f[1])
            hit = None
            if 0 <= x < W and 0 <= y < H:
                for name in reversed(stack):
                    X, Y, w, h = windows[name]
                    if X <= x < X + w and Y <= y < Y + h:
                        hit = name
                        break
            if hit is None:
                out.append("miss")
            else:
                stack.remove(hit)
                stack.append(hit)
                out.append(f"hit {hit}")
            continue
        name = f[0]
        if (cmd == "open") == (name in windows):
            out.append(f"error {k}")
        elif cmd == "open":
            windows[name] = [int(v) for v in f[1:]]
            stack.append(name)
            assert len(stack) <= 2000
        elif cmd == "move":
            windows[name][:2] = int(f[1]), int(f[2])
        else:
            stack.remove(name)
            if cmd == "close":
                del windows[name]
            elif cmd == "raise":
                stack.append(name)
            else:
                stack.insert(0, name)
    return join(out + final8(W, H, stack, windows))


def plain8(text: str) -> str:
    """Every cell of a small screen by itself; the stack is a height number per window."""
    first, *rest = lines_of(text)
    W, H, _ = map(int, first.split())
    z: dict[str, int] = {}
    box: dict[str, list[int]] = {}
    out = []

    def top(x, y):
        found = [n for n, (X, Y, w, h) in box.items() if X <= x < X + w and Y <= y < Y + h]
        return max(found, key=z.__getitem__) if found else None

    for k, line in enumerate(rest, 1):
        cmd, *f = line.split()
        if cmd == "click":
            x, y = int(f[0]), int(f[1])
            n = top(x, y) if 0 <= x < W and 0 <= y < H else None
            if n is None:
                out.append("miss")
            else:
                z[n] = k
                out.append("hit " + n)
            continue
        n = f[0]
        if (cmd == "open") == (n in box):
            out.append(f"error {k}")
        elif cmd == "open":
            box[n] = list(map(int, f[1:]))
            z[n] = k
        elif cmd == "close":
            del box[n], z[n]
        elif cmd == "raise":
            z[n] = k
        elif cmd == "lower":
            z[n] = -k
        else:
            box[n][0], box[n][1] = int(f[1]), int(f[2])
    seen = [top(x, y) for x in range(W) for y in range(H)]
    out += [f"{n} {seen.count(n)}" for n in sorted(box, key=z.__getitem__, reverse=True)]
    return join(out + [f"desktop {seen.count(None)}"])


def clamp(v):
    return max(-10**9, min(10**9, v))


def rand8(rng, W, H, n, ids, mix=(5, 1, 1, 1, 1, 3), size=1.0):
    def pos(limit):
        return clamp(rng.randint(-limit // 3 - 1, limit + 1))

    def side(limit):
        return max(1, min(2 * 10**9, rng.randint(1, max(1, int(limit * size) + 1))))

    pool = names(rng, ids, LOWER + UPPER + DIGITS, 1, 8)
    open_now: list[str] = []
    rows = []
    for _ in range(n):
        cmd = rng.choices(["open", "close", "raise", "lower", "move", "click"], mix)[0]
        if cmd == "click":
            rows.append(f"click {pos(W)} {pos(H)}")
            continue
        wrong = rng.random() < 0.1
        if cmd == "open":
            name = rng.choice(pool)
            if name not in open_now:
                if len(open_now) >= 2000:
                    continue
                open_now.append(name)
            rows.append(f"open {name} {pos(W)} {pos(H)} {side(W)} {side(H)}")
            continue
        name = rng.choice(pool) if wrong or not open_now else rng.choice(open_now)
        if cmd == "close" and name in open_now:
            open_now.remove(name)
        rows.append(f"move {name} {pos(W)} {pos(H)}" if cmd == "move" else f"{cmd} {name}")
    return join([f"{W} {H} {len(rows)}"] + rows)


def tests8(rng):
    big = 10**9
    many = names(rng, 2000, LOWER, 4, 8)
    # nested frames: every window keeps a visible ring
    nest = [f"open {n} {i * 100000} {i * 100000} {big - 200000 * i} {big - 200000 * i}" for i, n in enumerate(many)]
    nest += [f"click {rng.randrange(big)} {rng.randrange(big)}" for _ in range(3000)]
    # large windows along a diagonal: a great many different edges, much overlap
    stairs = [f"open {n} {i * 200000 + rng.randrange(1000)} {(i * 7919 % 2000) * 200000} {big // 2} {big // 2}" for i, n in enumerate(many)]
    stairs += [f"click {rng.randrange(big)} {rng.randrange(big)}" for _ in range(17000)]
    stairs += [f"lower {rng.choice(many)}" for _ in range(1000)]
    return [
        "5 5 0\n",
        "1 1 6\nclick 0 0\nopen a 0 0 1 1\nclick 0 0\nclick 1 0\nclick 0 -1\nclose a\n",
        join([f"{big} {big} 3", f"open whole -{big} -{big} 2000000000 2000000000", f"open out {big} 0 5 5", "click 999999999 999999999"]),
        join(["10 10 12", "open a 2 2 3 3", "open b 2 2 3 3", "open a 0 0 9 9", "close c", "lower c", "move c 1 1",
              "raise c", "lower b", "click 2 2", "close a", "open a 4 4 1 1", "click 5 5"]),
        rand8(rng, 8, 6, 40, 6),
        rand8(rng, 100, 80, 600, 40),
        rand8(rng, big, big, 3000, 300, size=0.5),
        join([f"{big} {big} {len(nest)}"] + nest),
        join([f"{big} {big} {len(stairs)}"] + stairs),
        rand8(rng, big, big, 20000, 2000, (6, 1, 1, 1, 2, 5), 0.08),
    ]


# ---------------------------------------------------------------- selftest

REFERENCE = [p1, p2, p3, p4, p5, p6, p7, p8]
PLAIN = [plain1, plain2, plain3, plain4, plain5, plain6, plain7, plain8]
TESTS = [tests1, tests2, tests3, tests4, tests5, tests6, tests7, tests8]


def small(i: int, rng: random.Random) -> str:
    if i == 1:
        return rand1(rng, rng.randint(0, 25), rng.randint(1, 5), rng.choice([50, 300, 5000]))
    if i == 2:
        return rand2(rng, rng.randint(1, 7), rng.randint(1, 7), rng.random() * 0.6, rng.choice(["A", "AB", "ABC"]))
    if i == 3:
        return rand3(rng, rng.randint(0, 9), rng.randint(0, 20))
    if i == 4:
        n = rng.randint(2, 12)
        return rand4(rng, n, rng.randint(0, n), 4, rng.randint(0, 6), 6, 6, rng.randint(0, n))
    if i == 5:
        n = rng.randint(1, 16)
        return rand5(rng, n, 30, rng.randint(1, 3), rng.randint(1, 5))
    if i == 6:
        return rand6(rng, rng.randint(1, 4), rng.randint(1, 4), rng.randint(0, 12), rng.choice([0, 0.2]), (1, 15),
                     rng.choice(["FFFFFLRW", "FFFFFFFR", "FLR"]))
    if i == 7:
        return rand7(rng, rng.randint(1, 8), rng.randint(0, 5), 9)
    return rand8(rng, rng.randint(1, 9), rng.randint(1, 9), rng.randint(0, 30), rng.randint(1, 7))


def selftest() -> None:
    here = Path(__file__).resolve().parent
    examples = json.loads((here / "examples.json").read_text(encoding="ascii"))
    statement = (here / "problems.txt").read_text(encoding="ascii")
    for i, (ref, plain) in enumerate(zip(REFERENCE, PLAIN), 1):
        given, answer = examples[f"p{i}"]
        assert f"Example input:\n{given}\nExample output:\n{answer}\nEnd of example." in statement, f"p{i} statement"
        for name, f in (("reference", ref), ("plain", plain)):
            got = f(given + "\n")
            assert got == answer + "\n", f"p{i} {name} example:\n{got}"
        rng = random.Random(1000 + i)
        for k in range(400):
            text = small(i, rng)
            a, b = ref(text), plain(text)
            assert a == b, f"p{i} differ on case {k}:\n{text}\n--- reference\n{a}--- plain\n{b}"
        print(f"p{i}: example and 400 random cases agree", flush=True)


def main() -> None:
    selftest()
    folder = Path(sys.argv[1] if len(sys.argv) > 1 else "tests")
    folder.mkdir(parents=True, exist_ok=True)
    for i, (ref, make) in enumerate(zip(REFERENCE, TESTS), 1):
        cases = make(random.Random(20261229 + i))
        assert 8 <= len(cases) <= 12, (i, len(cases))
        for k, text in enumerate(cases, 1):
            assert text.isascii()
            (folder / f"p{i}-{k:02}.in").write_bytes(text.encode())
            (folder / f"p{i}-{k:02}.out").write_bytes(ref(text).encode())
        print(f"p{i}: {len(cases)} tests", flush=True)


if __name__ == "__main__":
    main()
