# Dwarf concept prompts (Tripo text-to-image)

Endpoint: `POST https://openapi.tripo3d.ai/v3/generation/text-to-image`
Model: `seedream_v4`, size `2048x2048`, `output_format=png`, `watermark=false`
Price per call (Tripo pricing page, 2026-12-09): 0.05 USD (5 credits, 1 credit = 0.01 USD).
There is no negative-prompt field; exclusions go after `--no` at the end of the prompt.

Shared hard requirements: single character, full body, front view, plain neutral
background, A-pose (arms away from body, legs apart), empty hands, short beard
clear of the arms, legs a bit longer than a classic stocky dwarf, big readable
head and hat, flat bright colours, few details.

## A - toy-like, closest to the placeholder

```
Character concept art of a cute stylised fantasy dwarf for a low-poly 3D game, single character, full body, front view, standing in a clean symmetrical A-pose with both arms held straight out and angled down about 45 degrees away from the body, open empty hands, legs apart, feet flat. Chunky toy-like proportions: big round head about one third of the height, tall red pointed hat, short rounded white beard ending at the chest and clear of the arms, small round nose, simple dot eyes. Blue tunic with a brown belt, blue trousers, legs slightly longer than a classic stocky dwarf, brown boots. Flat bright colours, very few details, smooth simple rounded shapes, soft even lighting, plain light grey background. --no tool, weapon, pickaxe, axe, hammer, object in hands, multiple characters, text, scenery, floor shadow, busy background
```

## B - vinyl figure, soft shading

```
Single cute dwarf character, full body, front orthographic view, 3D vinyl toy style with soft clay shading, standing in a neutral A-pose: arms straight and spread about 40 degrees from the torso, palms facing down, hands empty, feet shoulder-width apart. Large head with a bright red conical hat that flops slightly, short bushy white beard trimmed at the collarbone, rosy cheeks. Sky-blue tunic, darker navy trousers, thick brown belt and brown boots, legs a little longer than a typical dwarf. Bold readable silhouette, flat saturated colours, minimal texture detail, plain off-white seamless studio background. --no tool, weapon, pickaxe, held object, cape, multiple views, text, scenery
```

## C - flat colour game sprite style

```
Front view full body character sheet of one chubby cartoon dwarf for an isometric colony sim game, readable at small size, A-pose with arms angled down and away from the body and legs apart, empty open hands. Huge red pointed hat with a white rim, short white beard ending above the belly and not touching the arms, big nose, tiny eyes. Bright royal blue tunic, yellow belt buckle, grey trousers, legs slightly longer than usual for a dwarf, dark brown boots. Flat cel-shaded colours, thick clean shapes, no fine detail, no outlines, plain flat neutral grey background. --no tool, weapon, pickaxe, held item, shield, multiple characters, text, landscape, gradient background
```

## B v2 - final (regenerated: v1 had arms close to the body, short legs, feet together)

```
Single cute dwarf character, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading, standing in a wide neutral A-pose: both arms straight and spread about 50 degrees from the torso, hands far from the hips with a large clear gap between arms and body, palms facing down, hands empty, feet wide apart with a clear gap between the legs. Proportions: large head with a bright red conical hat, short white beard trimmed at the collarbone, rosy cheeks; legs noticeably longer than a typical stocky dwarf, about one third of total height. Sky-blue tunic, darker navy trousers, thick brown belt and brown boots. Bold readable silhouette, flat saturated colours, smooth surfaces, minimal texture detail, plain off-white seamless studio background. --no tool, weapon, pickaxe, held object, pouch, cape, multiple views, text, scenery, clay texture
```

## C v2 - final (regenerated: v1 was a three-quarter view, asymmetric, hat over the eyes)

```
Front view full body character sheet of one chubby cartoon dwarf for an isometric colony sim game, readable at small size. The dwarf faces the camera directly, perfectly symmetrical straight-on front view, head not turned, both eyes visible below the hat brim. Clean A-pose: both arms straight and angled down about 45 degrees away from the body with a clear gap between arms and torso, empty open hands, legs apart with a clear gap between the boots, legs slightly longer than usual for a dwarf. Big red pointed hat with a white rim, short white beard ending at the chest and not touching the arms, round nose, simple dot eyes. Bright royal blue tunic, brown belt with yellow buckle, grey trousers, dark brown boots. Flat cel-shaded colours, two tones per colour at most, thick clean simple shapes, no fine detail, no laces, no outlines, plain flat neutral grey background. --no tool, weapon, pickaxe, held item, shield, three-quarter view, turned head, multiple characters, text, landscape, gradient background
```

# Miner direction

First set read as garden gnomes (pointed red hat, rosy cheeks). This set aims at a
Dwarf Fortress-style miner: helmet, hood or leather cap; full beard ending above the
belt; work clothes; colours chosen to contrast with green grass and blue-grey rock.
Same model and parameters as above. No regeneration was needed.

## Miner A - brass dome helmet, ginger beard, red tunic (vinyl toy)

```
Single cute stylised dwarf miner character, full body, front orthographic view, perfectly symmetrical, 3D vinyl toy style with soft smooth shading, standing in a wide neutral A-pose: both arms straight and spread about 50 degrees from the torso, hands far from the hips with a large clear gap between arms and body, hands empty with brown leather work gloves, feet wide apart with a clear gap between the legs. Sturdy dwarven miner in the spirit of Dwarf Fortress: very broad shoulders, wide barrel chest, big head about one third of the height. Rounded polished brass miner's dome helmet with a short brim, smooth with nothing attached on top. Big full bushy bright orange-ginger beard covering the chest and ending above the belt, kept inside the shoulder line and clear of the arms. Thick bushy eyebrows, determined but friendly face, small confident smile. Deep red work tunic, brown leather apron, thick dark brown belt with a plain square buckle, charcoal trousers, legs noticeably longer than a typical stocky dwarf, heavy dark brown boots. Bold readable silhouette, few large shapes, flat saturated colours, smooth surfaces, minimal texture detail, plain off-white seamless studio background. --no pointed hat, conical hat, gnome, garden gnome, rosy cheeks, santa, lamp, candle, headlamp, horns, tool, pickaxe, weapon, held object, backpack, pouch, braids, cape, multiple views, text, scenery
```

## Miner B - mustard hood, black beard, orange tunic, bare forearms

```
Single cute chunky dwarf miner character, full body, front orthographic view, perfectly symmetrical straight-on, stylised 3D game character with smooth simple shapes and soft even lighting, standing in a clean A-pose: both arms straight and angled down about 45 degrees away from the body with a wide clear gap between arms and torso, bare muscular forearms, open empty hands, legs apart with a clear gap between the boots. Fortress miner dwarf: very wide shoulders, stocky powerful build, big head. Smooth mustard-yellow hood pulled up over the head, rounded at the top and hugging the head, forming a short cowl over the shoulders, face fully visible. Big full jet-black beard, wide and blocky, covering the chest and ending above the belt, staying within the shoulders and well clear of the arms. Heavy black eyebrows, determined steady gaze, friendly slight smile. Burnt-orange work tunic with rolled-up sleeves, short dark brown leather apron, thick black belt, slate trousers, legs slightly longer than a typical stocky dwarf, heavy black boots. Flat bright colours, two tones per colour at most, few large shapes, no fine detail, plain flat light grey background. --no pointed hat, conical hood tip, gnome, garden gnome, rosy cheeks, santa, lamp, candle, tool, pickaxe, weapon, held object, backpack, pouch, braids, cape, multiple views, three-quarter view, text, scenery
```

## Miner C - leather cap, chestnut beard, purple quilted tunic

```
Single cute stylised dwarf miner character for an isometric colony sim game, full body, front orthographic view, perfectly symmetrical, soft-shaded 3D toy figure with smooth rounded surfaces, standing in a wide neutral A-pose: both arms straight and spread about 45 degrees from the torso with a large clear gap between arms and body, hands empty in thick tan leather gloves, feet wide apart with a clear gap between the legs. Tough fortress miner dwarf: broad square shoulders, wide sturdy body, big head about one third of the height. Snug rounded dark brown leather cap with short ear flaps, close to the head, no peak. Big full chestnut-brown beard, squared off at the bottom, covering the chest and ending above the belt, kept inside the shoulder line and clear of the arms. Thick eyebrows, determined but kind face, small smile. Royal purple quilted work tunic, tan leather apron, very thick brown belt with a large plain buckle, dark grey trousers, legs noticeably longer than a typical stocky dwarf, heavy dark brown boots with thick soles. Bold readable silhouette, flat saturated colours, few large shapes, minimal texture detail, plain off-white seamless studio background. --no pointed hat, conical hat, gnome, garden gnome, rosy cheeks, santa, lamp, candle, goggles, tool, pickaxe, weapon, held object, backpack, pouch, braids, cape, multiple views, text, scenery
```
