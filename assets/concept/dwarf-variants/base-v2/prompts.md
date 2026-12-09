# Modular base bodies v2 (Tripo text-to-image)

Direction (user, 9 Dec 2026): bases as modular as possible, near-naked (underwear only), with
clothes, hair, beards and accessories added later as separate Tripo pieces. Hands bare, open,
five clearly separated fingers, no gloves, no mitten or fist shapes. Style: the vinyl toy of
`../../dwarf/miner-a.png` (smooth rounded shapes, not faceted low poly).

Endpoint `POST https://openapi.tripo3d.ai/v3/generation/text-to-image`, model `seedream_v4`,
`size=2048x2048`, `output_format=png`, `watermark=false`, 0.05 USD per image (Tripo pricing
page, read 2026-12-09). Exclusions after `--no`, as in `../../dwarf/prompts.md`. Calls and costs
in `manifest.json`; cap 0.35 USD for this phase.

Each base gets two candidates that differ on one open question each: the male on the beard
(none, or a tight short one) and the feet; the female on the feet. Everything else is shared:
front orthographic, symmetrical A-pose with a wide gap between arms and body, open bare hands
with five separated fingers and palms forward, big head about one third of the height, broad
dwarf build, plain light background.

## male-a (clean-shaven, simple boots)

```
Single cute stylised dwarf man character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose: both arms straight and spread about 45 degrees from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build: big round head about one third of the height, broad shoulders, wide barrel chest, small round belly, thick arms, legs a bit longer than a classic stocky dwarf. Completely bald smooth head, clean-shaven face with no beard and no moustache, big round nose, thick bushy ginger eyebrows, friendly confident face, eyes open, small smile, visible ears. Wearing only plain simple dark brown cloth shorts reaching mid-thigh, nothing else on the body, and simple plain dark brown leather boots with no laces. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no gloves, mittens, fists, clenched hands, hidden hands, beard, moustache, stubble, hair, hat, helmet, shirt, belt, apron, jewellery, tattoos, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```

## male-b (tight short beard, bare feet)

```
Single cute stylised dwarf man character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose: both arms straight and spread about 45 degrees from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build: big round head about one third of the height, broad shoulders, wide barrel chest, small round belly, thick arms, legs a bit longer than a classic stocky dwarf. Completely bald smooth head, a very short tight ginger beard hugging the jaw and chin like a thin shell close to the skin, no moustache, neck visible, big round nose, thick bushy ginger eyebrows, friendly confident face, eyes open, small smile, visible ears. Wearing only plain simple dark brown cloth shorts reaching mid-thigh, nothing else, bare feet with simple rounded toes. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no gloves, mittens, fists, clenched hands, hidden hands, long beard, bushy beard, moustache, hair, hat, helmet, shirt, belt, apron, boots, shoes, jewellery, tattoos, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```

## female-a (very short hair, simple boots)

```
Single cute stylised dwarf woman character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose: both arms straight and spread about 45 degrees from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build like a dwarf man: big round head about one third of the height, broad shoulders, solid wide body, strong arms, legs a bit longer than a classic stocky dwarf. Very short cropped ginger hair close to the scalp, no beard, round nose, thick ginger eyebrows, kind determined face, eyes open, small smile, visible ears. Wearing only a plain simple sleeveless dark brown cloth top and plain simple dark brown cloth shorts reaching mid-thigh, modest, nothing else on the body, and simple plain dark brown leather boots with no laces. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no gloves, mittens, fists, clenched hands, hidden hands, beard, long hair, ponytail, bun, braids, hat, helmet, dress, skirt, belt, apron, makeup, jewellery, slim waist, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```

## female-b (very short hair, bare feet)

```
Single cute stylised dwarf woman character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose: both arms straight and spread about 45 degrees from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build like a dwarf man: big round head about one third of the height, broad shoulders, solid wide body, strong arms, legs a bit longer than a classic stocky dwarf. Very short cropped ginger hair close to the scalp, no beard, round nose, thick ginger eyebrows, kind determined face, eyes open, small smile, visible ears. Wearing only a plain simple sleeveless dark brown cloth top and plain simple dark brown cloth shorts reaching mid-thigh, modest, nothing else, bare feet with simple rounded toes. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no gloves, mittens, fists, clenched hands, hidden hands, beard, long hair, ponytail, bun, braids, hat, helmet, dress, skirt, belt, apron, boots, shoes, makeup, jewellery, slim waist, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```

## Retries

male-a and female-a v1 came back at 1024 px instead of 2048, in a T-pose (arms horizontal),
with fused, blobby fingers: rejected (`*-v1-rejected.png`). Retried once each with the arms
angled down stated outright and `T-pose` excluded; the rest of the prompt is unchanged.

## male-a-v2 (clean-shaven, simple boots, retry)

```
Single cute stylised dwarf man character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose, not a T-pose: both arms straight and angled down about 45 degrees below horizontal, away from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build: big round head about one third of the height, broad shoulders, wide barrel chest, small round belly, thick arms, legs a bit longer than a classic stocky dwarf. Completely bald smooth head, clean-shaven face with no beard and no moustache, big round nose, thick bushy ginger eyebrows, friendly confident face, eyes open, small smile, visible ears. Wearing only plain simple dark brown cloth shorts reaching mid-thigh, nothing else on the body, and simple plain dark brown leather boots with no laces. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no T-pose, arms horizontal, gloves, mittens, fists, clenched hands, hidden hands, beard, moustache, stubble, hair, hat, helmet, shirt, belt, apron, jewellery, tattoos, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```

## female-a-v2 (very short hair, simple boots, retry)

```
Single cute stylised dwarf woman character for a 3D game base model, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading and smooth rounded surfaces, standing in a clean wide A-pose, not a T-pose: both arms straight and angled down about 45 degrees below horizontal, away from the torso with a large clear gap between arms and body, both hands open and bare with five clearly separated straight fingers slightly spread, palms facing forward, thumbs pointing outward, feet apart with a clear gap between the legs. Sturdy dwarf build like a dwarf man: big round head about one third of the height, broad shoulders, solid wide body, strong arms, legs a bit longer than a classic stocky dwarf. Very short cropped ginger hair close to the scalp, no beard, round nose, thick ginger eyebrows, kind determined face, eyes open, small smile, visible ears. Wearing only a plain simple sleeveless dark brown cloth top and plain simple dark brown cloth shorts reaching mid-thigh, modest, nothing else on the body, and simple plain dark brown leather boots with no laces. Warm peach skin, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no T-pose, arms horizontal, gloves, mittens, fists, clenched hands, hidden hands, beard, long hair, ponytail, bun, braids, hat, helmet, dress, skirt, belt, apron, makeup, jewellery, slim waist, tool, weapon, held object, low poly, faceted, polygonal, multiple views, text, scenery, nudity
```
