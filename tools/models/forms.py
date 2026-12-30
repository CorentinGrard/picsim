"""Shapes from which models are made in Blender.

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


# --- File --------------------------------------------------------------------------------------------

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
