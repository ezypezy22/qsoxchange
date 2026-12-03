"""Make src/lib/dxccland.ts: which DXCC entity each piece of land belongs to, on a 0.5 degree grid
lined up with the map's land grid (80N to 58S). From Natural Earth 1:50m country outlines (public
domain, via world-atlas) and the country file's entities and their middles.

Usage: python -I make_dxccland.py COUNTRIES_50M_JSON CTY_CSV OUT_TS
"""
import base64
import json
import math
import sys

import numpy as np

topo_path, cty_path, out_path = sys.argv[1:4]
TOP, BOTTOM = 80, -58
SUB = 8  # sub-cells a degree, as the land grid
RES = 2  # output cells a degree
COLS_SUB = 360 * SUB
ROWS_SUB = (TOP - BOTTOM) * SUB
K = SUB // RES

# ---- The outlines: TopoJSON arcs into rings, rings into parts (one polygon each). ----
topo = json.load(open(topo_path, encoding="utf-8"))
sx, sy = topo["transform"]["scale"]
tx, ty = topo["transform"]["translate"]
arcs = []
for arc in topo["arcs"]:
    x = y = 0
    pts = []
    for dx, dy in arc:
        x += dx
        y += dy
        pts.append((x * sx + tx, y * sy + ty))
    arcs.append(pts)


def ring(idx):
    out = []
    for i in idx:
        pts = arcs[i] if i >= 0 else arcs[~i][::-1]
        out.extend(pts if not out else pts[1:])
    # Unwrapped, so a ring across the 180th meridian (Chukotka, Fiji) stays one shape instead of jumping
    # the width of the map; then moved to start east of -180. It's filled on a doubled grid and folded back.
    for k in range(1, len(out)):
        lo, la = out[k]
        while lo - out[k - 1][0] > 180:
            lo -= 360
        while lo - out[k - 1][0] < -180:
            lo += 360
        out[k] = (lo, la)
    if min(x for x, _ in out) < -180:
        out = [(x + 360, y) for x, y in out]
    return out


parts = []  # (country name, [rings])
part_country = []
for g in topo["objects"]["countries"]["geometries"]:
    name = g.get("properties", {}).get("name", "?")
    if name == "Antarctica":
        continue  # round the pole, and south of the map
    polys = [g["arcs"]] if g["type"] == "Polygon" else g["arcs"] if g["type"] == "MultiPolygon" else []
    for poly in polys:
        parts.append([ring(r) for r in poly])
        part_country.append(name)

# Edges of every ring, tagged with their part (1-based; 0 is no part).
ex1, ey1, ex2, ey2, epart = [], [], [], [], []
for pid, rings in enumerate(parts, start=1):
    for r in rings:
        for (x1, y1), (x2, y2) in zip(r, r[1:] + r[:1]):
            if y1 == y2:
                continue
            ex1.append(x1); ey1.append(y1); ex2.append(x2); ey2.append(y2); epart.append(pid)
ex1, ey1, ex2, ey2, epart = map(np.array, (ex1, ey1, ex2, ey2, epart))

# ---- Fill the sub-grid by scanlines (even-odd within each part). ----
grid = np.zeros((ROWS_SUB, COLS_SUB), dtype=np.int32)
for row in range(ROWS_SUB):
    lat = TOP - (row + 0.5) / SUB
    m = (ey1 <= lat) != (ey2 <= lat)
    if not m.any():
        continue
    xs = ex1[m] + (lat - ey1[m]) * (ex2[m] - ex1[m]) / (ey2[m] - ey1[m])
    ps = epart[m]
    order = np.lexsort((xs, ps))
    xs, ps = xs[order], ps[order]
    i = 0
    while i < len(ps):
        j = i
        while j < len(ps) and ps[j] == ps[i]:
            j += 1
        for a, b in zip(xs[i:j:2], xs[i + 1:j:2]):
            c0 = max(0, int(math.ceil((a + 180) * SUB - 0.5)))
            c1 = min(2 * COLS_SUB, int(math.floor((b + 180) * SUB - 0.5)) + 1)
            if c1 > c0:
                cols = np.arange(c0, c1) % COLS_SUB
                grid[row, cols] = ps[i]
        i = j

# ---- The entities, from the country file (not the WAE-only lines). ----
ents = []
for line in open(cty_path, encoding="utf-8", errors="replace"):
    f = line.strip().rstrip(";").split(",", 9)
    if len(f) < 10 or f[0].startswith("*"):
        continue
    try:
        dxcc = int(f[2])
        lat, lon = float(f[6]), -float(f[7])
    except ValueError:
        continue
    ents.append({"dxcc": dxcc, "name": f[1].strip(), "lat": lat, "lon": lon, "size": len(f[9].split())})
by_dxcc = {e["dxcc"]: e for e in ents}
# Entities inside a city (UN HQ, ITU HQ, the Vatican, the Order of Malta) own no land: they're dots.
ENCLAVES = {289, 117, 295, 246}
land_ents = [e for e in ents if e["dxcc"] not in ENCLAVES]


def cell_of(lat, lon):
    return int((TOP - lat) * SUB), int((lon + 180) * SUB) % COLS_SUB


def part_at(lat, lon):
    r, c = cell_of(lat, lon)
    best = None
    for dr in range(-3, 4):
        for dc in range(-3, 4):
            rr, cc = r + dr, (c + dc) % COLS_SUB
            if 0 <= rr < ROWS_SUB and grid[rr, cc]:
                d = dr * dr + dc * dc
                if best is None or d < best[0]:
                    best = (d, int(grid[rr, cc]))
    return best[1] if best else 0


part_ents = {}
for e in land_ents:
    if TOP > e["lat"] > BOTTOM:
        p = part_at(e["lat"], e["lon"])
        if p:
            part_ents.setdefault(p, []).append(e)

country_ents = {}
for p, es in part_ents.items():
    country_ents.setdefault(part_country[p - 1], []).extend(es)

# A part with several entities' middles in it goes to the biggest (the most prefixes: Italy, not the
# Vatican or the Order of Malta in Rome); European and Asiatic Russia are split at 60 degrees east.
EU_RUSSIA, AS_RUSSIA = 54, 15
def gc(la1, lo1, la2, lo2):
    a, b, d = math.radians(la1), math.radians(la2), math.radians(lo2 - lo1)
    return math.acos(max(-1, min(1, math.sin(a) * math.sin(b) + math.cos(a) * math.cos(b) * math.cos(d))))


part_owner = {}
split_parts = set()
for p in range(1, len(parts) + 1):
    es = part_ents.get(p)
    if es:
        dx = {e["dxcc"] for e in es}
        if {EU_RUSSIA, AS_RUSSIA} <= dx:
            split_parts.add(p)
        part_owner[p] = max(es, key=lambda e: e["size"])["dxcc"]
    else:
        # No entity's middle in it (an island off a bigger part, say): the nearest of its country's entities.
        ces = country_ents.get(part_country[p - 1])
        if ces:
            rows, cols = np.nonzero(grid == p)
            if len(rows):
                la = TOP - (rows.mean() + 0.5) / SUB
                lo = -180 + (cols.mean() + 0.5) / SUB
                # Within 400 km (Hawaii's islands round its middle, out at sea); else the country's main entity
                # (Sicily is Italy's, not Sardinia's; Tasmania Australia's).
                near = min(ces, key=lambda e: gc(la, lo, e["lat"], e["lon"]))
                main = max(ces, key=lambda e: e["size"])
                part_owner[p] = (near if gc(la, lo, near["lat"], near["lon"]) * 6371 < 400 else main)["dxcc"]
            else:
                part_owner[p] = 0
        else:
            part_owner[p] = 0

# Parts of a country with no entity's middle in it: the nearest entity, if within 1,500 km.
elat = np.radians([e["lat"] for e in land_ents])
elon = np.radians([e["lon"] for e in land_ents])
edx = np.array([e["dxcc"] for e in land_ents])


def nearest(lat, lon):
    la, lo = math.radians(lat), math.radians(lon)
    d = np.arccos(np.clip(np.sin(la) * np.sin(elat) + np.cos(la) * np.cos(elat) * np.cos(elon - lo), -1, 1)) * 6371
    i = int(np.argmin(d))
    return int(edx[i]) if d[i] < 1500 else 0


owner_sub = np.zeros_like(grid)
lut = np.zeros(len(parts) + 1, dtype=np.int32)
for p, o in part_owner.items():
    lut[p] = o
owner_sub = lut[grid]
lon_of_col = -180 + (np.arange(COLS_SUB) + 0.5) / SUB
for p in split_parts:
    mask = grid == p
    east = mask & (lon_of_col[None, :] >= 60)
    owner_sub[mask] = EU_RUSSIA
    owner_sub[east] = AS_RUSSIA
orphan_parts = [p for p, o in part_owner.items() if o == 0]
for p in orphan_parts:
    rows, cols = np.nonzero(grid == p)
    if len(rows):
        r, c = rows[len(rows) // 2], cols[len(cols) // 2]
        owner_sub[grid == p] = nearest(TOP - (r + 0.5) / SUB, -180 + (c + 0.5) / SUB)

# ---- Down to 0.5 degrees: the entity most of each cell's land is in. ----
ROWS, COLS = ROWS_SUB // K, COLS_SUB // K
out = np.zeros((ROWS, COLS), dtype=np.int32)
blocks = owner_sub.reshape(ROWS, K, COLS, K).transpose(0, 2, 1, 3).reshape(ROWS, COLS, K * K)
for r in range(ROWS):
    for c in range(COLS):
        v = blocks[r, c]
        v = v[v > 0]
        if len(v):
            vals, counts = np.unique(v, return_counts=True)
            out[r, c] = vals[np.argmax(counts)]

# ---- Checks: places that must be the right entity. ----
def at(lat, lon):
    return int(out[int((TOP - lat) * RES), int((lon + 180) * RES)])

checks = {
    "Anchorage (Alaska 6)": (61.2, -149.9, 6), "Honolulu (Hawaii 110)": (21.3, -157.9, 110),
    "Kansas (USA 291)": (38.5, -98.0, 291), "New York (USA 291, not the UN)": (40.7, -74.0, 291),
    "Rome (Italy 248, not 1A/Vatican)": (41.9, 12.5, 248), "Bern (Switzerland 287)": (46.95, 7.45, 287),
    "Moscow (European Russia 54)": (55.75, 37.6, 54), "Novosibirsk (Asiatic Russia 15)": (55.0, 82.9, 15),
    "Kaliningrad (126)": (54.7, 20.5, 126), "Corsica (214)": (42.15, 9.1, 214), "Sicily (Italy 248)": (37.5, 14.0, 248),
    "Sydney (Australia 150)": (-33.9, 151.0, 150), "Tasmania (Australia 150)": (-42.0, 146.6, 150),
    "Madrid (Spain 281)": (40.4, -3.7, 281), "French Guiana (63)": (4.0, -53.0, 63), "Spitsbergen (259)": (78.5, 16.0, 259),
    "Istanbul Europe (European Turkey 390)": (41.1, 28.6, 390), "Ankara (Asiatic Turkey 390?)": (39.9, 32.85, 390),
    "Tokyo (Japan 339)": (35.7, 139.7, 339), "Kauai (Hawaii 110)": (22.05, -159.5, 110), "Hilo (Hawaii 110)": (19.7, -155.1, 110),
    "Sardinia (225)": (40.0, 9.0, 225), "Long Island (USA 291)": (40.8, -73.0, 291), "Vancouver Is. (Canada 1)": (49.6, -125.5, 1), "North Island NZ (170)": (-38.0, 175.5, 170),
}
bad = 0
for k, (la, lo, want) in checks.items():
    got = at(la, lo)
    name = by_dxcc.get(got, {}).get("name", "none")
    flag = "ok " if got == want else "BAD"
    bad += got != want
    print(f"  {flag} {k}: {got} {name}")
present = set(np.unique(out)) - {0}
orph = [e for e in ents if e["dxcc"] not in present]
print(f"entities with land: {len(present)} of {len(ents)}; drawn as dots: {len(orph)}")

# ---- Run lengths: (length, entity) as varints, base64. ----
flat = out.ravel()
buf = bytearray()


def varint(n):
    while True:
        b = n & 127
        n >>= 7
        buf.append(b | (128 if n else 0))
        if not n:
            break


i = 0
while i < len(flat):
    j = i
    while j < len(flat) and flat[j] == flat[i]:
        j += 1
    varint(j - i)
    varint(int(flat[i]))
    i = j
b64 = base64.b64encode(bytes(buf)).decode()
open(out_path, "w", encoding="utf-8", newline="\n").write(
    "// Which DXCC entity each piece of land is, on a 0.5° grid lined up with the land grid (80°N to 58°S), from\n"
    "// Natural Earth 1:50m country outlines (public domain) by way of the world-atlas package, and the country file's\n"
    "// entities: a part of a country goes to the entity whose middle is in it (the biggest, if several are), and\n"
    "// European and Asiatic Russia split at 60°E. Cells are in order from the north-west, row by row, as runs of\n"
    "// (length, DXCC number, 0 for none), each a base-128 number (the high bit says another byte follows), in base64.\n"
    f"export const DXCC_TOP = {TOP};\nexport const DXCC_BOTTOM = {BOTTOM};\nexport const DXCC_RES = {RES};\n"
    f"export const DXCC_COLS = {COLS};\nexport const DXCC_RUNS =\n  \"{b64}\";\n"
)
print(f"wrote {out_path}: {len(b64) / 1024:.0f} kB of base64, {bad} checks wrong")
