"""Shapes the champions' heads for the close camera. See README.md beside this file.

Blender's own base heads are warped until their features lie where a portrait has them. Lengths are millimetres from
the middle between the eyes, which are 62 apart: X ahead, Y up, Z to the champion's right.
"""
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
BUNDLE = os.path.join(HERE, '..', '..', 'build', 'blender', 'base', 'human_base_meshes_bundle.blend')
SOURCES = {
    'f': ('GEO-body_female_realistic', 'GEO-body_female_realistic.eye.L', 'GEO-body_female_realistic.eye.R'),
    'm': ('GEO-head_animation_realistic', 'GEO-head_animation_realistic.sclera.L', 'GEO-head_animation_realistic.sclera.R'),
}

# Where the features are on the base heads, as (up, side).
ON_BASE = {
    'f': dict(inner=(-1.5, 19), outer=(0.5, 44), top=(5.6, 32), low=(-5.2, 32), fold=(9.5, 32), brow_in=(16, 12), brow_out=(20, 42),
              tip=(-29, 0), foot=(-40.5, 0), wing=(-35, 16.3), nasion=(3, 0), mouth=(-65, 0), corner=(-65.5, 22.5), upper=(-57.5, 0),
              bow=(-57, 5), lower=(-76, 0), groove=(-81, 0), chin=(-95, 0), under=(-104, 0), forehead=(45, 0), cheek=(-24, 45)),
    'm': dict(inner=(-2, 19), outer=(0.5, 44.5), top=(4.6, 32), low=(-5.4, 32), fold=(8.5, 32), brow_in=(16, 12), brow_out=(19, 43),
              tip=(-32, 0), foot=(-43.5, 0), wing=(-38, 17), nasion=(3, 0), mouth=(-68.5, 0), corner=(-69.5, 24.5), upper=(-61.5, 0),
              bow=(-61, 5), lower=(-79, 0), groove=(-84, 0), chin=(-98, 0), under=(-108.5, 0), forehead=(45, 0), cheek=(-26, 45)),
}
# And on the portraits. `ahead` moves a feature forward, `wide` is half the width of the face at each height, `ball`
# the eye's radius, how far ahead its middle is and how far out, `at` where the head's own frame has the middle
# between the eyes, in the metres of tools/sculpt/visage.blood.
PORTRAITS = {
    'luo': dict(kind='f', ball=(17.0, -5.6, 32.0), neck=39.0, sunk=135, back=0, at=(0.0641, 0.0020), ear=9.0,
                pts=dict(inner=(-3.8, 18.6), outer=(3.4, 47.0), top=(3.6, 31.5), low=(-3.8, 33.0), fold=(7.4, 32), brow_in=(8.5, 11), brow_out=(20, 42),
                         tip=(-33, 0), foot=(-41.5, 0), wing=(-37, 12.6), nasion=(4, 0), mouth=(-59, 0), corner=(-58.2, 19.0), upper=(-52.6, 0),
                         bow=(-51.8, 4), lower=(-68.0, 0), groove=(-72.5, 0), chin=(-81.5, 0), under=(-89.5, 0), forehead=(45, 0), cheek=(-22, 42)),
                ahead=dict(tip=-2.2, foot=-1, upper=-0.8, lower=-0.4, brow_in=1.6, cheek=1.8, chin=1.4), wide={20: 65, 0: 63.5, -20: 61.5, -38: 56, -59: 45, -72: 34}),
    'han': dict(kind='f', ball=(17.0, -5.6, 31.6), neck=40.0, sunk=140, back=0, at=(0.0636, 0.0020), ear=9.0,
                pts=dict(inner=(-3.6, 17.6), outer=(4.2, 46.2), top=(3.5, 31.0), low=(-3.4, 32.5), fold=(7.4, 32), brow_in=(10.5, 11), brow_out=(20, 42),
                         tip=(-32.5, 0), foot=(-40, 0), wing=(-36, 12.4), nasion=(4, 0), mouth=(-57.4, 0), corner=(-57.0, 18.6), upper=(-50.4, 0),
                         bow=(-49.6, 4), lower=(-67.2, 0), groove=(-71.5, 0), chin=(-82.5, 0), under=(-91, 0), forehead=(45, 0), cheek=(-22, 42)),
                ahead=dict(tip=-3.1, foot=-1.2, upper=0.5, lower=0.6, cheek=2.4, brow_in=1, chin=1), wide={20: 65, 0: 62.5, -20: 62, -38: 58.5, -57: 46.5, -72: 35.5}),
    'gu': dict(kind='m', ball=(16.5, -5.2, 31.8), neck=49.0, sunk=128, back=24, at=(0.0667, 0.0030), ear=6.0,
               pts=dict(inner=(-2.6, 17.6), outer=(1.8, 45.4), top=(2.6, 31.5), low=(-2.9, 32.5), fold=(6.3, 32), brow_in=(7.5, 11), brow_out=(18, 42),
                        tip=(-36.0, 0), foot=(-45, 0), wing=(-40, 14.6), nasion=(3, 0), mouth=(-65, 0), corner=(-65.2, 22.0), upper=(-59.2, 0),
                        bow=(-58.6, 4.5), lower=(-74.0, 0), groove=(-79, 0), chin=(-94, 0), under=(-104.5, 0), forehead=(45, 0), cheek=(-26, 44)),
               ahead=dict(tip=0, foot=0, cheek=3.6, brow_in=3.4, brow_out=1.4, chin=3.2, upper=1), wide={20: 66.5, 0: 65, -20: 63.5, -40: 59, -65: 51, -84: 39}),
    'wei': dict(kind='m', ball=(16.5, -5.2, 31.8), neck=62.0, sunk=128, back=20, at=(0.0667, 0.0030), ear=4.0,
                pts=dict(inner=(-3.7, 17.4), outer=(0.8, 45.0), top=(2.7, 31.5), low=(-3.0, 32.5), fold=(5.6, 32), brow_in=(6, 12), brow_out=(19, 43),
                         tip=(-31.0, 0), foot=(-43.5, 0), wing=(-36, 18.4), nasion=(2, 0), mouth=(-62, 0), corner=(-62.6, 27.0), upper=(-56.6, 0),
                         bow=(-56.0, 5), lower=(-70.5, 0), groove=(-75.5, 0), chin=(-96, 0), under=(-107, 0), forehead=(45, 0), cheek=(-25, 47)),
                ahead=dict(tip=0.8, brow_in=4.4, brow_out=1.3, cheek=2.6), wide={20: 70, 0: 70, -20: 69.5, -38: 68, -62: 65, -84: 54}),
    'bao': dict(kind='m', ball=(16.5, -5.2, 31.8), neck=78.0, sunk=124, back=10, at=(0.0667, 0.0030), ear=-1.0,
                pts=dict(inner=(-2.8, 18.4), outer=(0.9, 44.6), top=(2.8, 31.5), low=(-3.3, 32.5), fold=(6.1, 32), brow_in=(6, 12.5), brow_out=(22, 43),
                         tip=(-17.0, 0), foot=(-31.4, 0), wing=(-24, 21.4), nasion=(3, 0), mouth=(-50.7, 0), corner=(-51.4, 30.5), upper=(-44.9, 0),
                         bow=(-44.3, 5), lower=(-59.3, 0), groove=(-64, 0), chin=(-86, 0), under=(-97, 0), forehead=(45, 0), cheek=(-18, 48)),
                ahead=dict(tip=1.6, brow_in=5.2, brow_out=2, cheek=3.5), wide={20: 71, 0: 72, -20: 72, -32: 71.5, -51: 69, -74: 60}),
    'shen': dict(kind='m', ball=(16.5, -5.2, 31.8), neck=47.0, sunk=128, back=18, at=(0.0667, 0.0030), ear=9.0,
                 pts=dict(inner=(-4.8, 16.2), outer=(3.4, 45.4), top=(2.3, 31.0), low=(-3.1, 32.5), fold=(5.3, 32), brow_in=(5, 11.5), brow_out=(19, 43),
                          tip=(-39.0, 0), foot=(-49, 0), wing=(-42, 14.8), nasion=(2, 0), mouth=(-62.9, 0), corner=(-63.1, 24.0), upper=(-58.8, 0),
                          bow=(-58.3, 4.5), lower=(-69.6, 0), groove=(-74, 0), chin=(-93, 0), under=(-103, 0), forehead=(45, 0), cheek=(-26, 42)),
                 ahead=dict(tip=1.0, foot=1, brow_in=3.6, brow_out=1.4, cheek=2.1), wide={20: 65, 0: 63.5, -20: 61, -40: 56.5, -63: 49, -82: 38}),
}


def base(kind):
    """A base head: its places, its faces, and the radius of its eyes."""
    with bpy.data.libraries.load(BUNDLE, link=False) as (_, into):
        into.objects = list(SOURCES[kind])
    body, left, right = into.objects
    for o in into.objects:
        bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.update()

    def middle(o):
        box = [o.matrix_world @ Vector(c) for c in o.bound_box]
        return sum(box, Vector()) / 8, max(p.z for p in box) - min(p.z for p in box)
    (l, tall), (r, _) = middle(left), middle(right)
    k = 62.0 / (l - r).length
    # Blender's heads look along -Y with Z up.
    places = []
    for q in body.data.vertices:
        p = ((body.matrix_world @ q.co) - (l + r) / 2) * k
        places.append((-p.y, p.z, -p.x))
    places = np.array(places)
    faces = [tuple(p.vertices) for p in body.data.polygons if all(places[i][1] > -212 for i in p.vertices)]
    for o in list(into.objects):
        bpy.data.objects.remove(o)
    used = sorted({i for p in faces for i in p})
    new = {i: n for n, i in enumerate(used)}
    return places[used], [tuple(new[i] for i in p) for p in faces], tall * k / 2


def warped(kind, v, f, eye_r, d):
    tree = BVHTree.FromPolygons([Vector(p) for p in v], f)

    def struck(start, way):
        hit = tree.ray_cast(Vector(start), Vector(way))[0]
        return None if hit is None else np.array(hit)
    a, b = [], []

    def pin(p, q):
        for s in ((1, -1) if abs(p[2]) > 1e-3 else (1,)):
            a.append([p[0], p[1], s * p[2]])
            b.append([q[0], q[1], s * q[2]])
    r, back, side = d['ball']
    for k, (y, z) in ON_BASE[kind].items():
        p = struck((200, y, z), (-1, 0, 0))
        ty, tz = d['pts'][k]
        x = p[0] + d['ahead'].get(k, 0)
        if k in ('inner', 'outer', 'top', 'low'):
            x = back + math.sqrt(max(r * r - ty * ty - (tz - side) ** 2, 1.0)) + 1.0
        pin(p, (x, ty, tz))
    was, now = ON_BASE[kind], d['pts']
    heights = sorted(d['wide'], reverse=True)
    for y in heights:
        if y >= 0:
            ys = y
        elif y >= now['mouth'][0]:
            ys = y * was['mouth'][0] / now['mouth'][0]
        else:
            ys = was['mouth'][0] + (y - now['mouth'][0]) * (was['under'][0] - was['mouth'][0]) / (now['under'][0] - now['mouth'][0])
        k = d['wide'][y] / struck((-40, ys, 200), (0, 0, -1))[2]
        for x in (-45, -22):
            p = struck((x, ys, 200), (0, 0, -1))
            if p is not None:
                pin(p, (p[0], y, p[2] * k))
    corner = struck((-75, -78 if kind == 'f' else -84, 200), (0, 0, -1))
    pin(corner, (corner[0] + 4, now['mouth'][0] - 6, corner[2] * d['wide'][heights[4]] / 57.0))
    # Ears, then the skull, which stays.
    for y in (-8, -40):
        p = struck((-74, y, 200), (0, 0, -1))
        pin(p, (p[0] + 2, p[1] + d['ear'], p[2] * 0.96))
    for p in ((-75, v[:, 1].max(), 0), (-90, 80, 50), (-90, 30, 72), (-160, 40, 0), (-20, 85, 0), (-20, 60, 45), (8, 62, 0), (-120, -30, 0)):
        pin(np.array(p, float), np.array(p, float))
    for x in (-60, -100):
        p = struck((x, -130, 0), (0, 0, 1))
        pin(p, (p[0], p[1], p[2] * d['neck'] / (50.0 if kind == 'f' else 56.0)))
    a, b = np.array(a), np.array(b)
    n = len(a)
    flat = np.hstack([np.ones((n, 1)), a])
    kernel = np.linalg.norm(a[:, None] - a[None], axis=2) + np.eye(n) * 0.4
    w = np.linalg.solve(np.block([[kernel, flat], [flat.T, np.zeros((4, 4))]]), np.vstack([b - a, np.zeros((4, 3))]))
    out = v + np.linalg.norm(v[:, None] - a[None], axis=2) @ w[:n] + np.hstack([np.ones((len(v), 1)), v]) @ w[n:]

    # Lids keep the distance from the ball that they had on the base head.
    near = np.full(len(v), 99.0)
    for s in (1, -1):
        src = v - (0, 0, 31.0 * s)
        gap = np.linalg.norm(src, axis=1) - eye_r
        mine = (np.abs(gap) < 9) & (src[:, 0] > -3)
        near = np.where(mine, np.minimum(near, np.abs(gap)), near)
        c = np.array((back, 0, side * s))
        rel = out - c
        far = np.linalg.norm(rel, axis=1)
        hold = np.where(mine, np.clip((7.0 - np.abs(gap)) / 5.0, 0, 1), 0)
        hold = hold * hold * (3 - 2 * hold)
        out = c + rel * (1 + hold * ((r + np.maximum(gap, 0.35) * 1.05) / np.maximum(far, 1) - 1))[:, None]

    # Lips that meet.
    line = now['mouth'][0] + (now['corner'][0] - now['mouth'][0]) * (out[:, 2] / now['corner'][1]) ** 2
    off = out[:, 1] - line
    hold = np.clip((4.2 - np.abs(off)) / 3.2, 0, 1) * np.clip((now['corner'][1] + 1.0 - np.abs(out[:, 2])) / 3, 0, 1) * (out[:, 0] > 5)
    out[:, 1] -= off * 0.94 * hold

    # The neck runs down inside the collar and never spreads to shoulders.
    y = out[:, 1]
    k = np.clip((-104 - y) / 34, 0, 1)
    k = k * k * (3 - 2 * k)
    axis = -84 + (y + 100) * 0.05
    x, z = out[:, 0] - axis, out[:, 2]
    round_ = np.maximum(np.hypot(x, z), 1e-3)
    want = d['neck'] + np.maximum(-y - 110, 0) * 0.05
    fit = 1 + k * (np.minimum(want / round_, 1.0) - 1)
    # Its end goes under the skin of the chest.
    under = np.clip((-d['sunk'] - y) / 40, 0, 1)
    fit *= 1 - 0.30 * under
    out[:, 0], out[:, 2] = axis + x * fit - d['back'] * under, z * fit
    return out, near


def mesh(name, v, f):
    m = bpy.data.meshes.new(name)
    m.from_pydata([(-p[2] / 1000, -p[0] / 1000, p[1] / 1000) for p in v], [], f)
    m.polygons.foreach_set('use_smooth', [True] * len(m.polygons))
    o = bpy.data.objects.new(name, m)
    bpy.context.scene.collection.objects.link(o)
    return o


def finer(o, levels, near):
    """The object's places and faces once subdivided, with `near` carried along."""
    layer = o.data.attributes.new('near', 'FLOAT', 'POINT')
    layer.data.foreach_set('value', near)
    s = o.modifiers.new('finer', 'SUBSURF')
    s.levels = levels
    done = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    v = np.array([(-q.co.y * 1000, q.co.z * 1000, -q.co.x * 1000) for q in done.vertices])
    n = np.array([x.value for x in done.attributes['near'].data])
    return v, [tuple(p.vertices) for p in done.polygons], n


def write(path, v, f, near, at):
    """Counts, then each place in hundredths of a millimetre with how near the eye it is, then four corners a face."""
    out = bytearray(struct.pack('<II', len(v), len(f)))
    for p, e in zip(v + (at[0] * 1000, at[1] * 1000, 0), near):
        out += struct.pack('<hhhH', *(int(round(x * 100)) for x in p), min(int(e * 100), 9999))
    for p in f:
        out += struct.pack('<4H', *(p if len(p) == 4 else (*p, p[2])))
    with open(path, 'wb') as file:
        file.write(out)


def picture(path, turn, d):
    """The head alone, 300 mm across."""
    s = bpy.context.scene
    r, back, side = d['ball']
    for z in (side, -side):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=24, radius=r / 1000, location=(-z / 1000, -back / 1000, 0))
    cam = bpy.data.objects.new('eye', bpy.data.cameras.new('eye'))
    s.collection.objects.link(cam)
    cam.data.type, cam.data.ortho_scale = 'ORTHO', 0.300
    cam.location = (math.sin(turn) * 2, -math.cos(turn) * 2, -0.020)
    cam.rotation_euler = (math.pi / 2, 0, turn)
    s.camera, s.render.engine, s.render.filepath = cam, 'BLENDER_WORKBENCH', path
    s.render.resolution_x = s.render.resolution_y = 700
    s.view_settings.view_transform = 'Standard'
    s.display.shading.show_cavity = True
    s.display.shading.cavity_type = 'BOTH'
    bpy.ops.render.render(write_still=True)


def main():
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for name, d in PORTRAITS.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        v, f, eye_r = base(d['kind'])
        v, near = warped(d['kind'], v, f, eye_r, d)
        o = mesh(name, v, f)
        v1, f1, n1 = finer(o, 1, near)
        write(os.path.join(HERE, 'heads', name + '.head'), v1, f1, n1, d['at'])
        print('HEAD', name, len(v1), len(f1))
        if args:
            o.modifiers[0].levels = o.modifiers[0].render_levels = 2
            for view, turn in (('front', 0.0), ('three', -0.6), ('side', -math.pi / 2)):
                picture(os.path.join(args[0], 'fit-%s-%s.png' % (name, view)), turn, d)


main()
