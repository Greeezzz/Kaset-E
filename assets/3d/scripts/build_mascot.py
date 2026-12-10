"""Build kaset mascot: VRM character + mini cassette pendant, posed, lit, exported.
Run: blender -b --factory-startup --python scripts/build_mascot.py
"""
import bpy, os, math, json
from mathutils import Vector, Matrix, Quaternion, Euler

OUT = r"C:/Users/USER/kaset/assets/3d"
CHAR_GLB = r"C:/Users/USER/AppData/Local/Temp/kaset_char.glb"
CASSETTE = os.path.join(OUT, "kaset_web_nodraco.glb")
CHECK_ONLY = os.environ.get("MASCOT_CHECK") == "1"

FRONT = -1.0  # character faces -Y

# ---------------------------------------------------------------- scene reset
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
vl = bpy.context.view_layer

# ---------------------------------------------------------------- import char
bpy.ops.import_scene.gltf(filepath=CHAR_GLB)
arm = bpy.data.objects["Armature"]
body, face, hair = (bpy.data.objects[n] for n in ("Body", "Face", "Hair"))
if "Icosphere" in bpy.data.objects:
    bpy.data.objects.remove(bpy.data.objects["Icosphere"], do_unlink=True)


def bones_head(name):
    return arm.data.bones[name].head_local.copy()


# ---------------------------------------------------------------- pose: relax
def aim_bone(pb_name, d1):
    """Rotate bone about its head so its current joint direction -> d1 (world)."""
    pb = arm.pose.bones[pb_name]
    if not pb.children:
        return
    d0 = pb.children[0].head - pb.head
    if d0.length < 1e-6:
        return
    q = d0.normalized().rotation_difference(d1.normalized())
    pivot = pb.head.copy()
    pb.matrix = Matrix.Translation(pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot) @ pb.matrix
    vl.update()


# anatomical rest directions (glTF rest bone tails are artificial; use joint chain)
UA_L = bones_head("J_Bip_L_LowerArm") - bones_head("J_Bip_L_UpperArm")
UA_R = bones_head("J_Bip_R_LowerArm") - bones_head("J_Bip_R_UpperArm")
LA_L = bones_head("J_Bip_L_Hand") - bones_head("J_Bip_L_LowerArm")
LA_R = bones_head("J_Bip_R_Hand") - bones_head("J_Bip_R_LowerArm")

# slight shoulder drop for relaxed silhouette
for side, sgn in (("L", 1.0), ("R", -1.0)):
    pb = arm.pose.bones[f"J_Bip_{side}_Shoulder"]
    q = Quaternion(Vector((0.0, 1.0, 0.0)), math.radians(-9.0 * sgn))
    pivot = pb.head.copy()
    pb.matrix = Matrix.Translation(pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot) @ pb.matrix
vl.update()

aim_bone("J_Bip_L_UpperArm", Vector((0.30, FRONT * 0.04, -0.95)))
aim_bone("J_Bip_R_UpperArm", Vector((-0.30, FRONT * 0.04, -0.95)))
aim_bone("J_Bip_L_LowerArm", Vector((0.16, FRONT * 0.26, -0.95)))
aim_bone("J_Bip_R_LowerArm", Vector((-0.16, FRONT * 0.26, -0.95)))

# hands: tiny inward relax
for side, sgn in (("L", 1.0), ("R", -1.0)):
    pb = arm.pose.bones[f"J_Bip_{side}_Hand"]
    q = Quaternion(Vector((0.0, 0.0, 1.0)), math.radians(-10.0 * sgn))
    pivot = pb.head.copy()
    pb.matrix = Matrix.Translation(pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot) @ pb.matrix
vl.update()

# charming head tilt
pb = arm.pose.bones["J_Bip_C_Head"]
q = (Quaternion(Vector((0.0, 1.0, 0.0)), math.radians(8.0))
     @ Quaternion(Vector((0.0, 0.0, 1.0)), math.radians(3.0)))
pivot = pb.head.copy()
pb.matrix = Matrix.Translation(pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot) @ pb.matrix
vl.update()

# subtle cheerful expression
keys = face.data.shape_keys.key_blocks
for k, v in (("Fcl_EYE_Joy", 0.30), ("Fcl_MTH_Joy", 0.35), ("Fcl_BRW_Joy", 0.15)):
    if k in keys:
        keys[k].value = v
face.data.update()

# ---------------------------------------------------------------- pendant geo
# chest surface: ray from far front toward +Y at pawn height
dg = vl.depsgraph


def chest_surface_y(z, x=0.0):
    origin = Vector((x, -0.6, z))
    hit, loc, nor, idx, ob, m = scene.ray_cast(dg, origin, Vector((0, 1, 0)))
    return (loc.y if hit else 0.0), (ob.name if hit else None), nor if hit else None


PEND_W = 0.043          # 4.3 cm wide pendant
PEND_Z = 1.208          # upper-chest

before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=CASSETTE)
new_objs = [o for o in bpy.data.objects if o not in before]
meshes = [o for o in new_objs if o.type == "MESH"]
roots = [o for o in new_objs if o.type == "EMPTY"]
root = roots[0] if roots else None

# join cassette parts into a single pendant object, keeping the root as parent
for o in meshes:
    o.select_set(True)
vl.objects.active = meshes[0]
bpy.ops.object.join()
pend = vl.objects.active
pend.name = "Cassette_Pendant"


def reset_xform(ob):
    ob.location = (0, 0, 0)
    ob.rotation_euler = (0, 0, 0)
    ob.scale = (1, 1, 1)


# bake root transform into the mesh so we can position freely
bpy.ops.object.select_all(action="DESELECT")
pend.select_set(True)
vl.objects.active = pend
if pend.parent:
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
vl.update()
reset_xform(pend)
vl.update()
pend.data.transform(pend.matrix_world)
pend.matrix_world = Matrix()
if root:
    bpy.data.objects.remove(root, do_unlink=True)

# scale so that its width = PEND_W
bb = [Vector(c) for c in pend.bound_box]
w = max(v.x for v in bb) - min(v.x for v in bb)
s = PEND_W / w
pend.scale = (s, s, s)
bpy.ops.object.select_all(action="DESELECT")
pend.select_set(True)
vl.objects.active = pend
bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)

# glass material fix
for mname in ("Mat_Window_Glass",):
    mat = bpy.data.materials.get(mname)
    if mat and mat.use_nodes:
        for n in mat.node_tree.nodes:
            if n.type == "BSDF_PRINCIPLED":
                n.inputs["Alpha"].default_value = 0.08
                n.inputs["Roughness"].default_value = 0.28
        if hasattr(mat, "surface_render_method"):
            mat.surface_render_method = "BLENDED"

# place against chest
ysurf, hitname, nrm = chest_surface_y(PEND_Z)
pend.rotation_euler = Euler((math.radians(-12.0), 0.0, math.radians(1.5)), "XYZ")
vl.update()
pd = pend.dimensions
pend.location = Vector((0.0, ysurf - pd.y * 0.5 - 0.008, PEND_Z))
vl.update()
print("PEND dims", tuple(round(v, 4) for v in pend.dimensions), "ysurf", round(ysurf, 4), hitname,
      "loc", tuple(round(v, 4) for v in pend.location))

# ---------------------------------------------------------------- cord
drop = PEND_Z + pend.dimensions.z * 0.5 + 0.0055
bail_y = pend.location.y + 0.001
OFF = 0.0045


def surf(x, z, front=True):
    y0 = -0.9 if front else 0.9
    d = Vector((0, 1, 0)) if front else Vector((0, -1, 0))
    hit, loc, nor, idx, ob, m = scene.ray_cast(vl.depsgraph, Vector((x, y0, z)), d)
    return loc.y if hit else None


def node(x, z, front, fallback):
    y = surf(x, z, front)
    if y is None:
        y = fallback
    return (x, y + OFF if not front else y - OFF, z)


pts = [
    node(0.000, 1.352, False, 0.095),
    node(0.048, 1.342, False, 0.080),
    node(0.078, 1.310, True, -0.030),
    node(0.058, 1.286, True, -0.045),
    node(0.030, 1.250, True, -0.070),
    (0.000, bail_y, drop),
    node(-0.030, 1.250, True, -0.070),
    node(-0.058, 1.286, True, -0.045),
    node(-0.078, 1.310, True, -0.030),
    node(-0.048, 1.342, False, 0.080),
]
print("CORD_PTS", [tuple(round(c, 3) for c in p) for p in pts])

crv = bpy.data.curves.new("Necklace_Cord", "CURVE")
crv.dimensions = "3D"
crv.bevel_depth = 0.0022
crv.bevel_resolution = 3
crv.resolution_u = 16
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

# bail / clasp: small torus at pendant top
bpy.ops.mesh.primitive_torus_add(
    major_radius=0.0042, minor_radius=0.0011,
    location=(0.0, bail_y - 0.002, drop - 0.001),
    rotation=(math.radians(90), 0, 0), major_segments=24, minor_segments=8)
bail = vl.objects.active
bail.name = "Cassette_Bail"

# cord material
mat_cord = bpy.data.materials.new("Mat_Cord_Charcoal")
mat_cord.use_nodes = True
bsdf = mat_cord.node_tree.nodes["Principled BSDF"]
bsdf.inputs["Base Color"].default_value = (0.055, 0.055, 0.062, 1.0)
bsdf.inputs["Roughness"].default_value = 0.55
bsdf.inputs["Metallic"].default_value = 0.25
for ob in (cord, bail):
    ob.data.materials.clear()
    ob.data.materials.append(mat_cord)

# ---------------------------------------------------------------- skin to bone
def skin_rigid(ob, bone_name):
    for vg in list(ob.vertex_groups):
        ob.vertex_groups.remove(vg)
    vg = ob.vertex_groups.new(name=bone_name)
    vg.add(range(len(ob.data.vertices)), 1.0, "REPLACE")
    ob.parent = arm
    ob.parent_type = "OBJECT"
    ob.matrix_parent_inverse = Matrix()
    # keep world placement
    for m in [m for m in ob.modifiers if m.type == "ARMATURE"]:
        ob.modifiers.remove(m)
    md = ob.modifiers.new("Armature", "ARMATURE")
    md.object = arm


for ob in (pend, cord, bail):
    skin_rigid(ob, "J_Bip_C_UpperChest")

# ---------------------------------------------------------------- lighting
def area_light(name, loc, target, power, size, color=(1, 1, 1)):
    ld = bpy.data.lights.new(name, "AREA")
    ld.energy = power
    ld.size = size
    ld.color = color
    ob = bpy.data.objects.new(name, ld)
    scene.collection.objects.link(ob)
    ob.location = loc
    d = (Vector(target) - Vector(loc))
    ob.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    return ob


light_rig = [
    area_light("Key_Soft", (-1.15, FRONT * 1.55, 1.95), (0, -0.03, 1.34), 95, 1.6, (1.0, 0.985, 0.96)),
    area_light("Fill_Soft", (1.35, FRONT * 1.25, 1.35), (0, -0.02, 1.28), 42, 2.0, (0.95, 0.97, 1.0)),
    area_light("Rim_Soft", (0.55, -FRONT * 1.45, 2.0), (0, 0.0, 1.42), 55, 1.2, (1.0, 1.0, 1.0)),
]

world = bpy.data.worlds.new("Mascot_World")
scene.world = world
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.52, 0.55, 0.60, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.28

# ---------------------------------------------------------------- render setup
try:
    scene.render.engine = "BLENDER_EEVEE_NEXT"
except TypeError:
    scene.render.engine = "BLENDER_EEVEE"
print("ENGINE", scene.render.engine)
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.view_settings.look = "None"
scene.view_settings.exposure = -0.15
scene.render.resolution_percentage = 100
if hasattr(scene, "eevee"):
    try:
        scene.eevee.taa_render_samples = 64
        scene.eevee.use_shadows = True
    except Exception:
        pass

camd = bpy.data.cameras.new("Cam_Mascot")
camd.type = "ORTHO"
cam = bpy.data.objects.new("Cam_Mascot", camd)
scene.collection.objects.link(cam)
scene.camera = cam


def frame_camera(center_z, span, res_x, res_y, yaw_deg=6.0):
    camd.ortho_scale = span
    rz = math.radians(yaw_deg)
    dist = 2.4
    cam.location = Vector((math.sin(rz) * dist, FRONT * math.cos(rz) * dist, center_z))
    d = Vector((0, 0, center_z)) - cam.location
    cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y


# ---------------------------------------------------------------- save .blend
blend_path = os.path.join(OUT, "kaset_mascot_master.blend")
bpy.ops.wm.save_as_mainfile(filepath=blend_path)
print("SAVED", blend_path)

# ---------------------------------------------------------------- render checks
if CHECK_ONLY and os.environ.get("MASCOT_NORENDER") != "1":
    frame_camera(1.36, 0.60, 640, 640, yaw_deg=8.0)
    scene.render.filepath = os.path.join(OUT, "_check_pendant.png")
    bpy.ops.render.render(write_still=True)
    print("CHECK RENDER DONE")

if CHECK_ONLY:
    raise SystemExit(0)

# ---------------------------------------------------------------- final renders
frame_camera(1.395, 0.50, 1024, 1024, yaw_deg=5.0)
scene.render.filepath = os.path.join(OUT, "mascot_avatar_bust.png")
bpy.ops.render.render(write_still=True)

frame_camera(1.300, 0.78, 1024, 1600, yaw_deg=5.0)
scene.render.filepath = os.path.join(OUT, "mascot_halfbody.png")
bpy.ops.render.render(write_still=True)

# ---------------------------------------------------------------- export glb
for ob in list(bpy.data.objects):
    if ob.type not in {"MESH", "ARMATURE"}:
        bpy.data.objects.remove(ob, do_unlink=True)
bpy.ops.object.select_all(action="SELECT")
glb = os.path.join(OUT, "kaset_mascot.glb")
bpy.ops.export_scene.gltf(
    filepath=glb,
    export_format="GLB",
    use_selection=True,
    export_yup=True,
    export_apply=False,
    export_animations=False,
    export_cameras=False,
    export_lights=False,
    export_morph=True,
    export_rest_position_armature=False,
)
print("EXPORTED", glb)
