"""The figures of the spinning face as shapes in space, and how bright each letter's place is while they turn.

make-shapes.py makes what the dial gets from them. A shape is a function: for points in space it gives the
distance to the figure's surface, less than 0 inside, and which part of it is nearest: 0 the first colour, 1 the
second one, 2 dark. A third result, if there is one, makes places lighter or darker. The figure stands round the
middle, y is up, z comes toward you, and at rest it faces you. To add one, write its shape and a line in SHAPES.
"""
from typing import NamedTuple

import numpy as np

V = np.array


def ball(p, at, r):
    r = V(r, float); q = p - V(at)
    k = np.linalg.norm(q / r, axis=-1); g = np.linalg.norm(q / (r * r), axis=-1) + 1e-9
    return k * (k - 1) / g


def box(p, at, half, round_):
    q = np.abs(p - V(at)) - V(half) + round_
    return np.linalg.norm(np.maximum(q, 0), axis=-1) + np.minimum(q.max(-1), 0) - round_


def rod(p, a, b, r):
    a, b = V(a, float), V(b, float); d = b - a
    t = np.clip(((p - a) @ d) / (d @ d), 0, 1)[..., None]
    return np.linalg.norm(p - a - t * d, axis=-1) - r


def join(a, b, k):
    h = np.clip(.5 + .5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def cut(a, b, k=.04): return -join(-a, b, k)


def smiley(p):
    x, y, z = np.moveaxis(p, -1, 0)
    d = ball(p, (0, 0, 0), (1, 1, .62))
    eyes = ((np.abs(x) - .33) / .13) ** 2 + ((y - .3) / .21) ** 2 < 1
    r = np.hypot(x, y - .02)
    mouth = (np.abs(r - .6) < .1) & (y < -.16)
    return d, np.where(eyes | mouth, 2, 0)


def skull(p):
    x, y, z = np.moveaxis(p, -1, 0)
    q = np.stack([np.abs(x), y, z], -1)
    d = ball(q, (0, .28, -.08), (.76, .7, .86))
    d = join(d, box(q, (0, -.36, .3), (.4, .3, .36), .14), .16)
    d = join(d, ball(q, (.42, -.16, .42), (.2, .13, .26)), .1)
    jaw = box(q, (0, -.78, .3), (.35, .17, .34), .12)
    d = np.minimum(d, jaw)
    d = cut(d, ball(q, (.29, .04, .78), (.21, .21, .34)))
    d = cut(d, ball(q, (.0, -.25, .78), (.1, .15, .22)))
    teeth = (y < -.42) & (y > -.86) & (z > .3) & ((np.abs(x) * 7 % 1 > .6) | (np.abs(y + .635) < .035))
    holes = (ball(q, (.29, .04, .78), (.23, .23, .36)) < 0) | (ball(q, (0, -.25, .78), (.12, .17, .25)) < 0)
    return d, np.where(teeth | holes, 2, 0)


def rose(p):
    """Three rings of petals, each a piece of a bowl that opens wider than the one inside it."""
    x, y, z = np.moveaxis(p, -1, 0)
    q = p - V((0, .4, 0)); high = q[..., 1]
    r, a = np.hypot(x, z), np.arctan2(z, x)
    head, edge = np.full(x.shape, 9.), np.zeros(x.shape)
    for ring, (many, wide, top, off) in enumerate(((2, .15, .5, .3), (3, .33, .42, 1.1), (3, .52, .3, .2), (5, .72, .1, .9))):
        wave = np.abs(np.cos((a + off) * many / 2))                 # 1 in the middle of a petal, 0 where two meet
        bowl = wide * np.sqrt(np.clip((high + .5) / (top + .5), 0, 1.3)) * (.9 + .1 * wave)
        d = np.abs(r - bowl) - .035
        d = np.maximum(d, high - top + .16 * (1 - wave)); d = np.maximum(d, -.5 - high)
        near = np.clip(1 - (top - .16 * (1 - wave) - high) / .16, 0, 1)  # light along the rim, dark down inside
        shade = np.where(near > .25, 1.35, .3 + .75 * wave ** .6)
        edge = np.where(d < head, shade, edge); head = np.minimum(head, d)
    stem = rod(p, (0, 0, 0), (.0, -1.08, 0), .06)
    leaf = lambda s, h: ball(np.stack([(x * s - .36) * .85 + (y - h) * .5, (y - h) * .85 - (x * s - .36) * .5, z], -1), (0, 0, 0), (.36, .08, .2))
    green = np.minimum(np.minimum(stem, leaf(1, -.5)), leaf(-1, -.72))
    return np.minimum(head, green) * .6, np.where(green < head, 1, 0), np.where(green < head, 1, edge)


def heart(p):
    """A flat heart, blown up like a cushion."""
    x, y, z = np.moveaxis(p, -1, 0)
    size, puff = 1.62, .3
    x, y = np.abs(x) / size, (y + 1.04) / size
    lobe = np.hypot(x - .25, y - .75) - 2 ** .5 / 4
    k = np.maximum(x + y, 0) / 2
    side = np.minimum(np.hypot(x, y - 1), np.hypot(x - k, y - k)) * np.sign(x - y)
    flat = np.where(x + y > 1, lobe, side) * size
    return (np.hypot(np.maximum(flat + puff, 0), z * .8) - puff) * .8, np.zeros(z.shape)


def alien(p):
    """A head with a face on both sides, so that it needs only half a turn."""
    x, y, z = np.moveaxis(p, -1, 0)
    d = join(ball(p, (0, .3, 0), (.84, .74, .7)), ball(p, (0, -.42, 0), (.4, .62, .4)), .3)
    a, b = np.abs(x) - .37, y - .02
    along, over = a * .82 + b * .57, b * .82 - a * .57                 # the eyes rise to the outside
    eyes = (along / .33) ** 2 + (over / .19) ** 2 < 1
    mouth = (np.abs(x) < .2) & (np.abs(y + .66) < .06)
    return d * .8, np.where(eyes | mouth, 2, 0)


def ghost(p):
    """A sheet with a wavy hem, and a face on both sides."""
    x, y, z = np.moveaxis(p, -1, 0)
    r, a = np.hypot(x, z), np.arctan2(z, x)
    low = np.clip((.2 - y) / 1.2, 0, 1)                                # 0 at the shoulders, 1 at the hem
    d = np.where(y > .2, np.sqrt(r * r + (y - .2) ** 2), r - .14 * low ** 2) - .78
    under = (-.84 - .17 * np.cos(6 * a) - y) * .5                       # four points in front, dark between them
    eyes = ((np.abs(x) - .3) / .18) ** 2 + ((y - .3) / .28) ** 2 < 1
    mouth = (x / .14) ** 2 + ((y + .16) / .15) ** 2 < 1
    return np.maximum(d, under) * .7, np.where(eyes | mouth | (under > d), 2, 0)


class Shape(NamedTuple):
    name: str  # what the window calls it
    shape: object
    reach: float  # from the middle to the upper edge of the picture
    tilt: float  # how far the eye looks down on it, in radians
    colours: list  # for each of its colours three: in the shadow, the colour itself, and where it shines
    both_sides: bool = False  # half a turn brings the same picture back


SHAPES = [
    Shape("Smiley", smiley, 1.24, 0.1, [((255, 120, 0), (255, 215, 40), (255, 255, 190))], both_sides=True),
    Shape("Rose", rose, 1.16, 0.5, [((255, 0, 110), (255, 60, 80), (255, 205, 185)), ((0, 200, 120), (80, 240, 80), (220, 255, 140))]),
    Shape("Skull", skull, 1.14, 0.1, [((150, 130, 255), (245, 235, 210), (255, 255, 255))]),
    Shape("Heart", heart, 1.24, 0.1, [((225, 30, 255), (255, 75, 150), (255, 215, 225))], both_sides=True),
    Shape("Alien", alien, 1.2, 0.1, [((0, 205, 200), (100, 255, 75), (235, 255, 150))], both_sides=True),
    Shape("Ghost", ghost, 1.32, 0.1, [((125, 95, 255), (135, 205, 255), (255, 255, 255))], both_sides=True),
]


def frame(shape, angle, wide, high, cell, fine=3):
    """One picture of a turned shape. For each letter: how bright it is, 0 to 1, and whether the second colour has most of it."""
    step = 2 * shape.reach / (high * cell[1])
    xs = (np.arange(wide * fine) + 0.5) / fine * cell[0] * step - wide * cell[0] * step / 2
    ys = shape.reach - (np.arange(high * fine) + 0.5) / fine * cell[1] * step
    across, up = np.meshgrid(xs, ys)
    c, s, ct, st = np.cos(angle), np.sin(angle), np.cos(shape.tilt), np.sin(shape.tilt)
    turned = V([[1, 0, 0], [0, ct, st], [0, -st, ct]]) @ V([[c, 0, -s], [0, 1, 0], [s, 0, c]])
    see = lambda points: shape.shape(points @ turned)
    # From each place straight ahead, until the surface is there.
    at = np.stack([across, up, np.full_like(across, 2.2)], -1)
    for _ in range(60):
        at[..., 2] -= np.clip(see(at)[0], -0.05, 0.3) * 0.8
    distance, part, *shade = see(at)
    hit = (np.abs(distance) < 0.03) & (at[..., 2] > -2)
    small = 0.012
    normal = np.stack([see(at + V(v) * small)[0] - see(at - V(v) * small)[0] for v in np.eye(3)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True) + 1e-9
    light = V((-0.45, 0.6, 0.66)) / np.linalg.norm((-0.45, 0.6, 0.66))
    shine = V((-0.45, 0.6, 1.66)) / np.linalg.norm((-0.45, 0.6, 1.66))  # halfway between the light and the eye
    lit, edge = np.clip(normal @ light, 0, 1), 1 - np.clip(normal[..., 2], 0, 1)
    bright = 0.24 + 0.55 * lit + 0.14 * (1 - edge)
    if shade:
        bright = bright * shade[0]
    # A small spot that shines, and a light from behind on the right, so that the outline stays clear in the shadow.
    bright += 0.4 * np.clip(normal @ shine, 0, 1) ** 36 + 0.35 * edge ** 3 * np.clip(normal[..., 0], 0, 1)
    bright = np.where(part == 2, 0, np.clip(bright, 0, 1)) * hit
    cells = lambda a: a.reshape(high, fine, wide, fine).mean((1, 3))
    return cells(bright), cells((part == 1) & hit) > cells((part != 1) & hit)
