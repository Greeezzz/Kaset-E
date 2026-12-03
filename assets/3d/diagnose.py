"""Diagnose why the yellow renders with a high blue channel."""
import bpy
import numpy as np

m = bpy.data.materials["Mat_Accent_Yellow"]
bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
print("NODES:", [(n.type, n.name) for n in m.node_tree.nodes])
for k in ("Base Color", "Metallic", "Roughness", "IOR", "Alpha",
          "Specular IOR Level", "Transmission Weight",
          "Coat Weight", "Sheen Weight", "Emission Strength"):
    if k in bsdf.inputs:
        v = bsdf.inputs[k].default_value
        try:
            v = tuple(round(float(x), 4) for x in v)
        except TypeError:
            v = round(float(v), 4)
        print("  %-20s %s" % (k, v))

col = list(bsdf.inputs["Base Color"].default_value)[:3]
lin = np.array(col)
srgb = np.where(lin <= 0.0031308, lin * 12.92,
                1.055 * np.power(np.clip(lin, 0, None), 1 / 2.4) - 0.055)
print("BASE linear:", np.round(lin, 4), " -> sRGB*255:", np.round(srgb * 255, 1),
      " expect (255, 230, 0)")

print("\nLIGHTS:")
for ob in bpy.data.objects:
    if ob.type == "LIGHT":
        print("  %-12s energy=%8.1f color=%s size=%s" %
              (ob.name, ob.data.energy,
               tuple(round(c, 3) for c in ob.data.color),
               (round(ob.data.size, 2), round(ob.data.size_y, 2))))
w = bpy.context.scene.world
bg = next(n for n in w.node_tree.nodes if n.type == "BACKGROUND")
print("WORLD color=%s strength=%.2f" %
      (tuple(round(c, 4) for c in bg.inputs[0].default_value),
       bg.inputs[1].default_value))
sc = bpy.context.scene
print("VIEW transform=%s look=%s exposure=%.2f" %
      (sc.view_settings.view_transform, sc.view_settings.look,
       sc.view_settings.exposure))