"""Shapes from which models are made in Blender, and the light on them.

Points are given as in the game: x to the right, y up, z to the rear, in metres from the leading edge of the wing at its
root. Each piece belongs to a node of the finished model, `STILL` unless it moves.
"""
import json
import math

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

STILL = "still"
pieces = []
pivots = {}
_materials = {}
colours = {}


def there(p):
    """From the game to Blender, where z points up."""
    return Vector((float(p[0]), -float(p[2]), float(p[1])))


# --- Lines ---------------------------------------------------------------------------------------------------

def smooth(points, count):
    """A curve through all `points`, cut into equal steps."""
    p = np.asarray(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    fine = []
    for i in range(1, len(p) - 2):
        for t in np.linspace(0, 1, 24, endpoint=False):
            fine.append(0.5 * (2 * p[i] + (p[i + 1] - p[i - 1]) * t + (2 * p[i - 1] - 5 * p[i] + 4 * p[i + 1] - p[i + 2]) * t ** 2
                               + (3 * p[i] - p[i - 1] - 3 * p[i + 1] + p[i + 2]) * t ** 3))
    fine.append(p[-2])
    return even(fine, count)


def even(points, count):
    p = np.asarray(points, float)
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    at = np.linspace(0, along[-1], count)
    return np.stack([np.interp(at, along, p[:, k]) for k in range(p.shape[1])], axis=1)


def step(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# --- Pieces --------------------------------------------------------------------------------------------------

def material(name):
    if name not in _materials:
        found = bpy.data.materials.new(name)
        found.use_nodes = True
        found.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*colours[name], 1)
        _materials[name] = found
    return _materials[name]


def _take(mesh, name, look, node, bevel=0.0, thick=0.0, rounder=0, sharp=40, side=0.0):
    """Turns a mesh into a finished piece."""
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(thing)
    if thick:
        change = thing.modifiers.new("thick", "SOLIDIFY")
        change.thickness = thick
        change.offset = side
        change.use_even_offset = False
    if rounder:
        change = thing.modifiers.new("rounder", "SUBSURF")
        change.levels = change.render_levels = rounder
    if bevel:
        change = thing.modifiers.new("bevel", "BEVEL")
        change.width = bevel
        change.segments = 3
        change.limit_method = "ANGLE"
        change.angle_limit = math.radians(38)
    if thing.modifiers:
        done = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        thing.modifiers.clear()
        thing.data = done
        done.name = name
    thing.data.materials.clear()
    thing.data.materials.append(material(look))
    for face in thing.data.polygons:
        face.material_index = 0
    thing.data.shade_smooth()
    thing.data.set_sharp_from_angle(angle=math.radians(sharp))
    thing["node"] = node
    pieces.append(thing)
    return thing


def _mesh(name, points, faces, closed):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([there(p) for p in points], [], faces)
    mesh.validate()
    if closed:
        work = bmesh.new()
        work.from_mesh(mesh)
        bmesh.ops.remove_doubles(work, verts=work.verts, dist=1e-6)
        bmesh.ops.recalc_face_normals(work, faces=work.faces)
        work.to_mesh(mesh)
        work.free()
    return mesh


def sheet(name, rows, look, node=STILL, thick=0.0, around=False, ends=False, flip=False, **more):
    """A surface through rows of points. `around`: each row is a ring; `ends` closes the first and the last."""
    rows = np.asarray(rows, float)
    n = rows.shape[1]
    points = rows.reshape(-1, 3)
    faces = []
    for i in range(len(rows) - 1):
        for k in range(n if around else n - 1):
            a, b = i * n + k, i * n + (k + 1) % n
            face = (a, b, b + n, a + n)
            faces.append(face[::-1] if flip else face)
    if ends:
        faces += [tuple(range(n)), tuple(range(len(points) - n, len(points)))]
    return _take(_mesh(name, points, faces, around and ends), name, look, node, thick=thick, **more)


def solid(name, points, faces, look, node=STILL, **more):
    return _take(_mesh(name, points, faces, True), name, look, node, **more)


def box(name, size, at, look, node=STILL, turned=(0, 0, 0), bevel=0.003, **more):
    """`turned`: degrees around x, y and z, as Godot does it."""
    turn = turning(turned)
    corners = [np.array([x, y, z]) * np.asarray(size) / 2 for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return solid(name, [np.asarray(at) + turn @ c for c in corners], faces, look, node, bevel=bevel, **more)


def turning(degrees):
    x, y, z = np.radians(degrees)
    rx = np.array([[1, 0, 0], [0, math.cos(x), -math.sin(x)], [0, math.sin(x), math.cos(x)]])
    ry = np.array([[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]])
    rz = np.array([[math.cos(z), -math.sin(z), 0], [math.sin(z), math.cos(z), 0], [0, 0, 1]])
    return ry @ rx @ rz


def frames(path):
    """Two directions across a path at each of its points, that turn as little as possible."""
    p = np.asarray(path, float)
    along = np.gradient(p, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    first = np.cross(along[0], [0, 1, 0] if abs(along[0][1]) < 0.9 else [0, 0, 1])
    out = []
    for t in along:
        first = first - t * first.dot(t)
        first /= np.linalg.norm(first)
        out.append((first.copy(), np.cross(t, first)))
    return out


def tube(name, path, radius, look, node=STILL, sides=16, flat=1.0, count=0, dents=None, domes=False, **more):
    """Along a path. `radius` may differ at each point; `flat` squeezes it; `dents(s, angle)` pushes the skin out, metres;
    `domes` makes its ends round."""
    if count:
        old = len(path)
        path = smooth(path, count)
        if np.ndim(radius):
            radius = np.interp(np.linspace(0, 1, count), np.linspace(0, 1, old), radius)
    path = np.asarray(path, float)
    radius = np.broadcast_to(radius, len(path))
    rows = []
    for i, (a, b) in enumerate(frames(path)):
        ring = []
        for k in range(sides):
            angle = math.tau * k / sides
            r = radius[i] + (dents(i / (len(path) - 1), angle) if dents else 0.0)
            ring.append(path[i] + r * (a * math.cos(angle) + b * flat * math.sin(angle)))
        rows.append(ring)
    if domes:
        first, last = np.array(rows[0]), np.array(rows[-1])
        for ring, at, way, r in [(first, path[0], path[0] - path[1], radius[0]), (last, path[-1], path[-1] - path[-2], radius[-1])]:
            way = way / np.linalg.norm(way)
            caps = [at + (ring - at) * math.cos(a) + way * r * math.sin(a) for a in np.linspace(0, math.pi / 2 * 0.94, 7)[1:]]
            rows = [*caps[::-1], *rows] if ring is first else [*rows, *caps]
    return sheet(name, rows, look, node, around=True, ends=True, **more)


def turned(name, profile, at, axis, look, node=STILL, sides=32, ends=True, **more):
    """A body made on a lathe: `profile` holds distances from the axis and along it. `ends` closes it."""
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    a = np.cross(axis, [0, 1, 0] if abs(axis[1]) < 0.9 else [1, 0, 0])
    a /= np.linalg.norm(a)
    b = np.cross(axis, a)
    rows = [[np.asarray(at) + axis * h + max(r, 1e-5) * (a * math.cos(math.tau * k / sides) + b * math.sin(math.tau * k / sides))
             for k in range(sides)] for r, h in profile]
    return sheet(name, rows, look, node, around=True, ends=ends, **more)


def board(name, outline, holes, thick, place, look, node=STILL, bevel=0.0008):
    """A flat plate with round (x, y, radius) or square (x, y, width, height, corner) holes. `place` turns its x and y into points."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions = "2D"
    curve.fill_mode = "BOTH"
    curve.extrude = thick / 2 - bevel
    curve.bevel_depth = bevel
    curve.bevel_resolution = 2
    rings = [outline]
    for hole in holes:
        if len(hole) == 3:
            x, y, r = hole
            rings.append([(x + r * math.cos(a), y + r * math.sin(a)) for a in np.linspace(0, math.tau, 72, endpoint=False)])
        else:
            rings.append(rounded(*hole))
    for ring in rings:
        line = curve.splines.new("POLY")
        line.points.add(len(ring) - 1)
        line.use_cyclic_u = True
        for point, (x, y) in zip(line.points, ring):
            point.co = (x, y, 0, 1)
    thing = bpy.data.objects.new(name, curve)
    bpy.context.collection.objects.link(thing)
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(thing)
    for point in mesh.vertices:
        point.co = there(place(point.co.x, point.co.y, point.co.z))
    work = bmesh.new()
    work.from_mesh(mesh)
    bmesh.ops.remove_doubles(work, verts=work.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(work, faces=work.faces)
    work.to_mesh(mesh)
    work.free()
    return _take(mesh, name, look, node, sharp=50)


def rounded(x, y, wide, tall, corner, steps=8):
    ring = []
    for i, (sx, sy) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        for a in np.linspace(i * math.pi / 2, (i + 1) * math.pi / 2, steps):
            ring.append((x + sx * (wide / 2 - corner) + corner * math.cos(a), y + sy * (tall / 2 - corner) + corner * math.sin(a)))
    return ring


def grown(name, parts, look, node=STILL, fine=0.0022, faces=3500):
    """Melts tubes and balls into one skin. `parts`: paths with their radii, then how flat they are."""
    first = len(pieces)
    for path, radius, flat in parts:
        tube("part", path, radius, look, node, count=26, sides=16, flat=flat, domes=True)
    made = pieces[first:]
    del pieces[first:]
    work = bmesh.new()
    for thing in made:
        # Round ends, so that nothing is cut off.
        work.from_mesh(thing.data)
        bpy.data.objects.remove(thing)
    mesh = bpy.data.meshes.new(name)
    work.to_mesh(mesh)
    work.free()
    thing = _hidden(mesh)
    melt = thing.modifiers.new("melt", "REMESH")
    melt.mode = "VOXEL"
    melt.voxel_size = fine
    soft = thing.modifiers.new("soft", "SMOOTH")
    soft.factor, soft.iterations = 0.6, 7
    less = thing.modifiers.new("less", "DECIMATE")
    done = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    less.ratio = min(1.0, faces / max(len(done.polygons) * 2, 1))
    done = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(thing)
    return _take(done, name, look, node, sharp=80)


def letters(text, font, tall, place, look, node=STILL, lean=0.0, spaced=1.0):
    """Words painted on something curved. `place` turns a distance along the line and a height above it into a point."""
    curve = bpy.data.curves.new(text, "FONT")
    curve.body, curve.font = text, bpy.data.fonts.load(font)
    curve.shear, curve.space_character, curve.resolution_u = lean, spaced, 6
    thing = bpy.data.objects.new(text, curve)
    bpy.context.collection.objects.link(thing)
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(thing)
    work = bmesh.new()
    work.from_mesh(mesh)
    bmesh.ops.triangulate(work, faces=work.faces)
    xs, ys = [v.co.x for v in work.verts], [v.co.y for v in work.verts]
    # Capital letters are as tall as asked. Cut into narrow strips, so that they follow the curve.
    size = tall / (max(ys) - min(ys))
    for axis, values in [(0, xs), (1, ys)]:
        for at in np.arange(min(values), max(values), 0.02 / size)[1:]:
            normal = Vector((1.0 - axis, float(axis), 0.0))
            bmesh.ops.bisect_plane(work, geom=[*work.verts, *work.edges, *work.faces], plane_co=normal * float(at), plane_no=normal)
    low, first = min(ys), min(xs)
    for v in work.verts:
        v.co = there(place((v.co.x - first) * size, (v.co.y - low) * size))
    work.to_mesh(mesh)
    work.free()
    return _take(mesh, text, look, node, sharp=80)


# --- Cutting -------------------------------------------------------------------------------------------------

def body(rows):
    """A closed body to cut from, as a hidden object."""
    rows = np.asarray(rows, float)
    n = rows.shape[1]
    faces = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k) for i in range(len(rows) - 1) for k in range(n)]
    faces += [tuple(range(n)), tuple(range(len(rows) * n - n, len(rows) * n))]
    return _hidden(_mesh("body", rows.reshape(-1, 3), faces, True))


def prism(outline, half=1.0):
    """What is inside `outline`, given as (aft, up), from one side to the other."""
    points = [(x, up, aft) for x in (-half, half) for aft, up in outline]
    n = len(outline)
    faces = [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)] + [tuple(range(n)), tuple(range(n, 2 * n))]
    return _hidden(_mesh("prism", points, faces, True))


def _hidden(mesh):
    thing = bpy.data.objects.new("tool", mesh)
    bpy.context.collection.objects.link(thing)
    return thing


def cut(start, tools, name, look, keep, node=STILL, **more):
    """`start` after each (operation, tool). Only faces whose middle `keep` accepts, given as in the game, are kept."""
    thing = _hidden(start.data.copy())
    for operation, tool in tools:
        change = thing.modifiers.new("cut", "BOOLEAN")
        change.operation = operation
        change.object = tool
        change.solver = "EXACT"
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(thing)
    work = bmesh.new()
    work.from_mesh(mesh)
    gone = []
    for face in work.faces:
        c = face.calc_center_median()
        if not keep((c.x, c.z, -c.y)):
            gone.append(face)
    bmesh.ops.delete(work, geom=gone, context="FACES")
    bmesh.ops.dissolve_degenerate(work, edges=work.edges, dist=1e-5)
    work.to_mesh(mesh)
    work.free()
    return _take(mesh, name, look, node, **more)


# --- Light and file --------------------------------------------------------------------------------------------

def join():
    """One object for each node, with its pivot in place."""
    nodes = {}
    for thing in pieces:
        nodes.setdefault(thing["node"], []).append(thing)
    joined = {}
    for name, things in nodes.items():
        with bpy.context.temp_override(active_object=things[0], selected_editable_objects=things, selected_objects=things):
            if len(things) > 1:
                bpy.ops.object.join()
        thing = things[0]
        thing.name = thing.data.name = name
        at = there(pivots.get(name, (0, 0, 0)))
        thing.data.transform(Matrix.Translation(-at))
        thing.location = at
        joined[name] = thing
    for tool in [t for t in bpy.data.objects if t.name.startswith("tool")]:
        bpy.data.objects.remove(tool)
    pieces.clear()
    return joined


def light(things, size, samples, file, fleeting=(), instead={}):
    """Works out how much light of the sky reaches each place, from all sides and off the other surfaces, as a picture.
    `fleeting` things move away: they get light, but leave no shade on the others. Of two that are never there together, `instead`
    tells the second for the first, which is lit without it."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.max_bounces = scene.cycles.diffuse_bounces = 4
    scene.cycles.use_denoising = False
    world = scene.world or bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    nodes.clear()
    # As bright as 1 above the horizon; the ground sends back a quarter of it.
    place = nodes.new("ShaderNodeTexCoord")
    part = nodes.new("ShaderNodeSeparateXYZ")
    span = nodes.new("ShaderNodeMapRange")
    span.inputs["From Min"].default_value, span.inputs["From Max"].default_value = -0.05, 0.05
    span.inputs["To Min"].default_value, span.inputs["To Max"].default_value = 0.25, 1.0
    back, out = nodes.new("ShaderNodeBackground"), nodes.new("ShaderNodeOutputWorld")
    links.new(place.outputs["Generated"], part.inputs[0])
    links.new(part.outputs["Z"], span.inputs["Value"])
    links.new(span.outputs[0], back.inputs["Strength"])
    links.new(back.outputs[0], out.inputs[0])
    picture = bpy.data.images.new("light", size, size, float_buffer=True)
    picture.colorspace_settings.name = "Non-Color"
    for thing in bpy.data.objects:
        thing.select_set(thing in things)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(76), island_margin=3.0 / size, area_weight=0.0, margin_method="FRACTION")
    bpy.ops.object.mode_set(mode="OBJECT")
    for look in {slot.material for thing in things for slot in thing.material_slots}:
        tree = look.node_tree
        spot = tree.nodes.new("ShaderNodeTexImage")
        spot.image = picture
        tree.nodes.active = spot
    others = [*fleeting, *instead]
    for turn, (chosen, away) in enumerate([([t for t in things if t not in others], others), (list(fleeting), list(instead)),
                                           (list(instead), [*fleeting, *instead.values()])]):
        if not chosen:
            continue
        for thing in things:
            thing.select_set(thing in chosen)
            thing.hide_render = thing in away
        bpy.context.view_layer.objects.active = chosen[0]
        bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, margin=6, use_clear=turn == 0)
    found = np.empty(size * size * 4, np.float32)
    picture.pixels.foreach_get(found)
    grey = found.reshape(size, size, 4)[:, :, :3].mean(axis=2)
    # Less noise, without blurring edges.
    for _ in range(2):
        near = np.stack([np.roll(grey, (dy, dx), (0, 1)) for dy in (-1, 0, 1) for dx in (-1, 0, 1)])
        weight = np.exp(-((near - grey) / 0.06) ** 2)
        grey = (near * weight).sum(axis=0) / weight.sum(axis=0)
    # Square roots keep the dark places finer.
    grey = np.sqrt(np.clip(grey, 0, 1))
    done = bpy.data.images.new("done", size, size)
    done.colorspace_settings.name = "Non-Color"
    done.pixels.foreach_set(np.repeat(grey[:, :, None], 4, axis=2).astype(np.float32).ravel() * np.tile(np.array([1, 1, 1, 0], np.float32), size * size) + np.tile(np.array([0, 0, 0, 1], np.float32), size * size))
    done.file_format = "PNG"
    done.filepath_raw = file
    done.save()
    for look in _materials.values():
        for spot in [n for n in look.node_tree.nodes if n.type == "TEX_IMAGE"]:
            look.node_tree.nodes.remove(spot)


def mark(name, place):
    """A point with directions, for what the game puts there. `place`: 4 × 4, as in the game."""
    thing = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(thing)
    turn = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    thing.matrix_world = turn @ Matrix(place.tolist()) @ turn.inverted()


def save(file):
    bpy.ops.export_scene.gltf(filepath=file, export_format="GLB", export_yup=True, export_apply=False, export_materials="EXPORT",
                              export_animations=False, export_skins=False, export_morph=False, export_extras=False)
    count = sum(len(t.data.loop_triangles) or len(t.data.polygons) for t in bpy.data.objects if t.type == "MESH")
    print(f"saved {file}: {count} faces")


class Hull:
    """The hull that the simulation flies."""

    def __init__(self, file):
        self.data = json.load(open(file))
        rings = np.array(self.data["rings"])
        self.first, self.last = rings[0, 0], rings[-1, 0]
        self._at, self._rings = rings[:, 0], rings
        self.eye = np.array(self.data["eye"])
        self.boxy = self.data["boxy"]

    def ring(self, aft):
        """Top, bottom and half width."""
        return tuple(np.interp(aft, self._at, self._rings[:, k]) for k in (1, 2, 3))

    def power(self, aft):
        return 2.15 + 4.5 * self.boxy * float(step(0.0, 0.9, aft - self.first))

    def middle(self, aft):
        top, bottom, _ = self.ring(aft)
        return (top + bottom) / 2

    def point(self, aft, angle, inside=0.0):
        """Around the hull: 0 is to the right, a quarter turn is up."""
        top, bottom, wide = self.ring(aft)
        c, s, p = math.cos(angle), math.sin(angle), 2 / self.power(aft)
        return np.array([math.copysign(abs(c) ** p, c) * max(wide - inside, 0.001),
                         (top + bottom) / 2 + math.copysign(abs(s) ** p, s) * max((top - bottom) / 2 - inside, 0.001), aft])

    def angle(self, aft, up):
        """Where the right side is this high."""
        top, bottom, _ = self.ring(aft)
        high = np.clip((up - (top + bottom) / 2) / max((top - bottom) / 2, 1e-4), -1, 1)
        return math.asin(math.copysign(abs(high) ** (self.power(aft) / 2), high))

    def half(self, aft, up, inside=0.0):
        return self.point(aft, self.angle(aft, up), inside)[0]

    def outwards(self, aft, angle):
        a = self.point(aft, angle + 0.01) - self.point(aft, angle - 0.01)
        b = self.point(aft + 0.005, angle) - self.point(aft - 0.005, angle)
        n = np.cross(a, b)
        n /= np.linalg.norm(n)
        away = self.point(aft, angle) - np.array([0, self.middle(aft), aft])
        return n if n.dot(away) > 0 else -n

    def off(self, p):
        """How far a point is inside the skin, roughly, metres."""
        x, y, aft = p
        top, bottom, wide = self.ring(aft)
        q = self.power(aft)
        far = (abs(x / max(wide, 1e-3)) ** q + abs((y - (top + bottom) / 2) / max((top - bottom) / 2, 1e-3)) ** q) ** (1 / q)
        return (1 - far) * min(wide, (top - bottom) / 2)
