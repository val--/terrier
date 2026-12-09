# Male base body v3 (Tripo)

Revised spec (user via coordinator, 9 Dec 2026), male only:

- fitted briefs only, snug, one plain light grey so they recolour well;
- fully bald, no eyebrows (smooth brow ridge), no beard, no stubble, no body hair: eyebrows,
  beards and hair are separate pieces;
- bare feet, simplified and rounded in the vinyl-toy style, without detailed toes;
- hands as good as `../base-v2/male-a-v2.png`: open, bare, five clearly separated fingers;
- eyes open with a clear iris, calm closed-mouth expression, ears visible;
- proportions closer to `../../dwarf/miner-a.png`: head about one third of the height, short
  sturdy legs, stocky torso;
- miner-a's smooth vinyl-toy look, no facets; front view A-pose, plain background.

The two candidates take two routes to the same spec:

- **v3-a**: text-to-image `seedream_v4`, `size=2048x2048`, `output_format=png`,
  `watermark=false`. A fresh image, free to reach the chunkier proportions.
- **v3-b**: image-to-image `banana` from `../base-v2/male-a-v2.png`, `size=1024x1024`,
  `output_format=png`. Edits the image whose hands and pose are already good.

Both cost 0.05 USD (Tripo pricing page, read 2026-12-09). Exclusions after `--no`, as in
`../../dwarf/prompts.md`. Calls and costs in `manifest.json`; cap 0.15 USD, one retry allowed
only if a candidate clearly fails the spec.

## v3-a

```
Cute stylised dwarf man, 3D game base model, full body, front orthographic view, symmetrical, smooth 3D vinyl toy style, soft shading, rounded surfaces. A-pose, not T-pose: arms straight, angled 45 degrees down, clear gap from the body; both hands open and bare, five clearly separated straight fingers slightly spread, palms forward, thumbs out; feet apart. Chunky toy proportions: very big round head one third of total height, figure about three heads tall, stocky barrel torso, broad shoulders, thick arms, very short stubby legs shorter than the torso. Completely bald, no eyebrows at all, smooth hairless brow ridge, clean-shaven with no beard or stubble, hairless body, big round nose, big open eyes with clearly coloured irises, calm face, mouth closed, ears visible. Wearing only snug fitted plain light grey underwear briefs. Bare simplified rounded toy feet with no detailed toes. Warm peach skin, flat colours, plain off-white studio background. --no eyebrows, hair, beard, stubble, body hair, shorts, boxers, shoes, boots, detailed toes, T-pose, gloves, mittens, fists, open mouth, closed eyes, hat, shirt, tool, low poly, faceted, long legs, multiple views, text, nudity
```

## v3-b

```
Edit this dwarf character, keeping the same front view, the same smooth 3D vinyl toy style, the same A-pose and exactly the same open bare hands with five separated fingers and palms forward. Changes: remove the eyebrows completely so the brow ridge is smooth hairless skin; keep the head completely bald with no stubble and no hair anywhere on the body; make the proportions chunkier like a toy: an even bigger round head about one third of the total height, a stockier barrel torso, and shorter sturdier legs; replace the brown shorts with snug fitted plain light grey underwear briefs tight to the body; remove the boots and show bare feet, simplified and rounded like smooth toy feet with no detailed toes; eyes open with clearly visible coloured irises, a calm expression with the mouth closed, ears visible. Plain off-white background, nothing else added. --no eyebrows, hair, beard, stubble, body hair, shorts, loose shorts, boots, shoes, detailed toes, gloves, mittens, fists, T-pose, open mouth, teeth, faceted, low poly, text, nudity
```
