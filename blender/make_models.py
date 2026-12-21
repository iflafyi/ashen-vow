# Generates low-poly models for Ashen Vow and exports them as OBJ+MTL.
# Run: blender -b --python blender/make_models.py -- <out_dir>
# Convention: +Z up, +Y = character forward (exports as -Z forward, Y up).
import bpy, sys, os, math

out = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "assets"
os.makedirs(out, exist_ok=True)

def clear():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()

def mat(name, rgb):
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*rgb, 1)
        m.diffuse_color = (*rgb, 1)
    return m

def part(kind, loc, scale, m, rot=(0, 0, 0)):
    if kind == "cube":
        bpy.ops.mesh.primitive_cube_add(size=1, location=loc)
    elif kind == "sphere":
        bpy.ops.mesh.primitive_uv_sphere_add(segments=8, ring_count=6, radius=0.5, location=loc)
    elif kind == "cone":
        bpy.ops.mesh.primitive_cone_add(vertices=6, radius1=0.5, depth=1, location=loc)
    elif kind == "cyl":
        bpy.ops.mesh.primitive_cylinder_add(vertices=8, radius=0.5, depth=1, location=loc)
    o = bpy.context.active_object
    o.scale = scale
    o.rotation_euler = [math.radians(a) for a in rot]
    o.data.materials.append(m)
    return o

def export(name):
    bpy.ops.object.select_all(action="SELECT")
    bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.join()
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.wm.obj_export(filepath=os.path.join(out, name + ".obj"), export_selected_objects=True,
                          export_uv=False, export_normals=False, export_materials=True,
                          forward_axis="NEGATIVE_Z", up_axis="Y")
    clear()

steel = mat("steel", (0.62, 0.64, 0.70))
dark = mat("dark", (0.16, 0.15, 0.18))
cape = mat("cape", (0.45, 0.30, 0.15))
leather = mat("leather", (0.30, 0.20, 0.12))
visor = mat("visor", (0.05, 0.05, 0.06))
blade = mat("blade", (0.85, 0.88, 0.95))
gold = mat("gold", (0.80, 0.60, 0.20))
husk = mat("husk", (0.36, 0.42, 0.32))
rag = mat("rag", (0.25, 0.22, 0.20))
eye = mat("eye", (1.0, 0.85, 0.35))
ember = mat("ember", (1.0, 0.45, 0.05))
crimson = mat("crimson", (0.42, 0.09, 0.07))
bone = mat("bone", (0.88, 0.80, 0.62))
stone = mat("stone", (0.42, 0.40, 0.44))

clear()
# ---- knight (player) ----
part("cube", (-0.14, 0, 0.35), (0.16, 0.2, 0.7), dark)          # legs
part("cube", (0.14, 0, 0.35), (0.16, 0.2, 0.7), dark)
part("cube", (0, 0, 0.98), (0.55, 0.32, 0.62), steel)           # torso
part("cube", (0, 0, 0.72), (0.6, 0.36, 0.12), leather)          # belt
part("cube", (0, -0.2, 0.85), (0.6, 0.06, 0.95), cape)          # cape
part("sphere", (-0.36, 0, 1.25), (0.3, 0.3, 0.26), steel)       # pauldrons
part("sphere", (0.36, 0, 1.25), (0.3, 0.3, 0.26), steel)
part("cyl", (0, 0, 1.52), (0.36, 0.36, 0.38), steel)            # helm
part("cone", (0, 0, 1.78), (0.36, 0.36, 0.18), steel)
part("cube", (0, 0.17, 1.55), (0.26, 0.04, 0.06), visor)        # visor slit
part("cube", (-0.42, 0.18, 0.95), (0.08, 0.42, 0.55), leather)  # shield
part("cube", (-0.47, 0.2, 0.95), (0.03, 0.3, 0.4), gold)
export("knight")

# ---- sword (origin at grip, blade along +Y) ----
part("cube", (0, 0.65, 0), (0.07, 1.1, 0.02), blade)
part("cube", (0, 0.08, 0), (0.32, 0.06, 0.06), gold)
part("cube", (0, -0.08, 0), (0.05, 0.22, 0.05), leather)
export("sword")

# ---- husk (hunched undead) ----
part("cube", (-0.13, 0, 0.32), (0.13, 0.15, 0.64), rag)
part("cube", (0.13, 0, 0.32), (0.13, 0.15, 0.64), rag)
part("cube", (0, 0.08, 0.9), (0.46, 0.3, 0.6), husk, rot=(18, 0, 0))
part("cube", (0, 0.06, 0.78), (0.5, 0.34, 0.3), rag)
part("sphere", (0, 0.28, 1.28), (0.32, 0.34, 0.32), husk)
part("sphere", (-0.08, 0.43, 1.31), (0.07, 0.05, 0.07), eye)
part("sphere", (0.08, 0.43, 1.31), (0.07, 0.05, 0.07), eye)
part("cube", (-0.33, 0.25, 0.75), (0.1, 0.1, 0.7), husk, rot=(-30, 0, 0))
part("cube", (0.33, 0.25, 0.75), (0.1, 0.1, 0.7), husk, rot=(-30, 0, 0))
export("husk")

# ---- boss: Cinder Warden ----
part("cube", (-0.35, 0, 0.5), (0.3, 0.32, 1.0), dark)
part("cube", (0.35, 0, 0.5), (0.3, 0.32, 1.0), dark)
part("cube", (0, 0, 1.55), (1.25, 0.8, 1.2), crimson)
part("sphere", (0, 0.38, 1.6), (0.45, 0.2, 0.45), ember)        # molten core
part("sphere", (-0.8, 0, 2.1), (0.6, 0.6, 0.5), dark)
part("sphere", (0.8, 0, 2.1), (0.6, 0.6, 0.5), dark)
part("cube", (-0.95, 0.15, 1.3), (0.3, 0.3, 1.1), crimson)
part("cube", (0.95, 0.15, 1.3), (0.3, 0.3, 1.1), crimson)
part("cube", (0.95, 0.5, 0.75), (0.5, 0.6, 0.5), stone)         # stone fist
part("sphere", (0, 0.15, 2.45), (0.6, 0.6, 0.55), crimson)      # head
part("sphere", (-0.15, 0.42, 2.5), (0.12, 0.08, 0.1), ember)
part("sphere", (0.15, 0.42, 2.5), (0.12, 0.08, 0.1), ember)
part("cone", (-0.35, 0.05, 2.95), (0.22, 0.22, 0.7), bone, rot=(0, -25, 0))
part("cone", (0.35, 0.05, 2.95), (0.22, 0.22, 0.7), bone, rot=(0, 25, 0))
export("warden")

# ---- shrine ----
part("cyl", (0, 0, 0.12), (1.1, 1.1, 0.24), stone)
part("cyl", (0, 0, 0.32), (0.75, 0.75, 0.18), stone)
part("cube", (0, 0, 0.9), (0.06, 0.02, 1.1), blade, rot=(0, 12, 0))
part("cube", (0.1, 0, 1.45), (0.3, 0.06, 0.06), gold, rot=(0, 12, 0))
for i in range(6):
    a = i / 6 * math.tau
    part("cube", (math.cos(a) * 0.55, math.sin(a) * 0.55, 0.45), (0.14, 0.14, 0.12), dark)
export("shrine")
print("MODELS DONE", out)
