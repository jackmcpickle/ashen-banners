# Sculpting a character

Wei Shan is the worked example. His sculpt is in `wei.blood` (head), `wei_dress.blood` (clothes and armour) and `glaive.blood`; `wei_main.blood` lists his parts and is the program; his moves are in `scene/wei_moves.blood`. Copy that shape.

## Commands

Build once, then run the binary. Set `BLOOD_THREADS=4` when others share the machine.

```sh
mise x -- blood build --release tools.sculpt.wei.main -o /tmp/wei
/tmp/wei draft d.abm                       # the full sculpt, not thinned
/tmp/wei bake wei.abm 1024 quick           # everything but the search for faces hidden in every pose
/tmp/wei bake wei.abm 1024                 # the real thing; copy it to assets/
/tmp/wei show wei.abm out.png VIEW LEVEL reference.png
/tmp/wei strip wei.abm DIR run chain h0    # moves as the sim plays them, and how true they are
/tmp/wei check wei.abm                     # needles, turned faces, and gaps you can see into
/tmp/wei cost                              # CPU time of stances and cloth
```

`VIEW` contains `body`, `face`, `torso`, `hand`, `glaive`, `undertow` or `levels`, plus `clay` (grey), `gaps` (insides in magenta) or `cinder` if wanted.

## Steps

1. Look at the reference and list its parts, big shapes first. Judge proportions in `clay` before any detail. Heroes are about 6.5 heads tall, with arms, hands and boots larger than life.
2. Sculpt each part as a function that returns a `Raw`. `shapes.blood` has the shapes, `mesher.blood` explains rooms and cells, and `sample.blood` shows each kind of part.
3. Weigh it: `trunk_skin`, `arm_skin`, `leg_skin`, or `bind` for rigid things. `body.blood` has the trunk, arm and gripping hand, and `head.blood` a face made of numbers.
4. Pose it in a drawn skill stance early and set it beside the reference. A bind pose hides what is wrong.
5. Bake quickly, look at all three levels, then add moves, then bake for real.
6. Look at it in the game: `ASHEN_SCREEN=select ASHEN_HERO=n ASHEN_SHOT=file`, and at normal distance. `ASHEN_LEVEL=0..2` forces a level.

## Conventions

- Metres, +Y up, facing +X, right hand toward +Z. Colours are linear light.
- `scene/rig.blood` has the bones, which everyone shares. Numbers from `B_LOOSE` (25) up to 59 are yours, for what hangs on springs (`scene/strands.blood`). Bone 0 is the hips.
- The weapon lies along its own +X with its edge toward -Y. In the first pose it floats overhead, so that its shade isn't baked into the body.
- Symmetrical parts: sculpt the right one and call `pair`, or sculpt the whole and call `halve`. Both halves share texture. `swap` says how much higher the mirrored spring bones are numbered.
- Thin armour: after `paint` and before `place`, call `m.line({ s => ... })`, true where a place is on the inside of the plate. Coarse levels then drop the inside, whose two sides would cross, and make a back only if one can be seen. `cloth` needs none of this.
- Rivets and embroidery go in with `adorn`: they show in the maps and cost no triangles.
- Team colour: paint nearly white with `dye: 1.0`. Dye goes by the vertex, so dye a whole part rather than a pattern. Check it in crimson, which is dark.
- `care` keeps a part finer at every level, `afar` at coarse ones, and `fine` gives it more texture. `last = 1` leaves a trinket out of level 2.
- Names are shared by all of `scene` and all of `tools.sculpt`: start yours with the character's name.

## Numbers

| | Champion | Troop |
|---|---|---|
| Triangles by level | 45k, 12k, 4.5k | 8k, 2k, 500 |
| Texture | 1024 | 512 |
| File | 3 MB at most | |

Model and texture set numbers: characters have models 0 to 127 and sets 0 to 63. A champion's are both its id. Scenery has the rest.

## Faces and hands

- `Flesh.on_face` paints skin: blood in ears and nose, shade in the sockets, folds and age. A face of another shape passes its own `Marks`. `Raw.rooted` lets hair grow out of the skin.
- Faces need `fine` near 5 and eyes near 6: at the usual density a lash is less than a texel wide.
- Lids and irises are thin shells close over the eyeball, so they need `care` near 5. Coarser ones let the white through.
- `Fist` closes round a shaft of radius `SHAFT`. An empty one is turned with `roll_l` so that its back faces the viewer.

## Moves

- `scene/motion.blood` does run, guard, dash, stagger, launched, down and death for anyone who brings a `Manner`.
- Write your own idle, cuts, heavies and skills as `Beat`s, timed from the move's `at` and `dur`, and start each from `from`, the stance they were in. The blade must point ahead at `at`.
- A free hand's `palm` is a place in the first pose, measured from the ground like everything else: a fist at the hip is about y = 1.05. It then moves with the chest. A small or negative y leaves the arm hanging straight down.
- Bones 58 and 59 (`B_LIDS`, `B_IRIS`) are for eyes. A champion whose eyes move has `whites`, `irises` and `lid_caps` built from one `Socket`, an `Eyes` with the same middle in the first pose, and a line in `hero_eyes`. Someone who uses those bones for something else can't blink. The poses for the bake must include `eye_poses`, or the lids are thrown away as never seen.
- `stepping` plants the feet through a lunge. Hands follow the shaft by themselves; if one can't reach, the weapon moves.
- To put a champion in the game, add a line to each function at the top of `scene/cast.blood`.
- `NAME_stances` samples every kind of move for the bake. A pose missing from it may show gaps.

## Mistakes not to repeat

- Reading a picture from an old binary after a failed build. Use a script that deletes the output first and stops on errors.
- Detail everywhere: twenty thin scrolls on a pauldron looked like rope. Three broad waves read at game distance.
- Cloth sculpted as a solid or thinned with its back: the sides cross. Use `cloth`; the bake makes the back.
- Carving that hovers over what it decorates: each gap is a tunnel that thinning can't close, and one pauldron ate half of level 2. Use `Curve.carved`, whose `root` reaches down to the surface.
- Two materials side by side on one part: material is kept per vertex, so the border between them costs far more triangles than the shape. Keep a trim and what it sits on in one material and let the texture tell them apart, as Bao Tie's iron and gold do, or make the trim a part of its own.
- One part starving the rest at coarse levels. `Plan { tell: true }` prints each part's triangles.
- Shells thinner than about 13 mm: thinning pushes one side through the other.
- Judging hidden faces in the first pose only: bending opened holes.
- Skin under armour and sleeves: it pokes through. Leave it out.
- Weights that jump from one spring bone to another across a solid: it tears when they swing apart. Blend them, and look at `check` in the poses where the figure turns fastest.
- "Has holes": the room is too small, or `slack` too low, or the distance jumps.
- Colours chosen in the preview looked too dark in the game. The preview has none of its fog or area light.
- `CLOTH` and high gloss make dark cloth shine like leather. Use `PLAIN` with a gloss near 0.03.
- Hips that turn with the wrong leg make a run look like skating.
