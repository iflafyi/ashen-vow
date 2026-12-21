# Title key art: knight with sword before the shrine, dead trees and ruins behind, dusk light.
# Run: blender -b --python blender/render_title.py -- assets
# Output: assets/title.png (Cycles CPU, 320 samples, 1024x576). Then run blender/quantize_title.py to fit the size budget.
import bpy, sys, os, math
from mathutils import Vector, Matrix, Euler

ASSETS = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "assets"
OUT = os.path.join(ASSETS, "title.png")

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def imp(name, loc=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
    before = set(bpy.data.objects)
    bpy.ops.wm.obj_import(filepath=os.path.join(ASSETS, name + ".obj"),
                          forward_axis="NEGATIVE_Z", up_axis="Y")
    new = [o for o in bpy.data.objects if o not in before]
    # the OBJ importer stores its Y-up -> Z-up correction as object rotation; keep it and compose
    R = Euler([math.radians(a) for a in rot], "XYZ").to_matrix().to_4x4()
    T = Matrix.Translation(Vector(loc))
    S = Matrix.Scale(scale, 4)
    for o in new:
        o.matrix_basis = T @ R @ S @ o.matrix_basis
    return new


imp("knight", (0, 0, 0))
imp("sword", (0.46, 0.05, 0.62), (90, 0, 0))         # blade raised beside the right hand
imp("shrine", (0, -2.4, 0))
imp("tree", (-3.4, -4.6, 0), (0, 0, 25))
imp("tree", (3.6, -5.4, 0), (0, 0, -40), 1.2)
imp("wall", (-1.6, -7.8, 0), (0, 0, 14), 1.4)
imp("arch", (2.6, -9.0, 0), (0, 0, -8), 1.1)
imp("brazier", (-1.3, -2.0, 0), (0, 0, 0))
imp("rocks", (1.6, -2.2, 0), (0, 0, 60))

# dusk materials: darken diffuse, make embers glow
for m in bpy.data.materials:
    if not m.use_nodes:
        continue
    b = m.node_tree.nodes.get("Principled BSDF")
    if b is None:
        continue
    col = tuple(m.diffuse_color)
    b.inputs["Base Color"].default_value = col
    if m.name in ("ember", "eye", "glow_green"):
        b.inputs["Emission Color"].default_value = col
        b.inputs["Emission Strength"].default_value = 7.0

ground = bpy.data.meshes.new("ground")
ground.from_pydata([(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)], [], [(0, 1, 2, 3)])
gob = bpy.data.objects.new("ground", ground)
bpy.context.collection.objects.link(gob)
gm = bpy.data.materials.new("ground_m"); gm.use_nodes = True
gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.1, 0.1, 0.11, 1)
ground.materials.append(gm)

world = bpy.data.worlds.new("dusk"); scene.world = world; world.use_nodes = True
world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.05, 0.07, 0.10, 1)
world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.35

sun = bpy.data.lights.new("moon", "SUN"); sun.energy = 0.8; sun.color = (0.6, 0.7, 1.0)
sob = bpy.data.objects.new("moon", sun); bpy.context.collection.objects.link(sob)
sob.rotation_euler = (math.radians(65), 0, math.radians(160))

warm = bpy.data.lights.new("shrine_fire", "POINT"); warm.energy = 220
warm.color = (1.0, 0.5, 0.2); warm.shadow_soft_size = 0.6
wob = bpy.data.objects.new("shrine_fire", warm); bpy.context.collection.objects.link(wob)
wob.location = (0.0, -1.7, 1.0)

fill = bpy.data.lights.new("rim", "POINT"); fill.energy = 120; fill.color = (0.4, 0.5, 0.8)
fob = bpy.data.objects.new("rim", fill); bpy.context.collection.objects.link(fob)
fob.location = (-2.5, -1.0, 2.5)

cam = bpy.data.cameras.new("cam"); cam.lens = 50
cob = bpy.data.objects.new("cam", cam); bpy.context.collection.objects.link(cob)
cob.location = Vector((0.9, 4.6, 1.5))
target = Vector((0.0, -1.0, 1.15))
cob.rotation_euler = (target - cob.location).to_track_quat("-Z", "Y").to_euler()
scene.camera = cob

scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 320
scene.cycles.use_denoising = False
scene.view_settings.view_transform = "Filmic"
scene.render.resolution_x, scene.render.resolution_y = 1024, 576
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGB"
scene.render.image_settings.compression = 100
scene.render.filepath = OUT
bpy.ops.render.render(write_still=True)
print("TITLE", OUT)
