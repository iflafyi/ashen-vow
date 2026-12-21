# Ashen Vow - procedural low-poly assets (Blender 4.0, headless).
# Run from project root:  blender -b --python blender/make_models.py -- assets
# Conventions: +Z up, 1 unit = 1 m, origin at feet / base centre, front = +Y.
# Exported as OBJ+MTL (forward -Z, up Y). Characters: one object per body part.
import bpy, sys, os, math, random
from mathutils import Vector, Matrix, Euler

TAU = 2 * math.pi
OUT = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "assets"
os.makedirs(OUT, exist_ok=True)

MATS = {
    "steel": (0.50, 0.51, 0.55), "dark": (0.14, 0.13, 0.15), "cape": (0.34, 0.14, 0.10),
    "leather": (0.30, 0.20, 0.12), "visor": (0.06, 0.055, 0.06), "blade": (0.80, 0.82, 0.88),
    "gold": (0.78, 0.60, 0.24), "husk": (0.40, 0.47, 0.36), "rag": (0.25, 0.23, 0.20),
    "eye": (1.0, 0.88, 0.32), "ember": (1.0, 0.42, 0.08), "crimson": (0.46, 0.09, 0.07),
    "bone": (0.84, 0.80, 0.68), "stone": (0.44, 0.43, 0.45), "stone_dark": (0.30, 0.29, 0.32),
    "stone_light": (0.58, 0.57, 0.55), "charcoal": (0.16, 0.15, 0.14), "ash": (0.46, 0.44, 0.42),
    "ash_cloak": (0.36, 0.35, 0.34), "wood": (0.36, 0.24, 0.14), "wood_dark": (0.22, 0.14, 0.08),
    "iron": (0.24, 0.23, 0.22), "rust": (0.46, 0.27, 0.16), "robe": (0.56, 0.62, 0.54),
    "robe_dark": (0.36, 0.42, 0.36), "glow_green": (0.55, 1.0, 0.45), "dirt": (0.27, 0.22, 0.16),
}


def get_mat(name):
    m = bpy.data.materials.get(name)
    if m is None:
        rgb = MATS[name]
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*rgb, 1.0)
        m.diffuse_color = (*rgb, 1.0)
    return m


def rot_matrix(rot):
    return Euler([math.radians(a) for a in rot], "XYZ").to_matrix()


# ---------- 2D helpers: ear clipping (loader fan-triangulates, so concave caps must be split) ----------
def _cross2(o, a, b):
    return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])


def _in_tri(p, a, b, c):
    d1, d2, d3 = _cross2(a, b, p), _cross2(b, c, p), _cross2(c, a, p)
    return not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0))


def ear_clip(pts):
    n = len(pts)
    idx = list(range(n))
    area = sum(_cross2((0, 0), pts[i], pts[(i + 1) % n]) for i in range(n))
    if area < 0:
        idx.reverse()
    tris = []
    guard = 0
    while len(idx) > 3 and guard < 5000:
        guard += 1
        m = len(idx)
        for k in range(m):
            i0, i1, i2 = idx[(k - 1) % m], idx[k], idx[(k + 1) % m]
            a, b, c = pts[i0], pts[i1], pts[i2]
            if _cross2(a, b, c) <= 1e-12:
                continue
            if any(_in_tri(pts[j], a, b, c) for j in idx if j not in (i0, i1, i2)):
                continue
            tris.append((i0, i1, i2))
            del idx[k]
            break
        else:
            break
    if len(idx) == 3:
        tris.append(tuple(idx))
    return tris


# ---------- Part: accumulates geometry for one output object ----------
class Part:
    def __init__(self, name):
        self.name = name
        self.V = []   # Vector list
        self.F = []   # (vertex index list, material name)

    def add(self, pts, faces, mat):
        base = len(self.V)
        self.V.extend(Vector(p) for p in pts)
        for f in faces:
            self.F.append(([base + i for i in f], mat))
        return base

    def mark(self):
        return len(self.V)

    def rot_since(self, start, rot, pivot=(0, 0, 0)):
        R = rot_matrix(rot)
        p = Vector(pivot)
        for i in range(start, len(self.V)):
            self.V[i] = R @ (self.V[i] - p) + p

    def shift(self, d):
        d = Vector(d)
        self.V = [v + d for v in self.V]

    def bounds(self):
        xs = [v.x for v in self.V]
        ys = [v.y for v in self.V]
        zs = [v.z for v in self.V]
        return Vector((min(xs), min(ys), min(zs))), Vector((max(xs), max(ys), max(zs)))

    def bottom_centre(self):
        lo, hi = self.bounds()
        return Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))

    def align(self, mode, target):
        """Shift so the bbox top-centre ('top') or bottom-centre ('bottom') sits on target.
        The game rotates limbs about top-centre and heads about bottom-centre."""
        lo, hi = self.bounds()
        z = hi.z if mode == "top" else lo.z
        anchor = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, z))
        self.shift(Vector(target) - anchor)

    def tris(self):
        return sum(len(f) - 2 for f, _ in self.F)


def parts(*names):
    return {n: Part(n) for n in names}


def place(part, pts, faces, mat, c=(0, 0, 0), rot=(0, 0, 0), M=None):
    R = M if M is not None else rot_matrix(rot)
    c = Vector(c)
    part.add([R @ Vector(p) + c for p in pts], faces, mat)


# ---------- primitives ----------
def box(part, c, size, mat, rot=(0, 0, 0), top=(1, 1), bot=(1, 1)):
    hx, hy, hz = size[0] / 2, size[1] / 2, size[2] / 2
    cr = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    pts = [(x * hx * bot[0], y * hy * bot[1], -hz) for x, y in cr] + \
          [(x * hx * top[0], y * hy * top[1], hz) for x, y in cr]
    faces = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    place(part, pts, faces, mat, c, rot)


def lathe(part, c, prof, mat, n=8, rot=(0, 0, 0), sx=1.0, sy=1.0, M=None):
    """Revolve profile [(radius, z), ...] (bottom->top) around local Z. Returns (start, end) vertex range."""
    pts, rings = [], []
    for r, z in prof:
        if r < 1e-6:
            rings.append([len(pts)])
            pts.append((0.0, 0.0, z))
        else:
            ring = []
            for i in range(n):
                a = TAU * i / n
                ring.append(len(pts))
                pts.append((math.cos(a) * r * sx, math.sin(a) * r * sy, z))
            rings.append(ring)
    faces = []
    for k in range(len(rings) - 1):
        A, B = rings[k], rings[k + 1]
        if len(A) == 1 and len(B) == 1:
            continue
        if len(A) == 1:
            for i in range(n):
                faces.append((A[0], B[i], B[(i + 1) % n]))
        elif len(B) == 1:
            for i in range(n):
                faces.append((A[i], A[(i + 1) % n], B[0]))
        else:
            for i in range(n):
                j = (i + 1) % n
                faces.append((A[i], A[j], B[j], B[i]))
    if len(rings[0]) > 1:
        faces.append(tuple(rings[0]))
    if len(rings[-1]) > 1:
        faces.append(tuple(rings[-1]))
    start = len(part.V)
    place(part, pts, faces, mat, c, rot, M)
    return start, len(part.V)


def sphere(part, c, rad, mat, seg=8, rings=6):
    rx, ry, rz = (rad, rad, rad) if isinstance(rad, (int, float)) else rad
    prof = [(math.sin(math.pi * i / rings), rz * math.cos(math.pi * i / rings)) for i in range(rings + 1)]
    return lathe(part, c, prof, mat, n=seg, sx=rx, sy=ry)


def tube(part, p0, p1, r0, r1, mat, n=6):
    p0, p1 = Vector(p0), Vector(p1)
    d = p1 - p0
    L = d.length
    d = d.normalized()
    u = d.orthogonal().normalized()
    v = d.cross(u)
    M = Matrix(((u.x, v.x, d.x), (u.y, v.y, d.y), (u.z, v.z, d.z)))
    return lathe(part, p0, [(r0, 0.0), (r1, L)], mat, n=n, M=M)


def extrude(part, pts, a, b, mat, axis="z"):
    """Extrude 2D polygon between a and b along axis. pts are (u,v) in the other two axes:
    z: (x,y); x: (y,z); y: (x,z)."""
    def P(u, v, w):
        if axis == "z":
            return (u, v, w)
        if axis == "x":
            return (w, u, v)
        return (u, w, v)
    n = len(pts)
    V = [P(u, v, a) for u, v in pts] + [P(u, v, b) for u, v in pts]
    F = []
    for i in range(n):
        j = (i + 1) % n
        F.append((i, j, n + j, n + i))
    for t in ear_clip(pts):
        F.append((t[0], t[2], t[1]))
        F.append((n + t[0], n + t[1], n + t[2]))
    part.add(V, F, mat)


def rock(part, xy, r, mat, seed, seg=7, rings=4):
    rnd = random.Random(seed)
    c = (xy[0], xy[1], 0.55 * r)
    s, e = sphere(part, c, (r, r * 0.9, r * 0.7), mat, seg=seg, rings=rings)
    for i in range(s, e):
        k = 1 + rnd.uniform(-0.18, 0.18)
        part.V[i] = (part.V[i] - Vector(c)) * k + Vector(c)


def jag_top(part, c, r, z, n, mat, rnd):
    """Broken jagged crown on a column whose top ring is at height z (radius r)."""
    V = []
    for i in range(n):
        a = TAU * i / n
        V.append((math.cos(a) * r, math.sin(a) * r, z))
        a2 = TAU * (i + 0.5) / n
        rr = r * rnd.uniform(0.5, 0.85)
        V.append((math.cos(a2) * rr, math.sin(a2) * rr, z + rnd.uniform(0.1, 0.4)))
    V.append((0.0, 0.0, z + 0.12))
    m = len(V) - 1
    F = [(k, (k + 1) % (2 * n), m) for k in range(2 * n)]
    part.add([(x + c[0], y + c[1], zz + c[2]) for x, y, zz in V], F, mat)


# ---------- export ----------
def build_object(part):
    me = bpy.data.meshes.new(part.name)
    names, faces, idxs = [], [], []
    for f, m in part.F:
        if m not in names:
            names.append(m)
        faces.append(f)
        idxs.append(names.index(m))
    me.from_pydata([tuple(v) for v in part.V], [], faces)
    me.update()
    assert len(me.polygons) == len(faces), part.name
    for m in names:
        me.materials.append(get_mat(m))
    for poly, k in zip(me.polygons, idxs):
        poly.material_index = k
    ob = bpy.data.objects.new(part.name, me)
    bpy.context.collection.objects.link(ob)
    return ob


def export(name, plist):
    objs = [build_object(p) for p in plist]
    bpy.ops.object.select_all(action="DESELECT")
    for ob in objs:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.wm.obj_export(filepath=os.path.join(OUT, name + ".obj"), export_selected_objects=True,
                          export_uv=False, export_normals=False, export_materials=True,
                          forward_axis="NEGATIVE_Z", up_axis="Y")
    for p in plist:
        print("PART %-14s %-14s tris=%d" % (name, p.name, p.tris()))
    for ob in objs:
        me = ob.data
        bpy.data.objects.remove(ob, do_unlink=True)
        bpy.data.meshes.remove(me)


ORDER = ["body", "head", "arm_l", "arm_r", "leg_l", "leg_r"]

# ---------- characters ----------
def make_knight():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.80, 0.80), (0.88, 0.95), (0.76, 1.08), (0.92, 1.25), (1.0, 1.42),
                         (0.78, 1.53), (0.42, 1.58)], "steel", n=8, sx=0.23, sy=0.15)
    box(b, (0, 0, 0.97), (0.46, 0.33, 0.07), "leather")
    box(b, (0, 0.165, 0.97), (0.06, 0.03, 0.06), "gold")
    box(b, (0, 0.17, 0.76), (0.24, 0.04, 0.62), "cape")          # tabard
    box(b, (0, -0.19, 0.85), (0.46, 0.04, 1.25), "cape", rot=(-5, 0, 0))  # cape
    lathe(b, (0, 0, 1.47), [(0.16, 0.0), (0.19, 0.07), (0.17, 0.13)], "steel", n=8, sy=0.9)

    h = d["head"]
    lathe(h, (0, 0, 0), [(0.12, 0.0), (0.15, 0.06), (0.155, 0.2), (0.15, 0.27), (0.13, 0.32),
                         (0.0, 0.34)], "steel", n=8, sy=0.95)
    box(h, (0, 0.135, 0.18), (0.2, 0.07, 0.12), "visor")
    box(h, (0, 0.165, 0.2), (0.15, 0.02, 0.03), "dark")
    box(h, (0, 0.15, 0.28), (0.26, 0.04, 0.03), "steel")
    box(h, (0, 0.0, 0.36), (0.04, 0.3, 0.05), "crimson")
    h.align("bottom", (0, 0, 1.46))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        x = 0.42 * s
        lathe(a, (x, 0, 1.4), [(0.13, -0.05), (0.15, 0.0), (0.13, 0.06), (0.0, 0.09)], "steel", n=8)
        tube(a, (x, 0, 1.36), (x, 0, 1.0), 0.08, 0.07, "steel")
        box(a, (x, 0.04, 1.02), (0.11, 0.09, 0.09), "steel")
        tube(a, (x, 0, 0.98), (x * 1.02, 0, 0.8), 0.07, 0.055, "steel")
        lathe(a, (x * 1.02, 0, 0.7), [(0.06, -0.08), (0.065, 0.0), (0.055, 0.06)], "leather", n=6)
        box(a, (x * 1.02, 0.03, 0.72), (0.1, 0.06, 0.1), "dark")
        if s < 0:   # kite shield strapped to left forearm
            kite = [(0.04, 1.22), (0.2, 1.1), (0.18, 0.9), (0.04, 0.64), (-0.1, 0.9), (-0.1, 1.1)]
            extrude(a, kite, -0.53, -0.5, "steel", axis="x")
            inset = [(0.04, 1.16), (0.16, 1.06), (0.14, 0.9), (0.04, 0.7), (-0.06, 0.9), (-0.06, 1.06)]
            extrude(a, inset, -0.55, -0.53, "crimson", axis="x")
            lathe(a, (-0.56, 0.04, 0.95), [(0.05, -0.01), (0.05, 0.01)],
                  "gold", n=6, rot=(0, 90, 0))
        a.align("top", (x, 0, 1.46))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = 0.13 * s
        tube(lg, (x, 0, 0.92), (x, 0, 0.5), 0.1, 0.09, "dark")
        box(lg, (x, 0.09, 0.72), (0.13, 0.03, 0.3), "steel")
        tube(lg, (x, 0, 0.5), (x, 0, 0.14), 0.09, 0.075, "steel")
        box(lg, (x, 0.03, 0.08), (0.14, 0.3, 0.16), "leather")
        lg.align("top", (x, 0, 0.9))
    return [d[k] for k in ORDER]


def make_husk():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 1.0), [(0.75, -0.2), (0.95, -0.05), (0.9, 0.1), (0.7, 0.25), (0.35, 0.33)],
          "husk", n=7, sx=0.17, sy=0.13, rot=(-20, 0, 0))
    lathe(b, (0, 0, 0.85), [(0.7, -0.12), (1.0, -0.02), (0.9, 0.12)], "rag", n=7, sx=0.2, sy=0.16)
    sphere(b, (0, -0.12, 1.18), (0.13, 0.12, 0.13), "husk")

    h = d["head"]
    sphere(h, (0, 0, 0.13), (0.1, 0.11, 0.13), "husk")
    lathe(h, (0, 0, 0), [(0.12, 0.0), (0.15, 0.08), (0.14, 0.2), (0.1, 0.3), (0.0, 0.34)], "rag", n=8, sy=0.9)
    sphere(h, (-0.045, 0.125, 0.17), 0.02, "eye", seg=6, rings=4)
    sphere(h, (0.045, 0.125, 0.17), 0.02, "eye", seg=6, rings=4)
    h.align("bottom", (0, 0.12, 1.22))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        tube(a, (s * 0.2, 0.02, 1.2), (s * 0.27, 0.12, 0.78), 0.065, 0.05, "husk", n=5)
        tube(a, (s * 0.27, 0.12, 0.78), (s * 0.29, 0.16, 0.42), 0.05, 0.035, "husk", n=5)
        for dx in (-0.03, 0.0, 0.03):
            tube(a, (s * 0.29, 0.16, 0.42), (s * 0.29 + dx, 0.18, 0.26), 0.02, 0.004, "bone", n=3)
        a.align("top", (s * 0.2, 0, 1.27))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = s * 0.1
        tube(lg, (x, 0, 0.82), (x, 0.02, 0.42), 0.06, 0.045, "rag", n=5)
        tube(lg, (x, 0.02, 0.42), (x, 0, 0.04), 0.045, 0.035, "husk", n=5)
        box(lg, (x, 0.05, 0.03), (0.09, 0.2, 0.06), "rag")
        lg.align("top", (x, 0, 0.8))
    return [d[k] for k in ORDER]


def make_archer():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.78, 0.8), (0.85, 0.95), (0.7, 1.1), (0.9, 1.3), (0.95, 1.45),
                         (0.6, 1.55), (0.35, 1.6)], "leather", n=8, sx=0.2, sy=0.15)
    box(b, (0, -0.17, 1.0), (0.42, 0.04, 1.1), "rag", rot=(-4, 0, 0))
    box(b, (0, 0, 0.9), (0.44, 0.34, 0.07), "dark")
    tube(b, (0.1, -0.15, 1.45), (0.12, -0.2, 0.95), 0.05, 0.055, "leather")
    for dx in (-0.03, 0.0, 0.03):
        tube(b, (0.1, -0.16, 1.4), (0.1 + dx * 0.5 + 0.02, -0.16, 1.66), 0.012, 0.004, "bone", n=3)

    h = d["head"]
    lathe(h, (0, 0, 0), [(0.12, 0.0), (0.15, 0.1), (0.15, 0.22), (0.1, 0.32), (0.0, 0.4)], "rag", n=8, sy=0.95)
    sphere(h, (0, 0.13, 0.2), (0.07, 0.035, 0.09), "bone")
    h.align("bottom", (0, 0, 1.42))

    a = d["arm_l"]
    tube(a, (-0.22, 0, 1.36), (-0.25, 0.04, 1.02), 0.065, 0.055, "leather", n=5)
    tube(a, (-0.25, 0.04, 1.02), (-0.3, 0.12, 0.9), 0.055, 0.045, "leather", n=5)
    sphere(a, (-0.3, 0.13, 0.87), 0.05, "rag", seg=6, rings=4)
    hx, hy, hz = -0.3, 0.13, 0.87
    bow = [(hx, hy + 0.1 - 0.1 * t * t, hz + 0.5 * t) for t in [-1 + 2 * i / 6 for i in range(7)]]
    for p0, p1 in zip(bow, bow[1:]):
        tube(a, p0, p1, 0.014, 0.014, "leather", n=4)
    tube(a, bow[0], bow[-1], 0.004, 0.004, "bone", n=3)
    a.align("top", (-0.22, 0, 1.42))

    a = d["arm_r"]
    tube(a, (0.22, 0, 1.36), (0.24, 0, 1.02), 0.065, 0.055, "leather", n=5)
    tube(a, (0.24, 0, 1.02), (0.26, 0.02, 0.86), 0.055, 0.045, "leather", n=5)
    sphere(a, (0.26, 0.02, 0.83), 0.045, "rag", seg=6, rings=4)
    a.align("top", (0.22, 0, 1.42))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = s * 0.11
        tube(lg, (x, 0, 0.9), (x, 0, 0.42), 0.08, 0.07, "leather")
        box(lg, (x, 0.03, 0.1), (0.14, 0.28, 0.2), "dark")
        lg.align("top", (x, 0, 0.88))
    return [d[k] for k in ORDER]


def make_brute():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.8, 0.9), (0.95, 1.05), (0.85, 1.25), (1.0, 1.55), (1.05, 1.75),
                         (0.8, 1.9), (0.5, 1.97)], "rag", n=8, sx=0.36, sy=0.25)
    box(b, (0, 0.24, 1.5), (0.5, 0.1, 0.6), "iron", top=(0.9, 0.9))
    box(b, (0, 0.24, 1.08), (0.4, 0.08, 0.3), "iron")
    box(b, (0, -0.27, 1.5), (0.5, 0.08, 0.5), "iron")

    h = d["head"]
    lathe(h, (0, 0, 0), [(0.2, 0.0), (0.23, 0.12), (0.22, 0.28), (0.15, 0.36), (0.0, 0.4)], "iron", n=8, sy=0.95)
    box(h, (0, 0.2, 0.2), (0.3, 0.04, 0.05), "visor")
    box(h, (0, 0.2, 0.1), (0.2, 0.08, 0.2), "iron")
    for s in (-1, 1):
        tube(h, (s * 0.18, 0, 0.3), (s * 0.3, 0.04, 0.45), 0.05, 0.012, "bone", n=5)
    h.align("bottom", (0, 0, 1.9))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        x = 0.5 * s
        lathe(a, (x, 0, 1.72), [(0.22, -0.05), (0.25, 0.02), (0.2, 0.1), (0.0, 0.13)], "iron", n=8)
        tube(a, (x, 0, 1.7), (x * 1.04, 0, 1.25), 0.14, 0.12, "rag", n=6)
        tube(a, (x * 1.04, 0, 1.25), (x * 1.04, 0.02, 0.92), 0.12, 0.1, "rag", n=6)
        sphere(a, (x * 1.04, 0.02, 0.85), (0.12, 0.11, 0.13), "stone_dark")
        if s < 0:   # tower shield held in left hand
            box(a, (-0.7, 0.06, 0.95), (0.06, 0.6, 1.05), "iron")
            box(a, (-0.735, 0.06, 0.95), (0.03, 0.5, 0.95), "rust")
        a.align("top", (x, 0, 1.82))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = 0.2 * s
        tube(lg, (x, 0, 1.05), (x, 0, 0.1), 0.15, 0.12, "iron", n=6)
        box(lg, (x, 0.04, 0.08), (0.3, 0.42, 0.16), "leather")
        lg.align("top", (x, 0, 1.0))

    # stone maul: grip at the bottom of arm_r, head resting near the ground
    g = d["arm_r"].bottom_centre()
    w = Part("weapon")
    tube(w, (0, 0, 0.1), (0, 0, -0.6), 0.035, 0.03, "wood", n=5)
    box(w, (0, 0, -0.66), (0.26, 0.34, 0.22), "stone")
    box(w, (0, 0, -0.66), (0.28, 0.36, 0.05), "iron")
    w.shift(g)
    return [d[k] for k in ORDER] + [w]


def make_warden():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.9, 1.45), (1.05, 1.6), (0.95, 1.85), (1.1, 2.15), (1.05, 2.4), (0.6, 2.62),
                         (0.4, 2.7)], "charcoal", n=8, sx=0.55, sy=0.4)
    box(b, (0, 0.4, 2.0), (0.9, 0.12, 0.8), "crimson", top=(0.85, 0.9))
    sphere(b, (0, 0.4, 2.25), (0.22, 0.14, 0.24), "ember")
    box(b, (0, -0.44, 2.2), (0.2, 0.1, 0.5), "crimson")

    h = d["head"]
    sphere(h, (0, 0, 0.28), 0.3, "charcoal")
    box(h, (0, 0.22, 0.26), (0.36, 0.12, 0.36), "crimson")
    sphere(h, (-0.12, 0.3, 0.4), 0.05, "ember", seg=6, rings=4)
    sphere(h, (0.12, 0.3, 0.4), 0.05, "ember", seg=6, rings=4)
    for s in (-1, 1):
        tube(h, (s * 0.25, 0, 0.5), (s * 0.42, -0.02, 0.7), 0.08, 0.01, "bone", n=5)
    h.align("bottom", (0, 0, 2.52))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        x = 0.8 * s
        lathe(a, (x, 0, 2.4), [(0.38, -0.1), (0.42, 0.0), (0.35, 0.12), (0.0, 0.18)], "crimson", n=8)
        tube(a, (x, 0, 2.4), (x * 1.12, 0, 1.8), 0.22, 0.18, "charcoal", n=7)
        tube(a, (x * 1.12, 0, 1.8), (x * 1.12, 0.05, 1.2), 0.2, 0.16, "charcoal", n=7)
        box(a, (x * 1.12, 0.16, 1.5), (0.26, 0.1, 0.5), "crimson")
        sphere(a, (x * 1.12, 0.05, 1.0), (0.3, 0.28, 0.28), "stone_dark")
        for dx in (-0.12, 0.12):
            tube(a, (x * 1.12 + dx, 0.2, 1.08), (x * 1.12 + dx, 0.4, 1.1), 0.04, 0.005, "bone", n=4)
        a.align("top", (x, 0, 2.5))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = 0.4 * s
        tube(lg, (x, 0, 1.55), (x, 0, 0.2), 0.24, 0.2, "charcoal", n=7)
        box(lg, (x, 0.18, 0.9), (0.3, 0.1, 0.5), "crimson")
        box(lg, (x, 0.1, 0.1), (0.46, 0.6, 0.2), "charcoal")
        lg.align("top", (x, 0, 1.5))
    return [d[k] for k in ORDER]


def make_abbot():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.52, 0.0), (0.46, 0.3), (0.34, 0.8), (0.28, 1.2), (0.26, 1.6), (0.25, 2.0),
                         (0.23, 2.25), (0.14, 2.35)], "robe", n=8, sy=0.8)
    lathe(b, (0, 0, 1.18), [(0.28, 0.0), (0.3, 0.05), (0.28, 0.1)], "robe_dark", n=8, sy=0.85)
    box(b, (0, -0.22, 1.85), (0.46, 0.03, 1.0), "robe_dark")
    for k in range(5):
        a = TAU * k / 5 + 0.3
        box(b, (math.cos(a) * 0.46, math.sin(a) * 0.36, 0.14), (0.1, 0.03, 0.3), "rag",
            rot=(0, 0, math.degrees(a)))

    h = d["head"]
    sphere(h, (0, 0, 0.2), (0.11, 0.1, 0.13), "bone")
    lathe(h, (0, 0, 0), [(0.05, 0.0), (0.06, 0.1)], "robe_dark", n=6)
    lathe(h, (0, 0, 0.14), [(0.16, 0.0), (0.17, 0.1), (0.13, 0.3), (0.07, 0.5), (0.0, 0.6)], "robe", n=8, sy=0.9)
    lathe(h, (0, 0, 0.1), [(0.165, 0.0), (0.175, 0.03), (0.165, 0.06)], "gold", n=8, sy=0.9)
    box(h, (0, 0.16, 0.26), (0.2, 0.04, 0.2), "bone")
    sphere(h, (-0.05, 0.2, 0.3), 0.02, "visor", seg=6, rings=4)
    sphere(h, (0.05, 0.2, 0.3), 0.02, "visor", seg=6, rings=4)
    h.align("bottom", (0, 0, 2.3))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        x = 0.3 * s
        tube(a, (x, 0, 2.2), (x * 1.27, 0.03, 1.45), 0.13, 0.09, "robe", n=6)
        tube(a, (x * 1.27, 0.03, 1.45), (x * 1.33, 0.05, 1.3), 0.06, 0.03, "bone", n=4)
        for dx in (-0.03, 0.0, 0.03):
            tube(a, (x * 1.33, 0.05, 1.3), (x * 1.33 + dx, 0.05, 1.12), 0.014, 0.006, "bone", n=3)
        a.align("top", (x, 0, 2.25))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = 0.12 * s
        tube(lg, (x, 0, 1.0), (x, 0, 0.05), 0.09, 0.08, "robe_dark", n=5)
        box(lg, (x, 0.1, 0.03), (0.1, 0.22, 0.06), "bone")
        lg.align("top", (x, 0, 1.0))

    # staff planted at the ground, held in the right hand (grip = bottom of arm_r)
    g = d["arm_r"].bottom_centre()
    w = Part("weapon")
    tube(w, (0, 0, -1.12), (0, 0, 1.9), 0.03, 0.025, "wood_dark", n=5)
    sphere(w, (0, 0, 1.95), 0.1, "glow_green", seg=6, rings=4)
    w.shift(g)
    return [d[k] for k in ORDER] + [w]


def make_king():
    d = parts(*ORDER)
    b = d["body"]
    lathe(b, (0, 0, 0), [(0.9, 1.7), (1.0, 1.95), (0.9, 2.2), (1.0, 2.45), (0.7, 2.62), (0.45, 2.68)],
          "ash", n=8, sx=0.3, sy=0.2)
    lathe(b, (0, 0, 1.72), [(1.0, 0), (1.05, 0.05), (1.0, 0.1)], "gold", n=8, sx=0.3, sy=0.2)
    box(b, (0, 0.2, 2.1), (0.18, 0.04, 0.26), "gold")
    cloak = [(-0.38, 2.65), (0.38, 2.65), (0.45, 1.8), (0.3, 1.3), (0.22, 1.0), (0.08, 1.35),
             (-0.08, 0.9), (-0.22, 1.3), (-0.4, 1.0), (-0.45, 1.8)]
    extrude(b, cloak, -0.28, -0.24, "ash_cloak", axis="y")

    h = d["head"]
    lathe(h, (0, 0, 0), [(0.1, 0.0), (0.15, 0.1), (0.16, 0.22), (0.12, 0.32), (0.0, 0.36)], "ash", n=8, sy=0.9)
    lathe(h, (0, 0, 0.28), [(0.165, 0.0), (0.175, 0.04), (0.16, 0.08)], "gold", n=8, sy=0.9)
    for k in range(5):
        a = TAU * k / 5
        bx, by = math.cos(a) * 0.165, math.sin(a) * 0.165 * 0.9
        tip = 0.52 + 0.1 * (k % 2)
        tube(h, (bx, by, 0.3), (math.cos(a) * 0.13, math.sin(a) * 0.12, tip), 0.035, 0.005, "gold", n=4)
        sphere(h, (bx * 0.9, by * 0.9, 0.36), 0.03, "ember", seg=6, rings=4)
    h.align("bottom", (0, 0, 2.72))

    for s in (-1, 1):
        a = d["arm_l"] if s < 0 else d["arm_r"]
        x = 0.55 * s
        lathe(a, (x, 0, 2.5), [(0.25, -0.1), (0.28, 0.0), (0.22, 0.1), (0.0, 0.16)], "ash", n=8)
        lathe(a, (x, 0, 2.42), [(0.29, -0.02), (0.3, 0.02), (0.29, 0.04)], "gold", n=8)
        if s > 0:   # right arm reaches forward to hold the greatsword
            tube(a, (x, 0, 2.5), (0.6, 0.12, 1.95), 0.12, 0.1, "ash", n=6)
            tube(a, (0.6, 0.12, 1.95), (0.62, 0.18, 1.7), 0.1, 0.085, "ash", n=6)
            box(a, (0.62, 0.2, 1.64), (0.16, 0.16, 0.14), "gold")
        else:
            tube(a, (x, 0, 2.5), (-0.6, 0, 1.95), 0.12, 0.1, "ash", n=6)
            tube(a, (-0.6, 0, 1.95), (-0.6, 0, 1.45), 0.1, 0.085, "ash", n=6)
            box(a, (-0.6, 0, 1.38), (0.16, 0.16, 0.14), "gold")
        a.align("top", (x, 0, 2.6))

    for s in (-1, 1):
        lg = d["leg_l"] if s < 0 else d["leg_r"]
        x = 0.22 * s
        tube(lg, (x, 0, 1.78), (x, 0, 0.15), 0.14, 0.12, "steel", n=6)
        box(lg, (x, 0.14, 1.0), (0.2, 0.08, 0.22), "gold")
        box(lg, (x, 0.04, 0.07), (0.18, 0.34, 0.14), "steel")
        lg.align("top", (x, 0, 1.75))

    # very large greatsword: built along +Z from the grip, then tilted so the tip reaches the ground
    g = d["arm_r"].bottom_centre()
    w = Part("weapon")
    m0 = w.mark()
    tube(w, (0, 0, -0.3), (0, 0, 0), 0.03, 0.03, "leather", n=5)
    box(w, (0, 0, 0.0), (0.36, 0.06, 0.06), "gold")
    box(w, (0, 0, 1.3), (0.2, 0.05, 2.6), "blade", top=(0.3, 1.0))
    sphere(w, (0, 0, -0.34), 0.05, "gold", seg=6, rings=4)
    w.rot_since(m0, (-130, 0, 0))
    w.shift(g)
    return [d[k] for k in ORDER] + [w]


# ---------- props (single object each, origin at base centre) ----------
def make_sword():
    p = Part("sword")
    box(p, (0, 0, 0), (0.34, 0.05, 0.05), "gold")
    extrude(p, [(-0.035, 0.08), (0.035, 0.08), (0.035, 1.0), (0.0, 1.12), (-0.035, 1.0)], -0.01, 0.01,
            "blade", axis="z")
    tube(p, (0, -0.2, 0), (0, 0, 0), 0.018, 0.018, "leather", n=6)
    sphere(p, (0, -0.22, 0), 0.035, "gold")
    return p


def make_shrine():
    p = Part("shrine")
    lathe(p, (0, 0, 0), [(1.12, 0.0), (1.14, 0.12), (1.06, 0.22)], "stone", n=8)
    lathe(p, (0, 0, 0.22), [(0.8, 0.0), (0.78, 0.14)], "stone_light", n=8)
    for k in range(8):
        a = TAU * k / 8 + 0.2
        box(p, (math.cos(a) * 0.95, math.sin(a) * 0.95, 0.5), (0.2, 0.22, 0.9), "stone_dark",
            rot=(0, 0, math.degrees(a)), top=(0.6, 0.7))
    lathe(p, (0, 0, 0.36), [(0.7, 0.0), (0.55, 0.12), (0.3, 0.22), (0.0, 0.26)], "ash", n=8)
    sphere(p, (0.15, 0.1, 0.66), 0.09, "ember", seg=6, rings=4)
    sphere(p, (-0.2, -0.05, 0.62), 0.08, "ember", seg=6, rings=4)
    sphere(p, (0.02, -0.22, 0.6), 0.07, "ember", seg=6, rings=4)
    sphere(p, (-0.05, 0.18, 0.6), 0.08, "charcoal", seg=6, rings=4)
    box(p, (0, 0, 0.85), (0.1, 0.02, 0.9), "blade", bot=(0.3, 1.0))
    box(p, (0, 0, 1.32), (0.34, 0.05, 0.05), "gold")
    tube(p, (0, 0, 1.34), (0, 0, 1.65), 0.022, 0.022, "leather", n=5)
    sphere(p, (0, 0, 1.7), 0.04, "gold")
    return p


def make_wall():
    p = Part("wall")
    rnd = random.Random(7)
    rows = 5
    rh = 2.6 / rows
    for r in range(rows):
        z0, z1 = r * rh, (r + 1) * rh
        x = -1.0
        first = True
        while x < 0.999:
            w = 0.22 if (r % 2 and first) else rnd.choice([0.42, 0.5, 0.58])
            x2 = min(x + w, 1.0)
            if 1.0 - x2 < 0.18:
                x2 = 1.0
            top = z1 if r < rows - 1 else z1 - rnd.uniform(0.0, 0.25)
            xa = x if x == -1.0 else x + 0.01
            xb = x2 if x2 == 1.0 else x2 - 0.01
            yoff = rnd.uniform(-0.02, 0.02)
            box(p, ((xa + xb) / 2, yoff, (z0 + top) / 2), (xb - xa, 0.7, top - z0 - 0.02), "stone")
            x = x2
            first = False
    for (sx, sz) in [(-0.6, 1.1), (0.3, 0.5), (0.7, 2.0), (-0.1, 1.9)]:
        box(p, (sx, 0.36, sz), (0.22, 0.08, 0.16), "stone_dark", rot=(0, 0, rnd.uniform(-8, 8)))
    return p


def make_pillar():
    p = Part("pillar")
    box(p, (0, 0, 0.15), (0.9, 0.9, 0.3), "stone_light", top=(0.85, 0.85))
    lathe(p, (0, 0, 0.3), [(0.36, 0.0), (0.4, 0.04), (0.36, 0.08)], "stone", n=10)
    lathe(p, (0, 0, 0.38), [(0.3, 0.0), (0.27, 1.4), (0.26, 2.8), (0.26, 2.82)], "stone", n=10)
    lathe(p, (0, 0, 3.2), [(0.27, 0.0), (0.36, 0.08), (0.44, 0.18), (0.44, 0.2)], "stone_light", n=10)
    box(p, (0, 0, 3.45), (0.9, 0.9, 0.1), "stone_light")
    return p


def make_pillar_broken():
    p = Part("pillar_broken")
    rnd = random.Random(5)
    box(p, (0, 0, 0.15), (0.9, 0.9, 0.3), "stone_light", top=(0.85, 0.85))
    lathe(p, (0, 0, 0.3), [(0.3, 0.0), (0.27, 0.6), (0.26, 1.0), (0.24, 1.15)], "stone", n=10)
    jag_top(p, (0, 0, 0), 0.24, 1.15, 10, "stone", rnd)
    rock(p, (0.55, 0.25), 0.16, "stone_dark", 6)
    rock(p, (-0.5, -0.3), 0.2, "stone", 7)
    rock(p, (0.35, -0.5), 0.12, "stone_light", 8)
    return p


def branch(p, pts, r0, r1, mat, n=5):
    m = len(pts) - 1
    for i in range(m):
        ra = r0 + (r1 - r0) * i / m
        rb = r0 + (r1 - r0) * (i + 1) / m
        tube(p, pts[i], pts[i + 1], ra, rb, mat, n=n)


def make_tree():
    p = Part("tree")
    trunk = [(0, 0, 0), (0.1, 0.05, 1.2), (-0.05, 0.12, 2.4), (0.12, -0.05, 3.2), (0.1, -0.02, 3.9)]
    branch(p, trunk, 0.28, 0.05, "charcoal", n=6)
    branch(p, [(0.1, 0.05, 1.2), (0.9, 0.3, 2.0), (1.2, 0.5, 2.5)], 0.1, 0.03, "charcoal")
    branch(p, [(-0.05, 0.12, 2.4), (-0.9, -0.1, 3.0), (-1.1, -0.2, 3.6)], 0.09, 0.03, "charcoal")
    branch(p, [(0.12, -0.05, 3.2), (0.6, -0.6, 3.7)], 0.07, 0.02, "ash")
    branch(p, [(0.0, 0.05, 0.8), (-0.7, 0.4, 1.1)], 0.08, 0.02, "charcoal")
    branch(p, [(-0.05, 0.12, 2.4), (0.3, 0.6, 3.1)], 0.07, 0.02, "ash")
    branch(p, [(0.05, -0.05, 2.0), (0.5, -0.7, 2.4)], 0.07, 0.02, "charcoal")
    return p


def make_grave():
    p = Part("grave")
    m0 = p.mark()
    box(p, (0, 0, 0.5), (0.5, 0.14, 0.8), "stone_light")
    lathe(p, (0, 0, 0.9), [(0.25, -0.07), (0.25, 0.07)], "stone_light", n=8, rot=(90, 0, 0))
    p.rot_since(m0, (-10, 0, 0))
    lathe(p, (0, 0.05, 0.0), [(0.5, 0.0), (0.4, 0.1), (0.0, 0.14)], "dirt", n=8, sx=1.0, sy=0.6)
    return p


def make_brazier():
    p = Part("brazier")
    lathe(p, (0, 0, 0.85), [(0.1, 0.0), (0.22, 0.15), (0.36, 0.27)], "iron", n=8)
    lathe(p, (0, 0, 1.12), [(0.3, 0.0), (0.36, 0.05), (0.2, 0.1), (0.0, 0.1)], "ember", n=7)
    sphere(p, (0.1, 0.1, 1.2), 0.08, "ember", seg=6, rings=4)
    tube(p, (0, 0, 0.0), (0, 0, 0.9), 0.05, 0.05, "iron", n=6)
    for k in range(3):
        a = TAU * k / 3 + math.pi / 2
        tube(p, (0.12 * math.cos(a), 0.12 * math.sin(a), 0.9), (0.5 * math.cos(a), 0.5 * math.sin(a), 0.0),
             0.04, 0.025, "iron", n=5)
    return p


def make_crate():
    p = Part("crate")
    box(p, (-0.45, 0, 0.35), (0.7, 0.7, 0.7), "wood")
    for z in (0.2, 0.5):
        box(p, (-0.45, -0.36, z), (0.74, 0.03, 0.06), "iron")
    box(p, (-0.45, -0.36, 0.35), (0.06, 0.03, 0.7), "iron")
    lathe(p, (0.5, 0, 0), [(0.22, 0.0), (0.28, 0.12), (0.31, 0.4), (0.28, 0.7), (0.22, 0.82)], "wood", n=8)
    for z in (0.12, 0.7):
        lathe(p, (0.5, 0, z), [(0.28, -0.02), (0.31, 0.0), (0.28, 0.02)], "iron", n=8)
    return p


def make_rocks():
    p = Part("rocks")
    rock(p, (-0.35, 0.0), 0.3, "stone", 1)
    rock(p, (0.3, 0.1), 0.26, "stone_dark", 2)
    rock(p, (0.0, -0.35), 0.22, "stone_light", 3)
    rock(p, (-0.1, 0.4), 0.18, "stone", 4)
    return p


def make_statue():
    p = Part("statue")
    box(p, (0, 0, 0.35), (1.1, 1.1, 0.7), "stone_dark", top=(0.9, 0.9))
    box(p, (0, 0, 0.73), (0.9, 0.9, 0.06), "stone_light")
    box(p, (0, 0.05, 1.36), (0.36, 0.22, 0.12), "stone")
    for s in (-1, 1):
        box(p, (0.12 * s, 0.0, 1.1), (0.16, 0.2, 0.46), "stone")
        box(p, (0.12 * s, 0.2, 0.8), (0.16, 0.42, 0.12), "stone")
    lathe(p, (0, 0, 1.4), [(0.2, 0.0), (0.19, 0.2), (0.17, 0.4), (0.15, 0.52)], "stone", n=8, sy=0.7)
    sphere(p, (0, 0.02, 2.02), (0.11, 0.12, 0.13), "stone")
    lathe(p, (0, 0.02, 1.98), [(0.13, 0.0), (0.14, 0.1), (0.1, 0.2), (0.0, 0.26)], "stone_light", n=8)
    tube(p, (0, 0.02, 2.22), (0, -0.15, 2.4), 0.03, 0.01, "stone_dark", n=4)
    box(p, (-0.24, 0.1, 1.3), (0.12, 0.12, 0.5), "stone")
    tube(p, (0.22, 0, 1.8), (0.26, 0.25, 1.55), 0.05, 0.045, "stone", n=5)
    box(p, (0.3, 0.38, 1.1), (0.08, 0.02, 0.7), "stone_light", bot=(0.5, 1.0))
    box(p, (0.3, 0.38, 1.5), (0.25, 0.04, 0.05), "stone_dark")
    return p


def make_bones():
    p = Part("bones")
    rnd = random.Random(11)
    sphere(p, (0, 0, 0.12), (0.12, 0.11, 0.11), "bone")
    box(p, (0, 0.07, 0.04), (0.1, 0.08, 0.03), "bone")
    sphere(p, (-0.05, 0.1, 0.13), 0.03, "visor", seg=5, rings=3)
    sphere(p, (0.05, 0.1, 0.13), 0.03, "visor", seg=5, rings=3)
    for _ in range(9):
        a = rnd.uniform(0, TAU)
        cx, cy = rnd.uniform(-0.35, 0.35), rnd.uniform(-0.3, 0.3)
        L = rnd.uniform(0.3, 0.5)
        dx, dy = math.cos(a) * L / 2, math.sin(a) * L / 2
        tube(p, (cx - dx, cy - dy, 0.03), (cx + dx, cy + dy, 0.03), 0.025, 0.025, "bone", n=5)
    return p


def make_arch():
    p = Part("arch")
    box(p, (-1.25, 0, 0.85), (0.5, 0.8, 1.7), "stone")
    box(p, (1.25, 0, 0.85), (0.5, 0.8, 1.7), "stone")
    box(p, (-1.25, 0, 0.06), (0.6, 0.8, 0.12), "stone_dark")
    box(p, (1.25, 0, 0.06), (0.6, 0.8, 0.12), "stone_dark")
    cz, ro, ri, N = 1.7, 1.5, 1.0, 8
    outer = [(ro * math.cos(math.pi * i / N), cz + ro * math.sin(math.pi * i / N)) for i in range(N + 1)]
    inner = [(ri * math.cos(math.pi * i / N), cz + ri * math.sin(math.pi * i / N)) for i in range(N, -1, -1)]
    extrude(p, outer + inner, -0.4, 0.4, "stone_light", axis="y")
    return p


def make_banner():
    p = Part("banner")
    tube(p, (0, 0, 0), (0, 0, 3.0), 0.04, 0.035, "wood_dark", n=6)
    sphere(p, (0, 0, 3.05), 0.05, "gold")
    tube(p, (0.0, 0, 2.75), (0.55, 0, 2.75), 0.02, 0.02, "wood_dark", n=5)
    cloth = [(0.03, 2.7), (0.52, 2.7), (0.5, 1.9), (0.44, 1.7), (0.36, 1.9), (0.3, 1.6), (0.22, 1.85),
             (0.14, 1.62), (0.06, 1.9), (0.03, 1.8)]
    extrude(p, cloth, -0.01, 0.01, "crimson", axis="y")
    lathe(p, (0, 0, 0), [(0.12, 0.0), (0.1, 0.15), (0.08, 0.3)], "stone", n=6)
    return p


def make_gate():
    p = Part("gate")
    box(p, (0, 0, 2.94), (2.0, 0.2, 0.12), "iron")
    for sx in (-0.94, 0.94):
        box(p, (sx, 0, 1.5), (0.12, 0.2, 3.0), "iron")
    for k in range(7):
        x = -0.8 + k * 0.267
        box(p, (x, 0, 1.51), (0.05, 0.08, 2.78), "iron")
        tube(p, (x, 0, 0.12), (x, 0, 0.0), 0.03, 0.003, "iron", n=4)
    for z in (0.6, 1.5, 2.4):
        box(p, (0, 0, z), (2.0, 0.06, 0.05), "iron")
    return p


def make_lantern():
    p = Part("lantern")
    lathe(p, (0, 0, 0), [(0.2, 0.0), (0.22, 0.06), (0.14, 0.15), (0.06, 0.18)], "iron", n=8)
    tube(p, (0, 0, 0.15), (0, 0, 2.3), 0.05, 0.045, "iron", n=6)
    tube(p, (0, 0, 2.3), (0.45, 0, 2.3), 0.03, 0.03, "iron", n=5)
    tube(p, (0.45, 0, 2.3), (0.45, 0, 2.1), 0.01, 0.01, "iron", n=3)
    lathe(p, (0.45, 0, 1.9), [(0.08, -0.2), (0.12, -0.1), (0.12, 0.1), (0.08, 0.2)], "ember", n=6)
    for k in range(4):
        a = TAU * k / 4 + 0.4
        tube(p, (0.45 + 0.13 * math.cos(a), 0.13 * math.sin(a), 1.7),
             (0.45 + 0.13 * math.cos(a), 0.13 * math.sin(a), 2.1), 0.012, 0.012, "iron", n=3)
    lathe(p, (0.45, 0, 2.1), [(0.14, 0.0), (0.06, 0.05), (0.0, 0.09)], "iron", n=6)
    return p


CHARS = [("knight", make_knight), ("husk", make_husk), ("archer", make_archer), ("brute", make_brute),
         ("warden", make_warden), ("abbot", make_abbot), ("king", make_king)]
PROPS = [("sword", make_sword), ("shrine", make_shrine), ("wall", make_wall), ("pillar", make_pillar),
         ("pillar_broken", make_pillar_broken), ("tree", make_tree), ("grave", make_grave),
         ("brazier", make_brazier), ("crate", make_crate), ("rocks", make_rocks), ("statue", make_statue),
         ("bones", make_bones), ("arch", make_arch), ("banner", make_banner), ("gate", make_gate),
         ("lantern", make_lantern)]

if __name__ == "__main__" or True:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name, fn in CHARS:
        export(name, fn())
    for name, fn in PROPS:
        export(name, [fn()])
    print("MODELS DONE", OUT)
