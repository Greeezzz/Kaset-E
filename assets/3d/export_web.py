"""Export kaset_web.glb + kaset_web_nodraco.glb from the existing
kaset_master.blend. Exports ONLY Kaset_Root and its 9 children; no lights,
no cameras, no empties other than the root.
Run:  blender -b kaset_master.blend -P export_web.py
"""
import bpy, os, json, struct

OUT = r"C:\Users\USER\kaset\assets\3d"
EXPECTED = ["Kaset_Root", "Shell_Body", "Trapezoid_Bridge", "Corner_Screws",
            "Label_TopStrip", "Label_Main", "Window_Glass",
            "Tape_Spools_Visual", "Reel_Left", "Reel_Right"]

root = bpy.data.objects.get("Kaset_Root")
if root is None:
    raise SystemExit("FATAL: Kaset_Root not found in the blend")

children = list(root.children)
print("ROOT children:", [c.name for c in children])

# select exactly the root + its children
for o in bpy.context.selected_objects:
    o.select_set(False)
root.select_set(True)
for c in children:
    c.select_set(True)
bpy.context.view_layer.objects.active = root

common = dict(export_format="GLB", use_selection=True, export_apply=True,
              export_yup=True, export_cameras=False, export_lights=False,
              export_extras=True, export_animations=False,
              export_materials="EXPORT", export_normals=True,
              export_tangents=False)

glb = os.path.join(OUT, "kaset_web.glb")
bpy.ops.export_scene.gltf(
    filepath=glb, export_draco_mesh_compression_enable=True,
    export_draco_mesh_compression_level=6,
    export_draco_position_quantization=14,
    export_draco_normal_quantization=10,
    export_draco_texcoord_quantization=12, **common)

glb2 = os.path.join(OUT, "kaset_web_nodraco.glb")
bpy.ops.export_scene.gltf(filepath=glb2,
                          export_draco_mesh_compression_enable=False, **common)


def glb_report(path):
    """Parse the GLB header + JSON chunk to verify node names and stats."""
    with open(path, "rb") as f:
        data = f.read()
    magic, version, length = struct.unpack("<III", data[:12])
    assert magic == 0x46546C67, "not a GLB"
    off = 12
    js = None
    while off < length:
        clen, ctype = struct.unpack("<II", data[off:off + 8])
        chunk = data[off + 8:off + 8 + clen]
        if ctype == 0x4E4F534A:
            js = json.loads(chunk.decode("utf-8"))
            break
        off += 8 + clen + ((4 - clen % 4) % 4)
    nodes = [n.get("name", "?") for n in js.get("nodes", [])]
    meshes = js.get("meshes", [])
    tris = 0
    for m in meshes:
        for p in m.get("primitives", []):
            acc = js["accessors"][p["indices"]] if "indices" in p else None
            if acc:
                tris += acc["count"] // 3
    ext = js.get("extensionsUsed", [])
    return dict(size=len(data), version=version, nodes=nodes,
                mesh_count=len(meshes), tris=tris, extensions=ext,
                materials=[m.get("name") for m in js.get("materials", [])],
                json=js)


print("\n=== EXPORT REPORT ===")
for p in (glb, glb2):
    r = glb_report(p)
    print("\n%s" % os.path.basename(p))
    print("  size        : %.1f KB (%d bytes)" % (r["size"] / 1024.0, r["size"]))
    print("  glTF version: %d" % r["version"])
    print("  extensions  : %s" % (r["extensions"] or "none"))
    print("  meshes      : %d   triangles: %d" % (r["mesh_count"], r["tris"]))
    print("  materials   : %s" % r["materials"])
    print("  nodes (%d)   : %s" % (len(r["nodes"]), r["nodes"]))

missing = [n for n in EXPECTED if n not in glb_report(glb)["nodes"]]
print("\nEXPECTED NODES PRESENT:", "YES" if not missing else "MISSING %s" % missing)

# reel pivot check straight from the glTF node transforms
js = glb_report(glb)["json"]
print("\n=== WEB ANIMATION PIVOTS (glTF Y-up space) ===")
for n in js["nodes"]:
    nm = n.get("name", "")
    if nm in ("Reel_Left", "Reel_Right", "Kaset_Root"):
        t = n.get("translation", [0, 0, 0])
        print("  %-11s translation = (%.4f, %.4f, %.4f)  rotation-axis = Y"
              % (nm, t[0], t[1], t[2]))
print("\nEXPORT DONE")