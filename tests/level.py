"""The level as the tests see it: which sector is at a point, with slanted lines and all."""

import math, os, re

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
head, cells = open(os.environ.get("LEVEL") or f"{root}/levels/bunny-parlor.txt").read().split("\nmap\n")
rows = cells.split()
solid = set(re.findall(r"^solid (\S)", head, re.M))
heights = {
    m[1]: (int(m[2]), int(m[3])) for m in re.finditer(r"^open\s+(\S) +(\d+) +(\d+)", head, re.M)
}
water = set(re.findall(r"^open\s+(\S) +\d+ +\d+ +water/", head, re.M))
doors = {c for c, (floor, ceiling) in heights.items() if floor == ceiling}

cuts = {}
for m in re.finditer(r"^slant (\S+) (\S+) (\S+) (\S+) (\S) (\S)", head, re.M):
    x0, y0, x1, y1 = [float(m[i]) for i in range(1, 5)]
    for i in range(2000):
        t = (i + 0.5) / 2000
        cell = math.floor(x0 + (x1 - x0) * t), math.floor(y0 + (y1 - y0) * t)
        cuts[cell] = x0, y0, (y1 - y0) / (x1 - x0), m[5], m[6]


def sector(x, y):
    """Sector character at a point, in cells."""
    cut = cuts.get((math.floor(x), math.floor(y)))
    if not cut:
        return rows[math.floor(y)][math.floor(x)]
    x0, y0, slope, above, below = cut
    return above if y < y0 + (x - x0) * slope else below


def standable(x, y):
    """Open floor, and not in a doorway"""
    c = sector(x, y)
    return c not in solid and c not in doors


def floor(x, y):
    return heights[sector(x, y)][0]


def eye(x, y):
    """Eye height of somebody there, who floats in water"""
    return floor(x, y) + (68 if sector(x, y) in water else 48)


def tour():
    """A walk from the start to every thing in the level and back, as points an eighth of a cell apart."""
    lifts = {
        m[1]: int(m[2])
        for m in re.finditer(r"^open\s+(\S)(?: +\d+){2}(?: +\S+/\S+){2} +[a-z]+ +(\d+)", head, re.M)
    }
    assert set(lifts) == doors, "a door needs the height it opens to"
    reach = 80 / 256

    def steps(at):
        floor_here = floor(at[0] / 8, at[1] / 8)
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            x, y = (at[0] + dx) / 8, (at[1] + dy) / 8
            under = {sector(x + a, y + b) for a in (-reach, reach) for b in (-reach, reach)}
            ahead = {
                sector(x + (dx or side) * reach, y + (dy or side) * reach) for side in (-1, 1)
            }
            if not under & solid and all(
                heights[c][0] - floor_here <= 24
                and max(heights[c][1], lifts.get(c, 0)) - max(heights[c][0], floor_here) >= 50
                for c in ahead
            ):
                yield at[0] + dx, at[1] + dy

    def path(start, near):
        came, todo = {start: None}, [start]
        for at in todo:
            if max(abs(at[0] - near[0]), abs(at[1] - near[1])) <= 2:
                way = [at]
                while came[way[-1]]:
                    way.append(came[way[-1]])
                return way[::-1]
            for to in steps(at):
                if to not in came:
                    came[to] = at
                    todo.append(to)
        raise ValueError(f"no way from {start} to {near}")

    start = tuple(
        round(float(v) * 8) for v in re.search(r"^start (\S+) (\S+)", head, re.M).groups()
    )
    things = re.findall(r"^thing \S+ (\S+) (\S+)", head, re.M)
    way = [start]
    for goal in [(float(x) * 8, float(y) * 8) for x, y in things] + [start]:
        way += path(way[-1], goal)[1:]
    crossed = {sector(x / 8, y / 8) for x, y in way}
    assert doors <= crossed, f"the tour never goes through {doors - crossed}"
    return [(x / 8, y / 8) for x, y in way]
