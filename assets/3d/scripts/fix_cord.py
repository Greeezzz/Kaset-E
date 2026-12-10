"""Rebuild ONLY the necklace cord in kaset_mascot_master.blend (tight V, thin bevel).
PHASE=check -> save preview blend + one quick render
PHASE=final -> save master, render final PNGs, export glb
"""
import bpy, os, math
from mathutils import Vector

OUT = r"C:/Users/USER/kaset/assets/3d"
PHASE = os.environ.get("PHASE", "check")
BLEND = os.path.join(OUT, "_cord_preview.blend" if PHASE == "final" else "kaset_mascot_master.blend")

bpy.ops.wm.open_mainfile(filepath=BLEND)
scene = bpy.context.scene
vl = bpy.context.view_layer
arm = bpy.data.objects["Armature"]
pend = bpy.data.objects["Cassette_Pendant"]

# drop old cord geometry (keep bail + pendant + everything else untouched)
for name in ("Necklace_Cord",):
    ob = bpy.data.objects.get(name)
    if ob:
        me = ob.data
        bpy.data.objects.remove(ob, do_unlink=True)
        if me.users == 0:
            bpy.data.meshes.remove(me)

bevel = 0.0014
OFF = 0.0028   # 2.8 mm forward of the garment surface
dg = vl.depsgraph


def front_surface(x, z):
    """Frontmost skin/cloth surface (skip hair, which sits behind the collar)."""
    y = -0.9
    for _ in range(8):
        hit, loc, nor, idx, ob, m = scene.ray_cast(dg, Vector((x, y, z)), Vector((0, 1, 0)))
        if not hit:
            return None
        if ob.name in ("Body", "Face"):
            return loc.y
        y = loc.y + 0.0005
    return None


def back_surface(x, z):
    y = 0.9
    for _ in range(8):
        hit, loc, nor, idx, ob, m = scene.ray_cast(dg, Vector((x, y, z)), Vector((0, -1, 0)))
        if not hit:
            return None
        if ob.name in ("Body", "Face"):
            return loc.y
        y = loc.y - 0.0005
    return None


pz = pend.location.z
top = pz + pend.dimensions.z * 0.5
bail = (0.0, pend.location.y + 0.0015, top + 0.0055)

# V path: sampled from the jacket profile (probe grid), each point 3 mm in front
# of the frontmost skin/cloth hit, ends tucked under the collar edge.
V = [
    (0.034, -0.002, 1.303),
    (0.026, -0.023, 1.281),
    (0.020, -0.047, 1.262),
    (0.014, -0.065, 1.245),
    (0.008, -0.081, 1.233),
]

# back of neck: hug the neck cylinder, ~4 mm out (hidden under hair/collar)
nape_z = 1.352
ny = back_surface(0.0, nape_z)
if ny is None:
    ny = 0.075
side_z = 1.338
sx = 0.034
sy = back_surface(sx, side_z)
if sy is None:
    sy = 0.050

pts = [
    (0.000, ny + 0.004, nape_z),
    (sx, sy + 0.004, side_z),
] + V + [bail] + [(-x, y, z) for x, y, z in reversed(V)] + [(-sx, sy + 0.004, side_z)]

# clearance check: every front point must sit in front of the garment surface
for x, y, z in V + V[::-1]:
    s = front_surface(abs(x), z)
    if s is not None and y > s - 0.0015:
        print("WARN cord point behind surface", x, z, "y", round(y, 4), "surf", round(s, 4))
print("CORD_PTS", [tuple(round(c, 4) for c in p) for p in pts], "bail", tuple(round(c, 4) for c in bail))

crv = bpy.data.curves.new("Necklace_Cord", "CURVE")
crv.dimensions = "3D"
crv.bevel_depth = bevel
crv.bevel_resolution = 3
crv.resolution_u = 24
sp = crv.splines.new("BEZIER")
sp.bezier_points.add(len(pts) - 1)
for i, p in enumerate(pts):
    bp = sp.bezier_points[i]
    bp.co = p
    bp.handle_left_type = bp.handle_right_type = "AUTO"
sp.use_cyclic_u = True

cord = bpy.data.objects.new("Necklace_Cord", crv)
scene.collection.objects.link(cord)
bpy.ops.object.select_all(action="DESELECT")
cord.select_set(True)
vl.objects.active = cord
bpy.ops.object.convert(target="MESH")
cord = vl.objects.active

mat = bpy.data.materials.get("Mat_Cord_Charcoal")
cord.data.materials.clear()
cord.data.materials.append(mat)
cord.data.shade_smooth()

for vg in list(cord.vertex_groups):
    cord.vertex_groups.remove(vg)
vg = cord.vertex_groups.new(name="J_Bip_C_UpperChest")
vg.add(range(len(cord.data.vertices)), 1.0, "REPLACE")
cord.parent = arm
cord.parent_type = "OBJECT"
cord.matrix_parent_inverse = cord.matrix_parent_inverse
for m in [m for m in cord.modifiers if m.type == "ARMATURE"]:
    cord.modifiers.remove(m)
md = cord.modifiers.new("Armature", "ARMATURE")
md.object = arm

scene.render.film_transparent = True
scene.render.image_settings.color_mode = "RGBA"


def frame_camera(center_z, span, res_x, res_y, yaw_deg=5.0):
    cam = bpy.data.objects["Cam_Mascot"]
    cam.data.ortho_scale = span
    rz = math.radians(yaw_deg)
    dist = 2.4
    cam.location = Vector((math.sin(rz) * dist, -math.cos(rz) * dist, center_z))
    cam.rotation_euler = (Vector((0, 0, center_z)) - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y


if PHASE == "check":
    frame_camera(1.395, 0.50, 768, 768)
    scene.render.filepath = os.path.join(OUT, "_cord_check.png")
    bpy.ops.render.render(write_still=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "_cord_preview.blend"))
    print("CHECK DONE")
else:
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "kaset_mascot_master.blend"))
    frame_camera(1.395, 0.50, 1024, 1024)
    scene.render.filepath = os.path.join(OUT, "mascot_avatar_bust.png")
    bpy.ops.render.render(write_still=True)
    frame_camera(1.300, 0.78, 1024, 1600)
    scene.render.filepath = os.path.join(OUT, "mascot_halfbody.png")
    bpy.ops.render.render(write_still=True)

    for ob in list(bpy.data.objects):
        if ob.type not in {"MESH", "ARMATURE"}:
            bpy.data.objects.remove(ob, do_unlink=True)
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(OUT, "kaset_mascot.glb"),
        export_format="GLB", use_selection=True, export_yup=True,
        export_apply=False, export_animations=False, export_cameras=False,
        export_lights=False, export_morph=True, export_rest_position_armature=False)
    print("EXPORTED")
