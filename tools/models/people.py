"""The people in the gliders: real human shapes from MakeHuman, dressed, in a seat, with a bob against the sun. `build.py` runs this.

Bodies, skins and clothes come from the MakeHuman community and are in the public domain (CC0), see the README. The bob and the
harness are made here. Each person becomes one file with a skeleton, which game/person.gd moves, and pictures beside it.
"""
import glob
import math
import pathlib
import sys

import numpy as np

import addon_utils
import bpy
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

said = sys.argv[sys.argv.index("--") + 1:]
WHO, ASSETS, TARGET = said[0], said[1], pathlib.Path(said[2])

#: Who sits there. Shape: 0 to 1, where 0.5 is the usual one. `size` in pixels of the largest pictures.
PEOPLE = {
    "luc": dict(gender=1.0, age=0.64, muscle=0.50, weight=0.55, height=0.50, proportions=0.60, race="caucasian", skin="middleage_caucasian_male",
                brows="eyebrow002", hair="short02", hair_colour=(0.24, 0.19, 0.15), shirt="toigo_basic_tucked_t-shirt", shirt_colour=(0.55, 0.66, 0.80), trousers="cortu_cargo_pants",
                trousers_colour=(0.60, 0.55, 0.44), shoes="shoes05", bob=(0.86, 0.83, 0.72), glasses=True),
    "anne": dict(gender=0.0, age=0.55, muscle=0.50, weight=0.47, height=0.52, proportions=0.60, race="caucasian", skin="young_caucasian_female",
                 brows="eyebrow006", hair="bob02", hair_colour=(0.33, 0.22, 0.13), shirt="toigo_basic_tucked_t-shirt", shirt_colour=(0.80, 0.80, 0.78), trousers="toigo_wool_pants",
                 trousers_colour=(0.24, 0.30, 0.42), shoes="shoes06", bob=(0.30, 0.38, 0.52), glasses=True),
    "karim": dict(gender=1.0, age=0.56, muscle=0.55, weight=0.52, height=0.56, proportions=0.60, race="african", skin="young_african_male",
                  brows="eyebrow002", hair="short03", hair_colour=(0.05, 0.045, 0.04), shirt="toigo_basic_tucked_t-shirt", shirt_colour=(0.62, 0.20, 0.17), trousers="cortu_cargo_pants",
                  trousers_colour=(0.30, 0.32, 0.36), shoes="shoes05", bob=(0.90, 0.89, 0.85), glasses=True),
}
who = PEOPLE[WHO]

bpy.ops.wm.read_factory_settings(use_empty=True)
addon_utils.enable("bl_ext.user_default.mpfb", default_set=True)
from bl_ext.user_default.mpfb.services.humanservice import HumanService  # noqa: E402
from bl_ext.user_default.mpfb.services.targetservice import TargetService  # noqa: E402

scene = bpy.context.scene


def asset(pattern):
    found = sorted(glob.glob(f"{ASSETS}/{pattern}"))
    if not found:
        sys.exit(f"MISSING: {pattern} in {ASSETS}")
    return found[0]


# --- Body and clothes ------------------------------------------------------------------------------------------------

macro = TargetService.get_default_macro_info_dict()
macro.update({k: who[k] for k in ("gender", "age", "muscle", "weight", "height", "proportions")})
macro["race"] = {r: float(r == who["race"]) for r in ("asian", "caucasian", "african")}
human = HumanService.create_human(macro_detail_dict=macro)
rig = HumanService.add_builtin_rig(human, "game_engine")
HumanService.set_character_skin(asset(f"skins/{who['skin']}/*.mhmat"), human, skin_type="MAKESKIN")
parts = {"body": human}
for name, kind, pattern in [("eyes", "Eyes", "eyes/high-poly/*.mhclo"), ("brows", "Eyebrows", f"eyebrows/{who['brows']}/*.mhclo"), ("hair", "Hair", f"hair/{who['hair']}/*.mhclo"),
                            ("shirt", "Clothes", f"clothes/{who['shirt']}/*.mhclo"), ("trousers", "Clothes", f"clothes/{who['trousers']}/*.mhclo"),
                            ("shoes", "Clothes", f"clothes/{who['shoes']}/*.mhclo"), ("glasses", "Clothes", "clothes/spamrakuen_sagerfrogs_glasses_03/*.mhclo")]:
    parts[name] = HumanService.add_mhclo_asset(asset(pattern), human, asset_type=kind, subdiv_levels=0, material_type="MAKESKIN")


def apply(thing):
    """Applies its shape and its modifiers, and leaves the skeleton to `freeze`."""
    with bpy.context.temp_override(object=thing, active_object=thing, selected_objects=[thing], selected_editable_objects=[thing]):
        if thing.data.shape_keys:
            bpy.ops.object.shape_key_remove(all=True, apply_mix=True)
        for name in [m.name for m in thing.modifiers if m.type != "ARMATURE"]:
            bpy.ops.object.modifier_apply(modifier=name)


def points(thing):
    v = np.empty(len(thing.data.vertices) * 3)
    thing.data.vertices.foreach_get("co", v)
    m = np.array(thing.matrix_world)
    return v.reshape(-1, 3) @ m[:3, :3].T + m[:3, 3]


def remove(thing, chosen):
    """Removes these vertices."""
    import bmesh
    mesh = bmesh.new()
    mesh.from_mesh(thing.data)
    mesh.verts.ensure_lookup_table()
    bmesh.ops.delete(mesh, geom=[mesh.verts[i] for i in np.flatnonzero(chosen)], context="VERTS")
    mesh.to_mesh(thing.data)
    mesh.free()


for thing in parts.values():
    apply(thing)

# --- A bob: a soft cotton hat with a seam around the crown and a brim that slopes down -------------------------------------------

bones = rig.data.bones
skull = points(human)
top_of_neck = np.array(bones["head"].head_local)
inside = skull[(skull[:, 2] > top_of_neck[2] + 0.075) & (np.abs(skull[:, 0]) < 0.2)]
crown_top = inside[:, 2].max()
middle = np.array([0.0, (inside[:, 1].max() + inside[:, 1].min()) / 2, 0.0])


def around_head(high, turn):
    """How far the head reaches from its middle at this height, in this direction. 0 is ahead."""
    way = np.array([math.sin(turn), -math.cos(turn)])
    near = skull[np.abs(skull[:, 2] - high) < 0.012][:, :2] - middle[:2]
    near = near[np.abs(near @ np.array([way[1], -way[0]])) < 0.03]
    return max((near @ way).max() if len(near) else 0.0, 0.0)


def make(name, rows, around=True, along=None):
    """A sheet of these rows of points. `along`: how far each row is up the picture."""
    count = len(rows[0])
    faces = [(i * count + k, i * count + (k + 1) % count, (i + 1) * count + (k + 1) % count, (i + 1) * count + k)
             for i in range(len(rows) - 1) for k in range(count if around else count - 1)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for r in rows for p in r], [], faces)
    mesh.update()
    uv = mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        ks = [mesh.loops[i].vertex_index % count for i in poly.loop_indices]
        for i, k in zip(poly.loop_indices, ks):
            row = mesh.loops[i].vertex_index // count
            uv.data[i].uv = ((k if not (max(ks) == count - 1 and 0 in ks and k == 0) else count) / count * 6.0, along[row] if along else row / (len(rows) - 1) * 2.4)
    thing = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(thing)
    for poly in mesh.polygons:
        poly.use_smooth = True
    return thing


def seat_of_bob(turn):
    """How high its band is: over the eyebrows, and lower at the back."""
    return crown_top - 0.082 + 0.019 * math.cos(turn)


def bob():
    rng = np.random.default_rng(len(WHO) * 7)
    waves = [(int(rng.integers(2, 6)), rng.uniform(0, 6.28), rng.uniform(0.5, 1)) for _ in range(5)]
    turns = np.linspace(0, math.tau, 96, endpoint=False)
    band = np.array([around_head(seat_of_bob(t), t) + 0.0075 for t in turns])
    band = np.convolve(np.pad(band, 10, mode="wrap"), np.ones(21) / 21, "valid")
    rows, along = [], []
    # From the edge of the brim, seen from below, over it, up the crown and to its top.
    profile = [(0.0410, -0.0345, 1.0), (0.0425, -0.0320, 1.0), (0.0310, -0.0215, 0.8), (0.0195, -0.0115, 0.5), (0.0085, -0.0025, 0.2), (0.0030, 0.0030, 0.0), (0.0015, 0.0050, 0.0),
               (0.0026, 0.0075, 0.0), (0.0030, 0.022, 0.1), (0.0018, 0.038, 0.35), (-0.0015, 0.053, 0.6), (-0.0065, 0.066, 0.7), (-0.0130, 0.076, 0.7), (-0.0200, 0.0830, 0.5)]
    under = [(0.0405, -0.0353, 1.0), (0.0295, -0.0238, 0.8), (0.0175, -0.0140, 0.5), (0.0050, -0.0060, 0.2), (0.000, 0.002, 0.0), (-0.0015, 0.030, 0.0)]
    whole = under[::-1] + profile
    # The picture starts at the edge of the brim, and its unit is 0.1 m.
    steps = np.cumsum([0.0] + [math.dist(a[:2], b[:2]) for a, b in zip(whole, whole[1:])])
    for (out, up, soft), far in zip(whole, (steps - steps[len(under)]) * 10.0):
        along.append(far)
        ring = []
        for t, r in zip(turns, band):
            wave = sum(w * math.sin(n * t + p + 22 * max(up, 0.0)) for n, p, w in waves) / 3
            # Folds in the soft crown.
            wave += 0.5 * max(up - 0.02, 0) / 0.06 * math.sin(11 * t + 3 * math.sin(2 * t) + 60 * up)
            z = seat_of_bob(t) + up + soft * 0.0050 * wave
            reach = r + out + soft * 0.0030 * wave
            ring.append([math.sin(t) * reach, middle[1] - math.cos(t) * reach, z])
        rows.append(ring)
    # The flat top: another piece of cloth, sewn on, that sinks a little.
    last = np.array(rows[-1])
    heart = last.mean(axis=0)
    for k, sink in [(0.985, 0.0022), (0.95, 0.0016), (0.90, 0.0032), (0.72, 0.0068), (0.45, 0.0080), (0.20, 0.0070), (0.02, 0.0068)]:
        along.append(along[len(whole) - 1] + (1 - k) * 0.7)
        ring = heart + (last - heart) * k
        ring[:, 2] += sink + 0.0040 * np.array([math.sin(2 * t + 0.7 + 3 * k) for t in turns]) * (1 - k) ** 0.5
        rows.append(ring)
    hat = make("bob", rows, along=along)
    # Never through the head.
    low, high = seat_of_bob(math.pi / 2), crown_top + 0.010
    for v in hat.data.vertices:
        flat = math.hypot(v.co.x / 0.075, (v.co.y - middle[1]) / 0.095)
        if v.co.z > low + 0.05 and flat < 1.0:
            v.co.z = max(v.co.z, low + (high - low) * math.sqrt(max(1 - flat ** 2.6, 0)))
    group = hat.vertex_groups.new(name="head")
    group.add(range(len(hat.data.vertices)), 1.0, "REPLACE")
    return hat


parts["bob"] = bob()
# No hair where the bob is, and none that comes through it.
hair = points(parts["hair"])
remove(parts["hair"], hair[:, 2] > np.array([seat_of_bob(math.atan2(p[0], middle[1] - p[1])) for p in hair]) + 0.012)
for v in parts["hair"].data.vertices:
    away = Vector((v.co.x, v.co.y - middle[1], 0))
    turn = math.atan2(away.x, -away.y) % math.tau
    if v.co.z > seat_of_bob(turn) - 0.03:
        most = around_head(v.co.z, turn) + 0.005
        if away.length > most:
            v.co.x, v.co.y = away.x * most / away.length, middle[1] + away.y * most / away.length

# --- What clothes hide goes -------------------------------------------------------------------------------------------------------

names = {g.index: g.name for g in human.vertex_groups if g.name in bones}


def mainly(thing):
    """The bone that moves each vertex most."""
    called = {g.index: g.name for g in thing.vertex_groups if g.name in bones}
    found = []
    for v in thing.data.vertices:
        best = max(((g.weight, called[g.group]) for g in v.groups if g.group in called), default=(0, ""))
        found.append(best[1])
    return np.array(found)


held = mainly(human)
here = points(human)
shirt = points(parts["shirt"])
collar = shirt[np.abs(shirt[:, 0]) < 0.09][:, 2].max()
hidden = np.isin(held, ["Root", "pelvis", "spine_01", "spine_02", "thigh_l", "thigh_r", "calf_l", "calf_r", "foot_l", "foot_r", "ball_l", "ball_r", ""])
hidden |= np.isin(held, ["spine_03", "clavicle_l", "clavicle_r"]) & ((np.abs(here[:, 0]) > 0.105) | (here[:, 2] < collar - 0.085))
sleeves = mainly(parts["shirt"])
for hand, side in ((1, "l"), (-1, "r")):
    # Along the arm: how far the sleeve covers it.
    a, b = np.array(bones["upperarm_" + side].head_local), np.array(bones["lowerarm_" + side].tail_local)
    way = (b - a) / np.linalg.norm(b - a)
    on_arm = (shirt[:, 0] * hand > abs(a[0])) & np.isin(sleeves, ["upperarm_" + side, "lowerarm_" + side])
    end = ((shirt[on_arm] - a) @ way).max() if on_arm.any() else 0.0
    arm = np.isin(held, ["upperarm_" + side, "lowerarm_" + side])
    hidden |= arm & ((here - a) @ way < end - 0.05)
remove(human, hidden)

# --- Into the seat ------------------------------------------------------------------------------------------------------------------

pose = rig.pose.bones


def update():
    bpy.context.view_layer.update()


def aim(name, way, roll=0.0):
    """Turns a bone until it points this way, with the least twist, then rolls it. Ahead is -y, up is z, the left hand is at +x."""
    update()
    m = pose[name].matrix.copy()
    way = Vector(way).normalized()
    turn = Quaternion(way, math.radians(roll)) @ (m.to_3x3() @ Vector((0, 1, 0))).normalized().rotation_difference(way)
    pose[name].matrix = Matrix.Translation(m.translation) @ turn.to_matrix().to_4x4() @ Matrix.Translation(-m.translation) @ m
    update()


def lean(name, degrees):
    """Leans back."""
    update()
    m = pose[name].matrix.copy()
    pose[name].matrix = Matrix.Translation(m.translation) @ Matrix.Rotation(math.radians(-degrees), 4, "X") @ Matrix.Translation(-m.translation) @ m
    update()


def curl(side, thumb, *fingers):
    """Bends the fingers, from the index to the little one: degrees at each of their three joints."""
    hand = 1 if side == "l" else -1
    for finger, bends in zip(("index", "middle", "ring", "pinky"), fingers):
        for i, bend in enumerate(bends, 1):
            update()
            b = pose[f"{finger}_0{i}_{side}"]
            m = b.matrix.copy()
            along = (m.to_3x3() @ Vector((0, 1, 0))).normalized()
            # Across the knuckles.
            across = (pose[f"index_01_{side}"].head - pose[f"pinky_01_{side}"].head).normalized()
            across = (across - along * across.dot(along)).normalized()
            b.matrix = Matrix.Translation(m.translation) @ Matrix.Rotation(math.radians(bend) * -hand, 4, across) @ Matrix.Translation(-m.translation) @ m
    for i, (bend, side_way) in enumerate(thumb, 1):
        update()
        b = pose[f"thumb_0{i}_{side}"]
        m = b.matrix.copy()
        knuckles = (pose[f"index_01_{side}"].head - pose[f"pinky_01_{side}"].head).normalized()
        fingers_way = (pose[f"middle_01_{side}"].head - pose[f"hand_{side}"].head).normalized()
        palm = knuckles.cross(fingers_way) * hand
        turn = Matrix.Rotation(math.radians(bend) * hand, 4, fingers_way) @ Matrix.Rotation(math.radians(side_way) * hand, 4, palm)
        b.matrix = Matrix.Translation(m.translation) @ turn @ Matrix.Translation(-m.translation) @ m
    update()


lean("pelvis", 46)
for name, back in (("spine_01", -9), ("spine_02", -9), ("spine_03", -5), ("neck_01", -10), ("head", -13)):
    lean(name, back)
for side, hand in (("l", 1), ("r", -1)):
    aim("thigh_" + side, (0.12 * hand, -0.93, 0.34))
    aim("calf_" + side, (-0.05 * hand, -0.90, -0.42))
    aim("foot_" + side, (0.02 * hand, -0.52, 0.55))
    aim("ball_" + side, (0.0, -0.42, 0.85))
    aim("upperarm_" + side, (0.16 * hand, -0.34, -0.90))
    aim("lowerarm_" + side, (-0.30 * hand, -0.94, 0.06))
    aim("hand_" + side, (-0.22 * hand, -0.97, 0.0))

# Cloth keeps its volume where the skeleton bends it: at the hips, the knees and the elbows.
for name in ("body", "shirt", "trousers", "shoes"):
    thing = parts[name]
    if name in ("shirt", "trousers"):
        m = thing.modifiers.new("fine", "SUBSURF")
        m.levels = m.render_levels = 2 if len(thing.data.vertices) < 600 else 1
        with bpy.context.temp_override(object=thing, active_object=thing, selected_objects=[thing]):
            bpy.ops.object.modifier_move_to_index(modifier="fine", index=0)
            bpy.ops.object.modifier_apply(modifier="fine")
    m = thing.modifiers.new("keeps", "CORRECTIVE_SMOOTH")
    m.iterations, m.factor, m.use_only_smooth = (14, 0.6, False) if name == "trousers" else (8, 0.5, False)
    if name == "shirt":
        # Not at the collar, which would melt.
        bent = thing.vertex_groups.new(name="bent")
        z = points(thing)[:, 2]
        for i in range(len(z)):
            bent.add([i], float(np.clip((collar - 0.10 - z[i]) / 0.06, 0, 1)), "REPLACE")
        m.vertex_group = "bent"
for name, thing in parts.items():
    if name == "bob" or not any(m.type == "ARMATURE" for m in thing.modifiers):
        m = thing.modifiers.new("Armature", "ARMATURE")
        m.object = rig


def freeze():
    """What is posed now becomes how everything is at rest."""
    update()
    seen = bpy.context.evaluated_depsgraph_get()
    for thing in parts.values():
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(seen), preserve_all_data_layers=True, depsgraph=seen)
        mesh.transform(thing.matrix_world)
        thing.modifiers.clear()
        thing.parent = None
        thing.matrix_world = Matrix.Identity(4)
        thing.data = mesh
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="POSE")
    bpy.ops.pose.armature_apply(selected=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    for thing in parts.values():
        thing.parent = rig
        m = thing.modifiers.new("Armature", "ARMATURE")
        m.object = rig


freeze()


def below(thing, cover, deep):
    """Pushes what comes through the clothes, or nearly does, back below them."""
    over = BVHTree.FromPolygons([v.co.copy() for v in cover.data.vertices], [tuple(p.vertices) for p in cover.data.polygons])
    for v in thing.data.vertices:
        hit, n, _, far = over.find_nearest(v.co, 0.03)
        if hit is not None and (v.co - hit).dot(n) > -deep and far < 0.012:
            v.co = hit - n * deep


below(human, parts["shirt"], 0.004)


def split(thing, chosen, name):
    """Makes a part of its own of these vertices, and of the faces between them."""
    other = thing.copy()
    other.data = thing.data.copy()
    scene.collection.objects.link(other)
    other.name = name
    faces = np.array([all(chosen[i] for i in p.vertices) for p in thing.data.polygons])
    for part, keeps in ((other, faces), (thing, ~faces)):
        import bmesh
        mesh = bmesh.new()
        mesh.from_mesh(part.data)
        mesh.faces.ensure_lookup_table()
        bmesh.ops.delete(mesh, geom=[mesh.faces[i] for i in np.flatnonzero(~keeps)], context="FACES")
        mesh.to_mesh(part.data)
        mesh.free()
    return other


# Whoever looks through these eyes does not see this head.
parts["face"] = split(human, np.isin(mainly(human), ["head", "neck_01"]), "face")

# --- Harness: four straps that lie on the shirt and meet at a round buckle ----------------------------------------------------------

near = bpy.context.evaluated_depsgraph_get()
shirt_mesh, trousers_mesh = parts["shirt"].data, parts["trousers"].data
verts = [v.co.copy() for v in shirt_mesh.vertices] + [v.co.copy() for v in trousers_mesh.vertices]
faces = [tuple(p.vertices) for p in shirt_mesh.polygons] + [tuple(i + len(shirt_mesh.vertices) for i in p.vertices) for p in trousers_mesh.polygons]
clothes = BVHTree.FromPolygons(verts, faces)
# The bones' own places once seated.
at = {b.name: np.array(b.head_local) for b in rig.data.bones}
chest, hips = at["spine_03"], at["pelvis"]
torso = (at["neck_01"] - at["pelvis"]) / np.linalg.norm(at["neck_01"] - at["pelvis"])
ahead = np.cross([1.0, 0, 0], torso)
ahead = ahead if ahead[1] < 0 else -ahead


def lay(aside, up, over=0.0, lift=0.004):
    """On the clothes, so far to the left of the middle and so far up from the hips along the back. `over`: seen from how far above, degrees:
    more than 90 is behind the shoulder."""
    way = ahead * math.cos(math.radians(over)) + torso * math.sin(math.radians(over))
    start = hips + torso * up + np.array([aside, 0, 0]) + way * 0.5
    hit = clothes.ray_cast(Vector(start), Vector(-way))
    if hit[0] is None:
        hit = clothes.find_nearest(Vector(start - way * 0.4))
    n = np.array(hit[1]) * (1 if np.dot(hit[1], way) > 0 else -1)
    return np.array(hit[0]) + n * lift, n


def around_hips(turn, up, lift=0.004):
    """On the clothes, so many degrees to the left of the front, and so far up from the hips: seen from there, or thighs would be in the way."""
    way = ahead * math.cos(math.radians(turn)) + np.array([1.0, 0, 0]) * math.sin(math.radians(turn))
    middle = hips + torso * up
    hit = clothes.ray_cast(Vector(middle + way * (0.02 + 0.5 * abs(math.sin(math.radians(turn))))), Vector(-way)) if abs(turn) > 60 else clothes.ray_cast(Vector(middle), Vector(way))
    if hit[0] is None:
        hit = clothes.find_nearest(Vector(middle + way * 0.15))
    n = np.array(hit[1]) * (1 if np.dot(hit[1], way) > 0 else -1)
    return np.array(hit[0]) + n * lift, n


def strap(name, way, wide=0.022, lay=lay):
    fine = []
    for i in range(len(way) - 1):
        for t in np.linspace(0, 1, 12, endpoint=False):
            fine.append(np.array(way[i]) * (1 - t) + np.array(way[i + 1]) * t)
    fine.append(np.array(way[-1]))
    line = [lay(*p) for p in fine]
    ps, ns = np.array([p for p, _ in line]), np.array([n for _, n in line])
    # Tight: over the folds instead of into them.
    for _ in range(10):
        ps[1:-1] = np.where((((ps[:-2] + ps[2:]) / 2 - ps[1:-1]) * ns[1:-1]).sum(axis=1)[:, None] > -0.0004, (ps[:-2] + ps[2:]) / 2, ps[1:-1])
        ns[1:-1] = (ns[:-2] + ns[1:-1] + ns[2:]) / 3
    rows = []
    for i, p in enumerate(ps):
        along = ps[min(i + 1, len(ps) - 1)] - ps[max(i - 1, 0)]
        along /= np.linalg.norm(along)
        n = ns[i] - along * ns[i].dot(along)
        n /= np.linalg.norm(n)
        across = np.cross(along, n)
        rows.append([p + across * x * wide + n * h for x, h in [(-1, -0.0010), (-1, 0.0006), (-0.93, 0.0012), (0.93, 0.0012), (1, 0.0006), (1, -0.0010)]])
    return make(name, rows)


length = np.linalg.norm(at["neck_01"] - at["pelvis"])
buckle_up = 0.36 * length
straps = [strap("webbing", [(s * 0.088, length * 0.84, 150), (s * 0.090, length * 0.84, 95), (s * 0.090, length * 0.84, 40), (s * 0.086, length * 0.80, 0), (s * 0.070, length * 0.62, 0), (s * 0.022, buckle_up + 0.022, 0)]) for s in (-1, 1)]
straps += [strap("webbing", [(s * 112, -0.02), (s * 88, 0.045), (s * 55, 0.105), (s * 14, buckle_up - 0.004)], lay=around_hips) for s in (-1, 1)]
straps.append(strap("webbing", [(0.0, 0.015), (0.0, buckle_up - 0.02)], 0.019))


def spun(name, profile, middle_at, axis, sides=36):
    axis = np.array(axis) / np.linalg.norm(axis)
    a = np.cross(axis, [1.0, 0, 0])
    a /= np.linalg.norm(a)
    b = np.cross(axis, a)
    return make(name, [[middle_at + (a * math.cos(t) + b * math.sin(t)) * r + axis * h for t in np.linspace(0, math.tau, sides, endpoint=False)] for r, h in profile])


place, facing = lay(0.0, buckle_up, 0, 0.006)
straps.append(spun("steel", [(0.030, -0.004), (0.0325, 0.0), (0.0325, 0.006), (0.030, 0.009), (0.024, 0.0095), (0.0235, 0.012), (0.021, 0.0135), (0.004, 0.0140), (0.0005, 0.0140)], place, facing))
# Adjusters on the shoulder straps.
for s in (-1, 1):
    p, n = lay(s * 0.082, length * 0.755, 0, 0.0062)
    q, _ = lay(s * 0.077, length * 0.70, 0, 0.0062)
    along = (q - p) / np.linalg.norm(q - p)
    across = np.cross(along, n)
    # A frame of bent wire with a bar across it, around which the webbing goes.
    corners = [(sx * (0.0205 + 0.004 * math.cos(t)), sy * (0.0055 + 0.004 * math.sin(t))) for sx, sy, ts in
               [(1, 1, (0, 45, 90)), (-1, 1, (90, 45, 0)), (-1, -1, (0, 45, 90)), (1, -1, (90, 45, 0))] for t in np.radians(ts)]
    loop = [p + across * x + along * y + n * 0.001 for x, y in [*corners, corners[0], corners[1]]]
    bar = [p + across * x + n * 0.0022 for x in np.linspace(-0.022, 0.022, 5)]
    for path, r in ((loop, 0.0019), (bar, 0.0016)):
        rows = []
        for i, c in enumerate(path):
            way = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
            way /= np.linalg.norm(way)
            side = np.cross(way, n)
            rows.append([c + (side * math.cos(t) + n * math.sin(t)) * r for t in np.linspace(0, math.tau, 8, endpoint=False)])
        straps.append(make("steel", rows))
for thing in straps:
    # They move with the shirt below them.
    m = thing.modifiers.new("follow", "DATA_TRANSFER")
    m.object = parts["shirt"]
    m.use_vert_data, m.data_types_verts, m.vert_mapping = True, {"VGROUP_WEIGHTS"}, "POLYINTERP_NEAREST"
    m.layers_vgroup_select_src, m.layers_vgroup_select_dst = "ALL", "NAME"
    with bpy.context.temp_override(object=thing, active_object=thing, selected_objects=[thing]):
        bpy.ops.object.datalayout_transfer(modifier="follow")
        bpy.ops.object.modifier_apply(modifier="follow")
    # The belt stays on the hips when the thighs move.
    hip = thing.vertex_groups.get("pelvis") or thing.vertex_groups.new(name="pelvis")
    for group in [g for g in thing.vertex_groups if g.name.startswith(("thigh", "calf"))]:
        for v in thing.data.vertices:
            for held in [g.weight for g in v.groups if g.group == group.index]:
                hip.add([v.index], held, "ADD")
        group.remove(range(len(thing.data.vertices)))
    parts[thing.name] = thing
    thing.parent = rig
    m = thing.modifiers.new("Armature", "ARMATURE")
    m.object = rig

# --- Hands: how they hold the stick, a lever, or lie on the knee, as actions of a frame -------------------------------------------------

def clear():
    for b in pose:
        b.matrix_basis = Matrix.Identity(4)
    update()


rig.animation_data_create()
GRIPS = {
    "lies": dict(thumb=[(0, 6), (4, 4), (6, 0)], fingers=[(8, 12, 8), (10, 14, 10), (12, 16, 10), (14, 18, 12)]),
    "holds": dict(thumb=[(34, -14), (12, 26), (10, 34)], fingers=[(52, 72, 38), (60, 80, 42), (64, 82, 44), (66, 80, 44)]),
}
for name, grip in GRIPS.items():
    clear()
    for side in ("l", "r"):
        curl(side, grip["thumb"], *grip["fingers"])
    action = bpy.data.actions.new(name)
    rig.animation_data.action = action
    for b in pose:
        if any(f in b.name for f in ("index", "middle", "ring", "pinky", "thumb")):
            b.rotation_mode = "QUATERNION"
            b.keyframe_insert("rotation_quaternion", frame=1)
    track = rig.animation_data.nla_tracks.new()
    track.name = name
    track.strips.new(name, 1, action)
    rig.animation_data.action = None
clear()

# --- Materials: only names and pictures, the game has shaders of its own ------------------------------------------------------------------

def picture_of(material, plug):
    """The picture that ends in this input of a material."""
    if not material or not material.node_tree:
        return None
    for node in material.node_tree.nodes:
        if node.type == "BSDF_PRINCIPLED" and node.inputs.get(plug) and node.inputs[plug].links:
            todo = [node.inputs[plug].links[0].from_node]
            while todo:
                n = todo.pop()
                if n.type == "TEX_IMAGE" and n.image:
                    return n.image
                todo += [l.from_node for i in n.inputs for l in i.links]
    return None


def array(image):
    a = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(a)
    return a.reshape(image.size[1], image.size[0], 4)


def shrunk(a, size):
    while a.shape[0] >= 2 * size:
        a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
    return a


def without_seams(a, things):
    """Where the picture has no skin, the colour of the skin nearby: else dark lines show along the edges of its pieces."""
    size = a.shape[0]
    skin = np.zeros((size, size), bool)
    for thing in things:
        uv = thing.data.uv_layers.active.data
        for p in thing.data.polygons:
            corners = np.array([uv[i].uv for i in p.loop_indices]) * size - 0.5
            for k in range(1, len(corners) - 1):
                t = corners[[0, k, k + 1]]
                (x0, y0), (x1, y1) = np.floor(t.min(axis=0)).astype(int), np.ceil(t.max(axis=0)).astype(int)
                xs, ys = np.meshgrid(np.arange(max(x0, 0), min(x1 + 1, size)), np.arange(max(y0, 0), min(y1 + 1, size)))
                sides = [(t[j - 2][0] - t[j][0]) * (ys - t[j][1]) - (t[j - 2][1] - t[j][1]) * (xs - t[j][0]) for j in range(3)]
                within = np.all([s >= 0 for s in sides], axis=0) | np.all([s <= 0 for s in sides], axis=0)
                skin[ys[within], xs[within]] = True
    around = ((0, 1), (0, -1), (1, 0), (-1, 0))
    # The outermost points already have some of what is beside them.
    for _ in range(4):
        skin &= np.all([np.roll(skin, w, (0, 1)) for w in around], axis=0)
    a = a.copy()
    for _ in range(28):
        count = sum(np.roll(skin, w, (0, 1)).astype(np.float32) for w in around)
        near = sum(np.roll(a * skin[..., None], w, (0, 1)) for w in around)
        new = ~skin & (count > 0)
        a[new] = near[new] / count[new][:, None]
        skin |= new
    return a


def keep(name, a, kind="PNG"):
    image = bpy.data.images.new(name, a.shape[1], a.shape[0], alpha=True)
    image.pixels.foreach_set(np.ascontiguousarray(a, np.float32).ravel())
    path = TARGET.with_name(f"{TARGET.stem}_{name}." + ("jpg" if kind == "JPEG" else "png"))
    image.filepath_raw, image.file_format = str(path), kind
    if kind == "JPEG":
        scene.render.image_settings.quality = 92
    image.save()
    return path


SIZES = {"body": 2048, "eyes": 256, "brows": 256, "hair": 1024, "shirt": 1024, "trousers": 1024, "shoes": 512}
colours = {"shirt": who["shirt_colour"], "trousers": who["trousers_colour"], "hair": who["hair_colour"]}
for name, size in SIZES.items():
    material = parts[name].data.materials[0] if parts[name].data.materials else None
    image = picture_of(material, "Base Color")
    if image:
        a = shrunk(array(image), size)
        if name == "body":
            a = without_seams(a, [parts["body"], parts["face"]])
        if name in colours:
            # Cloth of another colour: its folds and seams stay.
            grey = a[..., :3] @ np.array([0.3, 0.6, 0.1], np.float32)
            solid = a[..., 3] > 0.5
            usual = np.median(grey[solid]) if solid.any() else 0.5
            a = np.dstack([np.clip(grey / max(usual, 0.05), 0, 1.9)[..., None] ** 0.9 * np.array(colours[name], np.float32), a[..., 3]])
            a[..., :3] = np.clip(a[..., :3], 0, 1)
        keep(name, a, "PNG" if name in ("brows", "hair", "eyes") else "JPEG")
    bumps = picture_of(material, "Normal")
    if bumps and name in ("shirt", "trousers", "shoes"):
        keep(name + "_bumps", shrunk(array(bumps), size), "JPEG")

looks = {}
for name, thing in parts.items():
    called = "webbing" if name.startswith("webbing") else "steel" if name.startswith("steel") else name
    thing.data.materials.clear()
    if called not in looks:
        looks[called] = bpy.data.materials.new("look " + called)
        looks[called].name = called
    thing.data.materials.append(looks[called])
    for poly in thing.data.polygons:
        poly.material_index = 0
    for group in [g for g in thing.vertex_groups if g.name not in rig.data.bones]:
        thing.vertex_groups.remove(group)
    for extra in [a for a in thing.data.color_attributes]:
        thing.data.color_attributes.remove(extra)

# --- One file ----------------------------------------------------------------------------------------------------------------------------------

print("saved", TARGET, {name: len(thing.data.polygons) for name, thing in parts.items()})
bpy.ops.object.select_all(action="DESELECT")
for thing in [rig, *parts.values()]:
    thing.select_set(True)
bpy.context.view_layer.objects.active = rig
bpy.ops.export_scene.gltf(filepath=str(TARGET), use_selection=True, export_format="GLB", export_yup=True, export_skins=True, export_animations=True,
                          export_animation_mode="NLA_TRACKS", export_materials="EXPORT", export_image_format="NONE", export_morph=False, export_def_bones=False, export_tangents=False)
