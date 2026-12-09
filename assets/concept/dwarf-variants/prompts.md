# Dwarf variant concept prompts (Tripo images)

Goal: a plain base body that variation pieces (beards, hair, headwear, packs) and colour
swaps can go on, plus sheets of those pieces, all in the style of
`assets/concept/dwarf/miner-a.png` (cute vinyl toy). Study: `ETUDE.md`.

Two endpoints, called with `tripo-cli` 0.11.2, region ov (calls and costs in `manifest.json`):

- Base bodies: `POST /v3/generation/image-to-image`, model `banana`, `size=1024x1024`,
  input `assets/concept/dwarf/miner-a.png` (cited as `image[1]`), so the style, face and
  proportions stay those of miner A. Price on the Tripo pricing page (read 2026-12-09):
  0.05 USD per image at 1K or less (banana has no 2K tier).
- Sheets: `POST /v3/generation/text-to-image`, model `seedream_v4`, `size=2048x2048`,
  `output_format=png`, `watermark=false`, 0.05 USD per image, as in `../dwarf/prompts.md`.

Exclusions go after `--no` at the end of the prompt, as in `../dwarf/prompts.md`. (The
CLI docs now also list a `negative_prompt` field for the image endpoints; not used, to
keep the convention.)

Shared base requirements: same front view, A-pose and wide stance as miner A (the rig and
retarget need it); nothing on the head or chest that hides the skull, jaw or neck line, so
helmets, hair and beards can be added as separate pieces; tight plain clothes in few flat
colour zones (each zone one clear colour, so a colour mask can be keyed from the texture);
bare hands.

## base-male

```
Edit image[1]. Keep exactly the same character, the same 3D vinyl toy style with soft smooth shading, the same face, eyebrows, nose and smile, the same body proportions, the same front orthographic view, the same wide A-pose with both arms spread and a large gap between arms and body, the same wide stance with a gap between the legs, the same plain off-white background. Changes: remove the brass helmet completely, the head is bald on top with very short cropped ginger hair close to the scalp on the sides and back, ears visible. Replace the big beard with a short neat ginger beard trimmed close to the jaw and chin, ending under the chin, leaving the neck and chest visible. Remove the leather apron and the gloves: bare hands. Clothes become a plain tight-fitting long-sleeved light grey undershirt, a thin plain dark brown belt, plain fitted dark charcoal trousers and simple dark brown boots, every piece one flat colour with no pattern, seams, pockets or buttons. --no helmet, hat, hood, apron, gloves, long beard, braids, pouch, tool, backpack, jewellery, multiple views, text, scenery
```

## base-female-a (beardless)

```
Edit image[1]. Turn this dwarf into a female dwarf of the same race, keeping exactly the same 3D vinyl toy style with soft smooth shading, the same front orthographic view, the same wide A-pose with both arms spread and a large gap between arms and body, the same wide stance with a gap between the legs, the same plain off-white background. She is sturdy and stocky like him: broad shoulders, solid barrel body, big head about one third of the height, same leg length, same round nose and thick eyebrows, kind determined face, small smile, no beard. Remove the brass helmet: ginger hair pulled back tight against the head into one small round bun at the back of the head, nothing hanging loose, ears visible. Remove the leather apron and the gloves: bare hands. Clothes: a plain tight-fitting long-sleeved light grey undershirt, a thin plain dark brown belt, plain fitted dark charcoal trousers and simple dark brown boots, every piece one flat colour with no pattern, seams, pockets or buttons. --no helmet, hat, hood, apron, gloves, beard, loose hair, long hair, ponytail, braids, dress, skirt, makeup, lipstick, jewellery, slim waist, tool, backpack, multiple views, text, scenery
```

## base-female-b (short braided beard, Dwarf Fortress style)

```
Edit image[1]. Turn this dwarf into a female dwarf in the spirit of Dwarf Fortress, where dwarf women are bearded, keeping exactly the same 3D vinyl toy style with soft smooth shading, the same front orthographic view, the same wide A-pose with both arms spread and a large gap between arms and body, the same wide stance with a gap between the legs, the same plain off-white background. She is sturdy and stocky: broad shoulders, solid barrel body, big head about one third of the height, same leg length, softer rounder face than his, kind eyes, small smile. A short ginger beard gathered into one short thick braid that ends at the top of the chest, tied with a small brass ring, clear of the arms. Remove the brass helmet: ginger hair pulled back tight against the head into one small round bun at the back of the head, ears visible. Remove the leather apron and the gloves: bare hands. Clothes: a plain tight-fitting long-sleeved light grey undershirt, a thin plain dark brown belt, plain fitted dark charcoal trousers and simple dark brown boots, every piece one flat colour with no pattern, seams, pockets or buttons. --no helmet, hat, hood, apron, gloves, long beard, loose hair, long hair, ponytail, dress, skirt, makeup, jewellery, tool, backpack, multiple views, text, scenery
```

## sheet-heads (beards, hair, headwear)

```
Character customisation sheet for a cute stylised dwarf in a low-poly isometric colony sim game, 3D vinyl toy style with soft smooth shading, flat saturated colours, smooth surfaces, minimal texture detail. A neat grid of 3 rows by 3 columns of the same dwarf head and shoulders, all in the same front orthographic view, the same face, big round nose, thick eyebrows, small friendly smile, each cell on the same plain off-white background with clear space between cells. Each cell shows one different look: 1 rounded brass miner dome helmet and big bushy ginger beard; 2 snug dark brown leather cap with ear flaps and square chestnut beard; 3 mustard yellow hood and wide black beard; 4 bald head and long white beard in two braids; 5 green knitted wool beanie and short forked brown beard; 6 short grey hair with a top knot and big grey moustache, no beard; 7 iron helmet with a nose guard and short black beard; 8 female dwarf, no beard, ginger hair in a tight bun; 9 female dwarf with a short braided blond beard and two hair buns. Bold readable silhouettes, few large shapes. --no body, full body, multiple characters per cell, text, labels, numbers, scenery, pointed hat, gnome, rosy cheeks, santa, horns
```

## sheet-gear (backpacks, belts, tools on the body)

```
Game asset sheet of separate props for a cute stylised dwarf miner in a low-poly isometric colony sim game, 3D vinyl toy style with soft smooth shading, flat saturated colours, smooth simple rounded shapes, minimal texture detail. A neat grid of 3 rows by 3 columns of single objects, each isolated and centred in its cell, three-quarter view, on a plain off-white background with clear space between objects. Objects: 1 small brown leather backpack with a rolled blanket on top; 2 big wicker ore basket worn on the back, holding grey stones; 3 wide brown leather belt with two pouches and a brass buckle; 4 small wooden barrel backpack with leather straps; 5 coiled rope with an iron hook; 6 short-handled iron shovel; 7 chunky woodcutter axe; 8 blacksmith hammer; 9 round wooden mug of ale. Bold readable silhouettes, chunky proportions, few large shapes. --no character, dwarf, hands, person, text, labels, numbers, scenery, background clutter, lantern flame, realistic, photo
```

## lineup (image-to-image on `base-male.png`, `size=1344x768`)

What a crowd built from one base would look like: same body, only the pieces this study
proposes change (colours, a head piece, a beard piece, a back piece, body scale).

```
Using image[1] as the only body: a lineup of five dwarves standing side by side in a row, all built from exactly this same body, same 3D vinyl toy style with soft smooth shading, same front orthographic view, same A-pose with arms spread, same face shape, on the same plain off-white background, evenly spaced and not overlapping. Each one differs only by colours, one head piece, beard and one back piece. From left to right: 1 brass miner dome helmet, big bushy ginger beard, deep red shirt, charcoal trousers; 2 snug brown leather cap with ear flaps, square chestnut beard, purple shirt, grey trousers, small leather backpack; 3 mustard yellow hood, wide black beard, burnt orange shirt, slate trousers, slightly taller and wider; 4 female dwarf, no beard, ginger hair in a tight bun, teal shirt, brown trousers, wicker basket on the back; 5 bald head, long white beard in two braids, green shirt, dark trousers, slightly shorter with a round belly. --no different body shapes, different art styles, text, labels, numbers, scenery, pointed hat, gnome, rosy cheeks, santa, tools in hands
```

The image-to-image lineup above failed twice on Tripo's side (code 1001, refunded,
nothing charged; once at 1344x768, once at 1024x1024). Not retried: replaced by the
text-to-image lineup below.

## lineup-t2i (text-to-image, seedream_v4, 2048x2048)

```
Lineup of five cute stylised dwarves for a low-poly isometric colony sim game, standing side by side in one row, evenly spaced and not overlapping, all full body, front orthographic view, 3D vinyl toy style with soft smooth shading, flat saturated colours, smooth surfaces, minimal texture detail, plain off-white seamless studio background. All five share exactly the same body: big head about one third of the height, very broad shoulders, wide barrel chest, legs a bit longer than a classic stocky dwarf, bare hands, the same wide A-pose with arms spread away from the body and feet apart, the same round nose and thick eyebrows. They differ only by colours, one head piece, the beard and one back piece. From left to right: 1 rounded brass miner dome helmet, big bushy ginger beard, deep red shirt, charcoal trousers; 2 snug brown leather cap with ear flaps, square chestnut beard, purple shirt, grey trousers, small leather backpack; 3 mustard yellow hood, wide black beard, burnt orange shirt, slate trousers, a little taller and wider; 4 female dwarf, no beard, ginger hair in a tight bun, teal shirt, brown trousers, wicker basket on her back; 5 bald, long white beard in two braids, green shirt, dark trousers, a little shorter with a round belly. Plain brown belts and dark brown boots on all. --no pointed hat, gnome, garden gnome, rosy cheeks, santa, lamp, tools, weapons, held objects, text, labels, numbers, scenery, different art styles
```
