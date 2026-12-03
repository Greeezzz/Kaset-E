"""
KASET-E cassette tape - procedural hard-surface build for Blender 5.2
    blender -b --factory-startup -P build_kaset.py

Scale: 1 blender unit == 100 real mm  (body 1.00 x 0.64 x 0.085)
Orientation: upright, front face toward -Y, centred on world origin.
Every feature coordinate was measured in pixels from the two supplied
reference images (kaset-master.jpg front view / kaset_blueprint.jpg orthos)
and converted with  x = (u - 0.5) * 1.00 ,  z = (v - 0.5) * 0.64
"""

import bpy, bmesh, math, os
from mathutils import Vector, Matrix

TAU = math.tau
D2R = math.radians

# ----------------------------------------------------------------- canvas ----
W, H, D = 1.00, 0.64, 0.085
HX, HZ, HY = W / 2, H / 2, D / 2
FRONT = -HY                      # -0.0425
BACK = HY                        # +0.0425

OUT_DIR = r"C:\Users\USER\kaset\assets\3d"

# --- front-view layout, measured (metres) ---
LABEL_HX = 0.399                  # yellow spans x 0.101 .. 0.899
LABEL_Z0, LABEL_Z1 = -0.1162, 0.1211     # main label
STRIP_Z0, STRIP_Z1 = 0.1711, 0.2333      # top strip
WIN_HX = 0.5588 / 2               # capsule window half extents
WIN_HZ = 0.1452 / 2
WIN_CZ = 0.0088
REEL_X, REEL_Z = 0.1979, 0.0088
REEL_R = 0.0480
TRA_PZ0, TRA_PZ1 = -0.3150, -0.1800      # trapezoid panel
TRA_BOT_HX, TRA_TOP_HX = 0.3520, 0.2935
CORNER_R = 0.0450
SCREW_X, SCREW_Z, SCREW_WELL_R, SCREW_HEAD_R = 0.4515, 0.2752, 0.0148, 0.0126
# (x, z, radius) - radii from measured diameters
HOLES = [(0.2400, -0.2814, 0.0223), (-0.2400, -0.2814, 0.0223),
         (0.1405, -0.2642, 0.0183), (-0.1405, -0.2642, 0.0183),
         (0.0000, -0.2198, 0.0143)]
PANEL_ADD = 0.0150                # trapezoid extra thickness, split both faces
EACH = PANEL_ADD / 2
NOTCH_X, NOTCH_HW, NOTCH_D, NOTCH_Z = 0.325, 0.0115, 0.0110, 0.0130

# window pocket + internal stack depths (negative y = toward viewer)
POCKET_FLOOR = -0.0360
Y_LABEL_BACK = -0.0425            # label underside, flush on the shell face
Y_LABEL_TOP = -0.0438
Y_GLASS_BOT = -0.0423             # clear pane, recessed inside the opening
Y_GLASS_TOP = -0.0417
Y_REEL_F = -0.0409                # sprocket front face
Y_REEL_B = -0.0383
Y_HG_F = -0.0381                  # yellow hourglass backing
Y_HG_B = -0.0377
Y_TAPE_F = -0.0375                # wound tape bed + wind rings
Y_TAPE_B = -0.0363
Y_BACK_F = -0.0363
Y_BACK_B = POCKET_FLOOR
SCREW_Y_TOP = -0.0400             # seated inside the corner well
SCREW_Y_BOT = -0.0372

# ------------------------------------------------------------------ utils ----

def purge():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for coll in (bpy.data.objects, bpy.data.meshes, bpy.data.materials,
                 bpy.data.cameras, bpy.data.lights, bpy.data.collections):
        for item in list(coll):
            try:
                coll.remove(item)
            except Exception:
                pass


def hex2lin(h):
    h = h.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(h[i:i + 2], 16) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def mat(name, hexcol, rough, metal, alpha=1.0, transmission=0.0, ior=1.45):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = None
    for n in m.node_tree.nodes:
        if n.type == "BSDF_PRINCIPLED":
            bsdf = n
            break
    s = bsdf.inputs
    s["Base Color"].default_value = hex2lin(hexcol)
    s["Metallic"].default_value = metal
    s["Roughness"].default_value = rough
    for key, val in (("IOR", ior), ("Alpha", alpha),
                     ("Transmission Weight", transmission),
                     ("Specular IOR Level", 0.5)):
        if key in s:
            s[key].default_value = val
    m.use_backface_culling = False
    if hasattr(m, "surface_render_method"):
        m.surface_render_method = "BLENDED" if alpha < 1.0 else "DITHERED"
    return m


def new_obj(name, bm, material=None):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(ob)
    if material:
        ob.data.materials.append(material)
    return ob


def dedupe(pts, eps=1e-7):
    out = []
    for p in pts:
        if not out or (abs(p[0] - out[-1][0]) > eps or abs(p[1] - out[-1][1]) > eps):
            out.append(p)
    if len(out) > 2 and abs(out[0][0] - out[-1][0]) < eps and abs(out[0][1] - out[-1][1]) < eps:
        out.pop()
    return out


def rounded_rect(hx, hz, r, seg=8, cx=0.0, cz=0.0):
    r = max(1e-5, min(r, hx - 1e-5, hz - 1e-5))
    ax, az = hx - r, hz - r
    pts = []
    for (sx, sz, a0) in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for i in range(seg + 1):
            a = D2R(a0 + 90.0 * i / seg)
            pts.append((cx + sx * ax + r * math.cos(a),
                        cz + sz * az + r * math.sin(a)))
    return dedupe(pts)


def stadium(hx, hz, seg=18, cx=0.0, cz=0.0):
    r, ax = hz, hx - hz
    pts = []
    for i in range(seg + 1):
        a = D2R(-90 + 180 * i / seg)
        pts.append((cx + ax + r * math.cos(a), cz + r * math.sin(a)))
    for i in range(seg + 1):
        a = D2R(90 + 180 * i / seg)
        pts.append((cx - ax + r * math.cos(a), cz + r * math.sin(a)))
    return dedupe(pts)


def circle(r, seg, cx=0.0, cz=0.0):
    return [(cx + r * math.cos(TAU * i / seg), cz + r * math.sin(TAU * i / seg))
            for i in range(seg)]


def loft(rings, cap0=True, cap1=True):
    bm = bmesh.new()
    layers = [[bm.verts.new((x, y, z)) for (x, z) in pts] for y, pts in rings]
    bm.verts.ensure_lookup_table()
    n = len(rings[0][1])
    for k in range(len(layers) - 1):
        a, b = layers[k], layers[k + 1]
        for i in range(n):
            j = (i + 1) % n
            try:
                bm.faces.new((a[i], a[j], b[j], b[i]))
            except ValueError:
                pass
    if cap0:
        try:
            bm.faces.new(list(reversed(layers[0])))
        except ValueError:
            pass
    if cap1:
        try:
            bm.faces.new(layers[-1])
        except ValueError:
            pass
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def prism(pts, y0, y1, cap=True):
    return loft([(y0, pts), (y1, pts)], cap, cap)


def box(x0, x1, y0, y1, z0, z1):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co.x = x1 if v.co.x > 0 else x0
        v.co.y = y1 if v.co.y > 0 else y0
        v.co.z = z1 if v.co.z > 0 else z0
    return bm


def annulus(r_out, r_in, seg, cx, cz, y0, y1):
    bm = bmesh.new()
    o1, i1, o2, i2 = [], [], [], []
    for i in range(seg):
        a = TAU * i / seg
        ca, sa = math.cos(a), math.sin(a)
        o1.append(bm.verts.new((cx + r_out * ca, y0, cz + r_out * sa)))
        i1.append(bm.verts.new((cx + r_in * ca, y0, cz + r_in * sa)))
        o2.append(bm.verts.new((cx + r_out * ca, y1, cz + r_out * sa)))
        i2.append(bm.verts.new((cx + r_in * ca, y1, cz + r_in * sa)))
    for i in range(seg):
        j = (i + 1) % seg
        bm.faces.new((o1[i], o1[j], o2[j], o2[i]))
        bm.faces.new((i2[i], i2[j], i1[j], i1[i]))
        bm.faces.new((o2[i], o2[j], i2[j], i2[i]))
        bm.faces.new((i1[i], i1[j], o1[j], o1[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def inset_poly(pts, d):
    """Robust inset for convex polygons: offset every edge inward by d and
    re-intersect neighbouring offset lines."""
    n = len(pts)
    cx = sum(p[0] for p in pts) / n
    cz = sum(p[1] for p in pts) / n
    lines = []
    for i in range(n):
        x0, z0 = pts[i]
        x1, z1 = pts[(i + 1) % n]
        dx, dz = x1 - x0, z1 - z0
        ln = math.hypot(dx, dz) or 1.0
        nx_, nz_ = dz / ln, -dx / ln
        mx, mz = (x0 + x1) * 0.5, (z0 + z1) * 0.5
        if (mx - cx) * nx_ + (mz - cz) * nz_ > 0:        # force inward
            nx_, nz_ = -nx_, -nz_
        lines.append((x0 + nx_ * d, z0 + nz_ * d, -nz_, nx_))
    out = []
    for i in range(n):
        ax, az, d1x, d1z = lines[i - 1]
        bx, bz, d2x, d2z = lines[i]
        det = d1x * d2z - d1z * d2x
        if abs(det) < 1e-12:
            out.append((ax, az))
            continue
        t = ((bx - ax) * d2z - (bz - az) * d2x) / det
        out.append((ax + d1x * t, az + d1z * t))
    return out


def plus_poly(hw, reach):
    """12-gon Phillips-slot cross, non self-intersecting, CCW."""
    return [(reach, hw), (hw, hw), (hw, reach), (-hw, reach), (-hw, hw),
            (-reach, hw), (-reach, -hw), (-hw, -hw), (-hw, -reach),
            (hw, -reach), (hw, -hw), (reach, -hw)]


# ------------------------------------------------------------- operations ---

def boolean(target, cutter_bm, op="DIFFERENCE"):
    cutter = new_obj("__cut", cutter_bm)
    cutter.hide_render = True
    cutter.hide_viewport = True
    m = target.modifiers.new("bool", "BOOLEAN")
    m.operation = op
    m.solver = "EXACT"
    m.object = cutter
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.modifier_apply(modifier=m.name)
    bpy.data.objects.remove(cutter, do_unlink=True)
    return target


def bevel_mod(ob, width=0.0008, segs=2, angle=32.0):
    m = ob.modifiers.new("Bevel", "BEVEL")
    m.width = width
    m.segments = segs
    m.limit_method = "ANGLE"
    m.angle_limit = D2R(angle)
    m.use_clamp_overlap = True
    m.harden_normals = True
    m.miter_outer = "MITER_ARC"
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=m.name)
    return ob


def smooth(ob, angle=34.0):
    for o in bpy.context.selected_objects:
        o.select_set(False)
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    try:
        bpy.ops.object.shade_auto_smooth(angle=D2R(angle))
    except Exception:
        bpy.ops.object.shade_smooth()
    ob.select_set(False)


def join(objs, name):
    objs = [o for o in objs if o is not None and len(o.data.vertices) > 0]
    if not objs:
        raise RuntimeError("join(%s): nothing to join" % name)
    if len(objs) == 1:
        objs[0].name = name
        objs[0].data.name = name + "_mesh"
        return objs[0]
    for o in bpy.context.selected_objects:
        o.select_set(False)
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    ob.name = name
    ob.data.name = name + "_mesh"
    ob.select_set(False)
    return ob


def apply_all(ob):
    for o in bpy.context.selected_objects:
        o.select_set(False)
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    ob.select_set(False)


# ============================================================== MATERIALS ===

def build_materials():
    M = dict(
        shell=mat("Mat_Shell_Dark", "#232329", 0.48, 0.05),
        accent=mat("Mat_Accent_Yellow", "#FFE600", 0.38, 0.0),
        recess=mat("Mat_Recess_Black", "#0E0E11", 0.60, 0.05),
        tape=mat("Mat_Tape_Grey", "#32323A", 0.32, 0.15),
        glass=mat("Mat_Window_Glass", "#121216", 0.08, 0.0, alpha=0.20,
                  transmission=0.0, ior=1.50),
        screw=mat("Mat_Screw_Metal", "#16161A", 0.35, 0.85),
    )
    # flat brand yellow must not pick up a white specular sheen, otherwise
    # #FFE600 washes out to a pastel (measured 100+ blue channel)
    b = next(n for n in M["accent"].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    if "Specular IOR Level" in b.inputs:
        b.inputs["Specular IOR Level"].default_value = 0.03
    return M


# ================================================================ PARTS =====

def build_shell(M):
    """Rounded shell, seam groove, top notches, screw wells, window pocket."""
    prof = [
        (FRONT,          0.0034),
        (FRONT + 0.0012, 0.0011),
        (FRONT + 0.0030, 0.0006),
        (-0.0010,        0.0006),
        (0.0000,         0.0026),      # perimeter housing seam groove
        (0.0010,         0.0006),
        (BACK - 0.0030,  0.0006),
        (BACK - 0.0012,  0.0011),
        (BACK,           0.0034),
    ]
    rings = [(y, rounded_rect(HX - i, HZ - i, CORNER_R - i, 7)) for y, i in prof]
    ob = new_obj("Shell_Body", loft(rings), M["shell"])

    # top-edge mechanical notches on both ears (measured from the top view)
    for sx in (-1, 1):
        boolean(ob, box(sx * NOTCH_X - NOTCH_HW, sx * NOTCH_X + NOTCH_HW,
                        FRONT - 0.02, FRONT + NOTCH_D,
                        HZ - NOTCH_Z, HZ + 0.02))
    # recessed corner screw wells
    for sx in (-1, 1):
        for sz in (-1, 1):
            boolean(ob, prism(circle(SCREW_WELL_R, 28, sx * SCREW_X, sz * SCREW_Z),
                              FRONT - 0.010, FRONT + 0.0058))
    # capsule window pocket so the reels read through the label cut-out
    boolean(ob, prism(stadium(WIN_HX, WIN_HZ, 30, 0.0, WIN_CZ),
                      FRONT - 0.010, POCKET_FLOOR))
    bevel_mod(ob, 0.0007, 2, 34)
    smooth(ob, 33)
    return ob


def build_screws(M):
    """Phillips screws seated inside the corner wells (world-space meshes)."""
    parts = []
    for sx in (-1, 1):
        for sz in (-1, 1):
            cx, cz = sx * SCREW_X, sz * SCREW_Z
            head = new_obj("screw",
                           prism(circle(SCREW_HEAD_R, 32, cx, cz),
                                 SCREW_Y_TOP, SCREW_Y_BOT), M["screw"])
            hw, reach = 0.0011, SCREW_HEAD_R * 0.82
            for ang in (0.0, 90.0):
                a = D2R(ang)
                ux, uz = math.cos(a), math.sin(a)
                cut = [(cx + ux * hw * s - uz * reach * t,
                        cz + uz * hw * s + ux * reach * t)
                       for (s, t) in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                boolean(head, prism(cut, SCREW_Y_TOP - 0.001, SCREW_Y_TOP + 0.0009))
            bevel_mod(head, 0.00035, 2, 42)
            parts.append(head)
    ob = join(parts, "Corner_Screws")
    smooth(ob, 33)
    return ob


def build_trapezoid(M):
    """Raised bottom trapezoid sub-panel with 5 recessed alignment holes.
    Each hole gets a dark liner so it reads as depth, not a shallow dimple."""
    pts = [(-TRA_BOT_HX, TRA_PZ0), (TRA_BOT_HX, TRA_PZ0),
           (TRA_TOP_HX, TRA_PZ1), (-TRA_TOP_HX, TRA_PZ1)]
    yf, yb = FRONT - EACH, BACK + EACH
    rings = [(yf + 0.0014, inset_poly(pts, 0.0014)),
             (yf, pts),
             (yb, pts),
             (yb - 0.0014, inset_poly(pts, 0.0014))]
    ob = new_obj("Trapezoid_Bridge", loft(rings), M["shell"])
    for hx, hz, hr in HOLES:
        # cut through both faces of the raised panel
        boolean(ob, prism(circle(hr, 28, hx, hz), yf - 0.02, yf + 0.0034))
        boolean(ob, prism(circle(hr, 28, hx, hz), yb - 0.0034, yb + 0.02))
    bevel_mod(ob, 0.0009, 2, 34)
    smooth(ob, 33)

    # dark liners behind every hole so they read as recessed, not dimpled
    liners = []
    for hx, hz, hr in HOLES:
        for y0, y1 in ((FRONT - 0.0002, FRONT + 0.0062),
                       (BACK - 0.0062, BACK + 0.0002)):
            liners.append(new_obj("liner",
                                  prism(circle(hr * 0.985, 20, hx, hz), y0, y1),
                                  M["recess"]))
    if liners:
        # merged into the panel so the Kaset_Root hierarchy keeps exactly the
        # 9 named children the web build expects
        ob = join([ob] + liners, "Trapezoid_Bridge")
        smooth(ob, 33)
    return ob, None


def build_labels(M):
    strip = new_obj("Label_TopStrip",
                    prism(rounded_rect(LABEL_HX, (STRIP_Z1 - STRIP_Z0) / 2,
                                       0.005, 4, 0, (STRIP_Z0 + STRIP_Z1) / 2),
                          Y_LABEL_TOP, Y_LABEL_BACK), M["accent"])
    bevel_mod(strip, 0.00045, 2, 40)
    smooth(strip, 33)

    plate = new_obj("Label_Main",
                    prism(rounded_rect(LABEL_HX, (LABEL_Z1 - LABEL_Z0) / 2,
                                       0.020, 8, 0, (LABEL_Z0 + LABEL_Z1) / 2),
                          Y_LABEL_TOP, Y_LABEL_BACK), M["accent"])
    boolean(plate, prism(stadium(WIN_HX, WIN_HZ, 30, 0.0, WIN_CZ),
                         Y_LABEL_TOP - 0.004, Y_LABEL_BACK + 0.004))
    bevel_mod(plate, 0.00045, 2, 40)
    smooth(plate, 33)
    return strip, plate


def build_window(M):
    back = new_obj("win_backing",
                   prism(stadium(WIN_HX - 0.0018, WIN_HZ - 0.0018, 30, 0, WIN_CZ),
                         Y_BACK_F, Y_BACK_B), M["recess"])
    glass = new_obj("Window_Glass",
                    prism(stadium(WIN_HX - 0.0012, WIN_HZ - 0.0012, 34, 0, WIN_CZ),
                          Y_GLASS_BOT, Y_GLASS_TOP), M["glass"])
    bevel_mod(glass, 0.00035, 2, 40)
    smooth(glass, 31)
    return back, glass


def build_tape(M):
    """Wound tape rolls, clipped by the capsule, with wind-ring detail."""
    parts = [new_obj("tape_bed",
                     prism(stadium(WIN_HX - 0.0016, WIN_HZ - 0.0016, 30, 0, WIN_CZ),
                           Y_TAPE_F, Y_TAPE_B), M["tape"])]
    for sx in (-1, 1):
        parts.append(new_obj("tape_lobe",
                             annulus(0.0690, 0.0505, 56, sx * REEL_X, REEL_Z,
                                     Y_TAPE_F + 0.0002, Y_TAPE_B - 0.0002),
                             M["tape"]))
        for k, rr in enumerate((0.0668, 0.0628, 0.0588, 0.0548)):
            parts.append(new_obj("tape_ring",
                                 annulus(rr, rr - 0.0010, 56, sx * REEL_X, REEL_Z,
                                         Y_TAPE_F - 0.00025 * (k + 1),
                                         Y_TAPE_F + 0.0001), M["tape"]))
    ob = join(parts, "Tape_Spools_Visual")
    smooth(ob, 32)
    return ob


def build_hourglass(M):
    """Yellow hourglass backing between the two rolls (concave waist)."""
    hz, w_end, w_waist = 0.0500, 0.0300, 0.0210
    n = 22
    right, left = [], []
    for i in range(n + 1):
        t = i / n
        z = -hz + 2 * hz * t
        x = w_waist + (w_end - w_waist) * (abs(2 * t - 1) ** 2.0)
        right.append((x, z))
        left.append((-x, z))
    pts = dedupe(right + list(reversed(left)))
    ob = new_obj("Hourglass", prism(pts, Y_HG_F, Y_HG_B), M["accent"])
    ob.data.transform(Matrix.Translation((0.0, 0.0, WIN_CZ)))
    return ob


def build_reel(M, side):
    """8-tooth sprocket + hub + centre face, built in the XZ plane so it spins
    about the Y axis. Mesh is centred on the object origin."""
    teeth, r_tip, r_root = 8, REEL_R, REEL_R * 0.775
    tipw, flank = D2R(22.0), D2R(6.0)
    pts = []
    for k in range(teeth):
        a = TAU * k / teeth
        rootw = TAU / teeth - tipw - 2 * flank
        for i in range(4):
            pts.append((r_tip * math.cos(a + tipw * i / 3),
                        r_tip * math.sin(a + tipw * i / 3)))
        a += tipw
        pts.append((r_root * math.cos(a + flank * 0.5),
                    r_root * math.sin(a + flank * 0.5)))
        a += flank
        for i in range(3):
            pts.append((r_root * math.cos(a + rootw * i / 2),
                        r_root * math.sin(a + rootw * i / 2)))
        a += rootw
        pts.append((r_root * math.cos(a + flank * 0.5),
                    r_root * math.sin(a + flank * 0.5)))
    pts = dedupe(pts)

    body = loft([(Y_REEL_F, pts),
                 (Y_REEL_B - 0.0004, pts),
                 (Y_REEL_B, inset_poly(pts, 0.0006))])
    hub = prism(circle(0.0290, 44), Y_REEL_F - 0.0003, Y_REEL_B - 0.0002)
    face = prism(circle(0.0140, 30), Y_REEL_F - 0.0006, Y_REEL_F + 0.0008)

    ob = new_obj("reel", body, M["accent"])
    h1 = new_obj("hub", hub, M["accent"])
    h2 = new_obj("face", face, M["accent"])
    ob = join([ob, h1, h2], "Reel_%s" % side)
    bevel_mod(ob, 0.00035, 2, 38)
    smooth(ob, 30)
    ob.location = ((-1 if side == "Left" else 1) * REEL_X, 0.0, REEL_Z)
    return ob


# ================================================================ ASSEMBLY ==

def build():
    purge()
    M = build_materials()

    shell = build_shell(M)
    trap, liners = build_trapezoid(M)
    screws = build_screws(M)
    strip, label = build_labels(M)
    wback, glass = build_window(M)
    tape = build_tape(M)
    hour = build_hourglass(M)
    reelL = build_reel(M, "Left")
    reelR = build_reel(M, "Right")

    tape = join([tape, hour, wback], "Tape_Spools_Visual")

    root = bpy.data.objects.new("Kaset_Root", None)
    root.empty_display_size = 0.1
    bpy.context.scene.collection.objects.link(root)

    order = [shell, trap, screws, strip, label, glass, tape, reelL, reelR]
    for ob in order:
        apply_all(ob)
        ob.parent = root
        ob.matrix_parent_inverse = Matrix.Identity(4)

    bpy.context.view_layer.update()
    return root, order


# ================================================================= STUDIO ===

def build_studio(key=30.0):
    """Calibrated 3-point studio. Energy ratios, dark world background and the
    Standard view transform were solved by render-measuring the yellow label and
    shell against the reference colours (yellow ~232/220/25, charcoal ~65/67/73).
    AgX desaturates #FFE600 to a pastel, so Standard is used instead."""
    coll = bpy.data.collections.new("Studio_Render")
    bpy.context.scene.collection.children.link(coll)

    world = bpy.data.worlds.new("StudioWorld")
    world.use_nodes = True
    for n in world.node_tree.nodes:
        if n.type == "BACKGROUND":
            n.inputs[0].default_value = (0.0040, 0.0044, 0.0056, 1.0)
            n.inputs[1].default_value = 1.0
    bpy.context.scene.world = world

    def area(name, loc, aim, size, energy, color=(1, 1, 1)):
        ld = bpy.data.lights.new(name, "AREA")
        ld.shape = "RECTANGLE"
        ld.size, ld.size_y = size
        ld.energy = energy
        ld.color = color
        ob = bpy.data.objects.new(name, ld)
        ob.location = loc
        ob.rotation_euler = (Vector(aim) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
        coll.objects.link(ob)
        return ob

    area("Key_Light", (-1.10, -1.55, 1.05), (0, 0, 0), (1.5, 1.0),
         key * 1.00, (1.0, 0.985, 0.96))
    area("Fill_Light", (1.45, -1.25, 0.02), (0, 0, 0), (1.2, 1.4),
         key * 0.16, (0.92, 0.94, 1.0))
    area("Rim_Light", (0.45, 1.50, 0.95), (0, 0, 0), (1.7, 0.7),
         key * 0.22, (0.95, 0.96, 1.0))
    area("Top_Light", (0.0, 0.10, 1.85), (0, 0, 0), (1.7, 1.3),
         key * 0.20, (1, 1, 1))
    area("Front_Fill", (0.0, -1.9, -0.15), (0, 0, 0), (1.6, 0.9),
         key * 0.12, (0.97, 0.98, 1.0))
    # small in-pocket light so the reels/tape/hourglass read through the glass
    pocket = bpy.data.lights.new("Window_Fill", "POINT")
    pocket.energy = key * 0.055
    pocket.shadow_soft_size = 0.02
    p_ob = bpy.data.objects.new("Window_Fill", pocket)
    p_ob.location = (0.0, -0.34, 0.06)      # just in front of the window
    coll.objects.link(p_ob)

    cams = {}
    for name, loc, rot in (
        ("Cam_Front", (0, -3.0, 0), (D2R(90), 0, 0)),
        ("Cam_Top", (0, 0, 3.0), (0, 0, 0)),
        ("Cam_Side", (3.0, 0, 0), (D2R(90), 0, D2R(90))),
    ):
        cd = bpy.data.cameras.new(name)
        cd.type = "ORTHO"
        cd.ortho_scale = 1.16
        ob = bpy.data.objects.new(name, cd)
        ob.location, ob.rotation_euler = loc, rot
        coll.objects.link(ob)
        cams[name] = ob

    cd = bpy.data.cameras.new("Cam_Hero")
    cd.lens = 80
    hero = bpy.data.objects.new("Cam_Hero", cd)
    hero.location = (0.62, -1.02, 0.52)
    hero.rotation_euler = (Vector((0, 0, 0.005)) - hero.location).to_track_quat(
        "-Z", "Y").to_euler()
    coll.objects.link(hero)
    cams["Cam_Hero"] = hero

    sc = bpy.context.scene
    sc.camera = cams["Cam_Front"]
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
    sc.cycles.max_bounces = 8
    sc.render.resolution_x = 1400
    sc.render.resolution_y = 980
    sc.render.image_settings.file_format = "PNG"
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = 0.0
    return cams


def render_views(cams, tag="v1"):
    sc = bpy.context.scene
    outs = []
    for name, samples in (("Cam_Front", 48), ("Cam_Top", 40),
                          ("Cam_Side", 40), ("Cam_Hero", 72)):
        sc.camera = cams[name]
        sc.cycles.samples = samples
        sc.render.filepath = os.path.join(OUT_DIR, "check_%s_%s.png" % (tag, name))
        bpy.ops.render.render(write_still=True)
        outs.append(sc.render.filepath)
    return outs


def export_all(root, parts):
    blend = os.path.join(OUT_DIR, "kaset_master.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend)

    for o in bpy.context.selected_objects:
        o.select_set(False)
    root.select_set(True)
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]

    common = dict(export_format="GLB", use_selection=True, export_apply=True,
                  export_yup=True, export_cameras=False, export_lights=False,
                  export_extras=True, export_animations=False,
                  export_materials="EXPORT", export_normals=True,
                  export_tangents=False)
    glb = os.path.join(OUT_DIR, "kaset_web.glb")
    bpy.ops.export_scene.gltf(
        filepath=glb, export_draco_mesh_compression_enable=True,
        export_draco_mesh_compression_level=6,
        export_draco_position_quantization=14,
        export_draco_normal_quantization=10,
        export_draco_texcoord_quantization=12, **common)
    glb2 = os.path.join(OUT_DIR, "kaset_web_uncompressed.glb")
    bpy.ops.export_scene.gltf(filepath=glb2,
                              export_draco_mesh_compression_enable=False, **common)
    return blend, glb, glb2


def stats(parts, files):
    total = 0
    print("\n=== OBJECT REPORT ===")
    for o in parts:
        me = o.data
        me.calc_loop_triangles()
        n = len(me.loop_triangles)
        total += n
        print("  %-22s verts=%-5d tris=%-5d origin=(%.4f, %.4f, %.4f)"
              % (o.name, len(me.vertices), n, *o.location))
    print("  TOTAL TRIANGLES: %d  (budget 25000)" % total)
    for f in files:
        print("  FILE %-30s %8.1f KB" % (os.path.basename(f),
                                         os.path.getsize(f) / 1024.0))
    return total


if __name__ == "__main__":
    root, parts = build()
    cams = build_studio()
    imgs = render_views(cams, "v1")
    blend, glb, glb2 = export_all(root, parts)
    stats(parts, (blend, glb, glb2) + tuple(imgs))
    print("DONE")