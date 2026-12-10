# B2 piece concepts for the male_v3 base (Tripo)

Brief (coordinator, 10 Dec 2026): a simple tunic, a full chunky beard and a miner helmet fitted
to `../base-v3/v3-b.png`, in miner-a's vinyl-toy look, bold enough to read at game zoom 24 (dwarf
about 35 px tall). Cap 0.20 USD.

Pipeline (`../ETUDE.md`, "Pipeline modulaire"): first an image-to-image of the base wearing the
pieces, for fit and proportion; then an image-to-image of the pieces alone, from which each piece
is cropped for image-to-model. The cap pays four images at 0.05 USD, so each call carries all
three pieces: two sets, A and B, each with a fit image and a sheet of the pieces alone.

Tunic choice: sleeveless (A) is the recommendation, short cap sleeves (B) the alternative.

- Dig and climb bend the elbows and lift the arms above the head; a sleeve that reaches the
  elbow clips there, and a sleeve over the shoulder stretches when the arm is raised.
- Sleeveless leaves the whole arm to the base skin, so only the torso, hips and upper thighs are
  skinned cloth. Cap sleeves stay above the elbow but still follow the shoulder.
- Hem at mid-thigh with side slits, so the raised knee in climb opens the slit rather than
  pushing through the cloth.

Both images use `banana`, `image-to-image`, 1024 px. Exclusions after `--no`, as in
`../base-v3/prompts.md`. Calls and costs in `manifest.json`.

## fit-a

```
Dress this dwarf in three bold miner pieces, keeping exactly the same body, the same front view, the same smooth 3D vinyl toy style, the same A-pose and the same open bare hands with five separated fingers. 1) A simple sleeveless tunic in one plain muted red cloth: wide armholes leaving the shoulders and whole arms bare, round neck, a thick dark brown leather belt with a brass buckle, hem at mid-thigh with short slits at the sides, soft thick fabric that follows the barrel torso. 2) A full chunky rounded beard in solid ginger, with a big moustache, from the cheeks and chin down to the upper chest only, few big smooth sculpted locks, no thin strands; the ears stay visible. 3) A round miner helmet in polished brass: a dome that covers the top of the bald head down to the brow, a small brim all around, a simple raised ridge, a round headlamp on the front. Big simple shapes and strong contrasting colours that read on a tiny game sprite. Bare feet as before. Plain off-white background, nothing else added. --no sleeves, gloves, mittens, fists, boots, shoes, trousers, eyebrows, hair on the head, apron, cape, backpack, tool, weapon, thin hair strands, T-pose, faceted, low poly, text
```

## fit-b

```
Dress this dwarf in three bold miner pieces, keeping exactly the same body, the same front view, the same smooth 3D vinyl toy style, the same A-pose and the same open bare hands with five separated fingers. 1) A simple tunic with very short cap sleeves in one plain muted teal blue cloth: the sleeves end high on the upper arm, well above the elbows, round neck, a thick dark brown leather belt with a brass buckle, hem at mid-thigh with short slits at the sides, soft thick fabric that follows the barrel torso. 2) A full chunky square beard in solid dark brown, with a big moustache, from the cheeks and chin down to the upper chest only, few big smooth sculpted locks, no thin strands; the ears stay visible. 3) A miner hard hat in bright ochre yellow: a rounded crown that covers the top of the bald head down to the brow, a wide flat brim all around, a raised central ridge, a big round headlamp on the front. Big simple shapes and strong contrasting colours that read on a tiny game sprite. Bare feet as before. Plain off-white background, nothing else added. --no long sleeves, gloves, mittens, fists, boots, shoes, trousers, eyebrows, hair on the head, apron, cape, backpack, tool, weapon, thin hair strands, T-pose, faceted, low poly, text
```

## pieces

The same prompt for both sheets, with `fit-a.png` or `fit-b.png` as input.

```
Using the same three pieces this dwarf wears, make a clean asset sheet of the pieces alone, with no body, no head, no face, no skin and no hands anywhere. Show exactly the same tunic with its belt, exactly the same beard with its moustache and exactly the same helmet with its headlamp, same colours, same shapes, same smooth 3D vinyl toy style. Layout: the helmet alone at top left, the beard alone at top right, the tunic alone in the lower half, each piece fully separate with wide empty space around it, nothing overlapping, nothing cut by the image edge. Each piece in front view, as if worn by an invisible body: the helmet as a solid dome seen from the front with its brim, the beard as one solid sculpted shape with the moustache attached on top, the tunic as a hollow garment keeping its worn shape, armholes and neck opening empty. Same scale for all three pieces as on the dwarf. Plain off-white background, soft even studio light. --no body, person, mannequin, head, face, eyes, nose, skin, hands, arms, legs, feet, hanger, stand, shadows on pieces, extra pieces, tools, text, labels, multiple copies, faceted, low poly
```

## guide-tunic-a

The guide of the retexture test: `../base-v3/v3-b.png` as image[1], `fit-a.png` as image[2], `banana`.

```
Dress the dwarf of image[1] in the tunic that the dwarf of image[2] wears, and nothing else. Keep image[1] exactly: the same body, the same bald head with no hair, no beard, no moustache and no eyebrows, no helmet and no hat, the same face, ears and eyes, the same front view, the same A-pose, the same open bare hands with five separated fingers, the same bare feet, the same smooth 3D vinyl toy style and the same off-white background. The tunic, copied from image[2]: sleeveless, one plain muted red cloth, wide armholes leaving the shoulders' tips and the whole arms bare, round neck, a thick dark brown leather belt with a brass buckle at the waist, hem at mid-thigh with short slits at the sides, soft thick fabric following the barrel torso. The grey underwear does not show. --no beard, moustache, helmet, hat, hair, eyebrows, sleeves, gloves, boots, shoes, trousers, apron, tool, text, T-pose, faceted, low poly
```
