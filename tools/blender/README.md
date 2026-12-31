# Heads from Blender

`heads.py` shapes the heads that Luo Qing, Han Lian and Gu Moran wear in the browser demo. It starts from Blender's own base heads and warps them until their eyes, nose, lips, chin and jaw lie where the portraits have them. The result is in `heads/`, which is what the bake reads, so the demo builds without Blender. The match doesn't use these heads.

To change a face, edit its numbers in `PORTRAITS`, which are in millimetres with the eyes 62 apart. The measures of the features repeat in `tools/sculpt/visage.blood`, which paints them: change both together. Then, with Blender 5.2:

1. Download [human-base-meshes-bundle-v1.4.1.zip](https://download.blender.org/demo/asset-bundles/human-base-meshes/) and put its `human_base_meshes_bundle.blend` in `build/blender/base/`.
2. Run `/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -Y --python tools/blender/heads.py`. Add `-- DIR` for pictures of each head from the front, the side and between.
3. See it painted and with its hair in under a minute: `mise x -- blood run --release tools.sculpt.portraits.main -- look ID OUT.png hair`.
4. Run `sh web/run.sh`, which bakes whoever changed.

The base heads are by Dan Ulrich and other Blender artists, who gave them to the public domain (CC0). This is the one place in the project where Python is used, because Blender can't be scripted in anything else.
