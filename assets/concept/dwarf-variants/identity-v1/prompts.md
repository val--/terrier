# Identity concepts for the male_v3 base: hairstyles and facial hair (Tripo)

Brief (coordinator, 10 Dec 2026): four hairstyles (sheet H) and four facial-hair pieces (sheet
B) for `../base-v3/v3-b.png`, in a neutral colour the creator's tint can turn black, ginger,
blond or white, chunky vinyl-toy shapes that read at game zoom. The user picks before any 3D
spend. Cap 1.10 USD for the whole job (concepts, then one image-to-model per sheet).

Both sheets are `banana` image-to-image from v3-b, 1024 px, 0.05 USD each, so the heads keep
v3-b's face, skull and scale. They show the pieces worn, for choosing. Once the user has picked,
a second image-to-image per sheet shows the chosen pieces alone (no head), as the input of
image-to-model, as for the B2 pieces (`../pieces-v1/prompts.md`).

Colour: one light warm grey, like unpainted clay, with clear shading. The creator scales each
channel of the chosen colour by the texel over the zone's mean (`README.md`, colour zones), so a
grey texture keeps its shading under any hair colour; `tint-test.png` checks this on the sheet.

Hair layout: three-quarter view, so the length down the back shows. Ears stay visible (the
long cuts fall behind them), so the rigid fit on `Head` has the ear as a landmark. Braids and
long hair hang down the back, not over the chest, where the beard and the arms in dig already
crowd.

## sheet-h

```
Make a character sheet of four head-and-shoulders busts of this same dwarf, arranged two by two, each bust well separated from the others with wide empty space, nothing overlapping and nothing cut by the image edge. Keep exactly his face, eyes, nose, ears, bald skull shape, skin and the same smooth 3D vinyl toy style, all four at the same scale, each in three-quarter view turned to his right so the side and back of the hair show. Give each bust a different chunky dwarf hairstyle made of a few big smooth sculpted locks, no thin strands: 1) top left, a short thick crop close to the skull, 2) top right, long flowing hair swept back from the forehead, falling behind the ears and down the back to the shoulder blades, 3) bottom left, hair pulled back into two thick chunky braids hanging behind the ears down the upper back, 4) bottom right, shaved sides with a big round topknot bun on the crown. All four hairstyles in the same one neutral light warm grey, like unpainted clay, with clear soft shading. The ears stay visible on every bust. No beard, no moustache, no eyebrows. Plain off-white background, soft even studio light. --no beard, moustache, eyebrows, hat, helmet, clothes, jewellery, beads, coloured hair, thin hair strands, text, labels, faceted, low poly
```

## sheet-b

```
Make a character sheet of four busts of this same dwarf, from the top of the head down to the belly, arranged two by two, each bust well separated from the others with wide empty space, nothing overlapping and nothing cut by the image edge. Keep exactly his face, eyes, nose, ears, bald head, skin, bare barrel chest and the same smooth 3D vinyl toy style, all four at the same scale, in front view. Give each bust a different chunky facial hair piece made of a few big smooth sculpted locks, no thin strands: 1) top left, a short full beard with a moustache, close to the jaw, down to the top of the neck, 2) top right, a long beard with a moustache, gathered into one thick chunky braid down to the middle of the chest, 3) bottom left, a full beard with a moustache that splits at the chin into two thick rounded points down to the upper chest, 4) bottom right, a big handlebar moustache alone with its ends curled up, no beard, the chin bare. All four in the same one neutral light warm grey, like unpainted clay, with clear soft shading. The mouth stays visible under each moustache. No hair on the head, no eyebrows. Plain off-white background, soft even studio light. --no hair on the head, eyebrows, hat, helmet, clothes, jewellery, beads, rings, coloured hair, thin hair strands, text, labels, faceted, low poly
```

## sheet-h2

Retry of sheet-h: it gave the long cut a full beard, hung the braids over the chest and added
eyebrows to all four.

```
Make a character sheet of four head-and-shoulders busts of this same dwarf, arranged two by two, each bust well separated from the others with wide empty space, nothing overlapping and nothing cut by the image edge. Keep his face exactly as it is: the same eyes, nose, mouth and ears, no eyebrows at all (smooth bare brow ridge), cheeks, jaw and chin clean shaven bare peach skin, the same skin colour and the same smooth 3D vinyl toy style. All four at the same scale, each in three-quarter view turned to his right so the side and back of the head show. Only the hair on top of the head changes, a different chunky dwarf hairstyle on each, made of a few big smooth sculpted locks with smooth surfaces, no thin strands: 1) top left, a short thick crop close to the skull, 2) top right, long flowing hair swept back from the forehead, tucked behind the ears and falling down his back to the shoulder blades, 3) bottom left, hair pulled back into two thick chunky braids that hang down his back behind the shoulders, not in front, 4) bottom right, shaved sides with a big round topknot bun on the crown. Every hairstyle in the same one neutral light warm grey, like unpainted clay, with clear soft shading; the skin stays peach. The ears stay visible on every bust. Plain off-white background, soft even studio light. --no beard, moustache, stubble, sideburns, eyebrows, braids in front, hat, helmet, clothes, jewellery, beads, coloured hair, thin hair strands, text, labels, faceted, low poly
```

## sheet-b2

Retry of sheet-b: it greyed the skin too, gave the handlebar a full beard, added eyebrows and
drew thin strands.

```
Make a character sheet of four busts of this same dwarf, head and shoulders, arranged two by two, each bust well separated from the others with wide empty space, nothing overlapping and nothing cut by the image edge. Keep his face exactly as it is: the same eyes, nose, mouth and ears, bald head, no eyebrows at all (smooth bare brow ridge), the same peach skin colour and the same smooth 3D vinyl toy style. All four at the same scale, in front view. Only the facial hair changes, a different chunky piece on each, made of a few big smooth sculpted locks with smooth surfaces like a vinyl toy, no thin strands, no strand lines: 1) top left, a short full beard with a moustache, close to the jaw, down to the top of the neck, 2) top right, a long beard with a moustache, gathered into one thick chunky braid down onto the chest, 3) bottom left, a full beard with a moustache that splits at the chin into two thick rounded points down onto the upper chest, 4) bottom right, a big handlebar moustache with its ends curled up and nothing else: cheeks, jaw and chin clean shaven bare peach skin. Every facial hair piece in the same one neutral light warm grey, like unpainted clay, with clear soft shading; the skin, head and shoulders stay peach. The mouth stays visible under each moustache. Plain off-white background, soft even studio light. --no grey skin, hair on the head, eyebrows, stubble, beard on the moustache-only bust, hat, helmet, clothes, jewellery, beads, rings, coloured hair, thin hair strands, strand lines, text, labels, faceted, low poly
```

## braids-back

The user approved sheet-h2 except the braids, which must fall down the back. Input `sheet-h2.png`;
only its bottom-left quarter is kept, pasted over sheet-h2's (`sheet-h3.png`), so the other three
cuts stay exactly as approved and one image still carries all four hair pieces.

```
Change only the bottom-left bust of this sheet; the other three busts stay exactly as they are, same place, same size. On the bottom-left bust, show the same dwarf seen from the side in profile, facing right, at the same size, with the same hairstyle pulled back into two thick chunky braids, but both braids now hang straight down the middle of his back, behind his neck and shoulders, nothing in front of the shoulders or on the chest. The braids are clearly visible down his back from this side view. Same neutral light warm grey hair like unpainted clay with clear soft shading, same peach skin, ear visible, same smooth 3D vinyl toy style, few big smooth sculpted locks, no thin strands. Plain off-white background. --no braids in front, braids on the chest, beard, moustache, hat, clothes, jewellery, beads, coloured hair, thin hair strands, text, labels, faceted, low poly
```
