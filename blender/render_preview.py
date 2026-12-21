# Imports every produced OBJ into one grid and renders a Cycles preview (CPU, 16 samples, 1600x900).
# Run: blender -b --python blender/render_preview.py -- assets
import bpy, sys, os, math
from mathutils import Vector

ASSETS = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "assets"
OUT = "/tmp/claude-0/s/353170482144/scratchpad/preview.png"
NAMES = ["knight", "husk", "archer", "brute", "warden", "abbot", "king",
         "sword", "shrine", "wall", "pillar", "pillar_broken", "tree", "grave", "brazier", "crate",
         "rocks", "statue", "bones", "arch", "banner", "gate", "lantern"]
COLS, SP = 6, 5.0

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

for i, name in enumerate(NAMES):
    before = set(bpy.data.objects)
    bpy.ops.wm.obj_import(filepath=os.path.join(ASSETS, name + ".obj"),
                          forward_axis="NEGATIVE_Z", up_axis="Y")
    new = [o for o in bpy.data.objects if o not in before]
    pts = []
    for o in new:
        pts += [o.matrix_world @ v.co for v in o.data.vertices]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), 0))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), 0))
    cx, cy = (lo.x + hi.x) / 2, (lo.y + hi.y) / 2
    gx = (i % COLS) * SP
    gy = -(i // COLS) * SP
    for o in new:
        o.location.x += gx - cx
        o.location.y += gy - cy

# colours: diffuse (Kd) -> base colour; glowing materials get emission
for m in bpy.data.materials:
    if not m.use_nodes:
        continue
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    if bsdf is None:
        continue
    col = tuple(m.diffuse_color)
    bsdf.inputs["Base Color"].default_value = col
    if m.name in ("ember", "eye", "glow_green"):
        bsdf.inputs["Emission Color"].default_value = col
        bsdf.inputs["Emission Strength"].default_value = 4.0

ground = bpy.data.meshes.new("ground")
ground.from_pydata([(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)], [], [(0, 1, 2, 3)])
gob = bpy.data.objects.new("ground", ground)
bpy.context.collection.objects.link(gob)
gm = bpy.data.materials.new("ground_m"); gm.use_nodes = True
gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.2, 0.2, 0.2, 1)
ground.materials.append(gm)

sun = bpy.data.lights.new("sun", "SUN"); sun.energy = 3.0
sob = bpy.data.objects.new("sun", sun); bpy.context.collection.objects.link(sob)
sob.rotation_euler = (math.radians(50), 0, math.radians(30))

world = bpy.data.worlds.new("w"); scene.world = world; world.use_nodes = True
world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.35, 0.37, 0.42, 1)

cam = bpy.data.cameras.new("cam"); cam.type = "ORTHO"; cam.ortho_scale = 30
cob = bpy.data.objects.new("cam", cam); bpy.context.collection.objects.link(cob)
target = Vector(((COLS - 1) * SP / 2, -(len(NAMES) // COLS) * SP / 2, 1.0))
eye = target + Vector((0, 30, 22))
cob.location = eye
cob.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
scene.camera = cob

scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 16
scene.cycles.use_denoising = False
scene.view_settings.view_transform = "Standard"
scene.render.resolution_x, scene.render.resolution_y = 1600, 900
scene.render.filepath = OUT
scene.render.image_settings.file_format = "PNG"
bpy.ops.render.render(write_still=True)
print("PREVIEW", OUT)
