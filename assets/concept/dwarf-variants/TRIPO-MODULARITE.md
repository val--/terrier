# Tripo et le nain modulaire : des pièces qui appartiennent au corps

Note du 10 décembre 2026. Aucun crédit dépensé : lecture des docs officielles, de la doc
embarquée dans `tripo-cli` 0.11.2 et plans `--dry-run` (sans réseau). Elle complète
[ETUDE.md](ETUDE.md), sections « Plan B2 » et « Pièces B2 ».

Statut de chaque affirmation :
- **[doc]** : vérifié dans la doc citée ;
- **[déduit]** : conclu à partir de la doc, non vérifié ;
- **[non testé]** : la doc ne dit rien, seul un essai payant tranchera.

## En bref

- **Le « collé dessus » vient surtout de la texture**, pas de la forme : chaque pièce générée
  seule a son propre style, son propre éclairage cuit et sa propre densité de texels (une texture
  2048 pour un casque de 15 cm contre 2048 pour tout le corps). La forme se règle dans Blender ;
  la texture, Tripo peut la refaire sur **notre** maillage. [déduit]
- **Tripo sait retexturer un maillage que nous avons ajusté nous-mêmes** (`model texture` accepte
  un GLB importé, garde la géométrie, se guide par une image comme `fit-a.png`). C'est le levier
  le moins cher (0,10 USD) pour qu'une pièce ait le même rendu que le corps. [doc]
- **« Générer un nain habillé puis le découper » existe** (`mesh segment` v2 puis `mesh complete`),
  mais rien ne dit que la découpe sépare proprement une tunique d'un torse, ni ce que devient la
  texture des zones bouchées. À tester avant d'y croire. [non testé]
- **Tripo ne sait pas greffer une pièce sur un squelette existant.** Le rig crée toujours son
  propre squelette ; les poids des vêtements se font dans Blender (Data Transfer depuis la base),
  comme prévu. [doc + déduit]

## 1. Ce que Tripo propose

### Génération en pièces et découpe

| Outil | Ce qu'il fait | Prix | Source | Statut |
| --- | --- | --- | --- | --- |
| `generate_parts` (H3.1) | Génère un modèle déjà « en pièces éditables ». Interdit avec texture et PBR (rejet `1004`), et sans effet avec `smart_low_poly` (pas de pièces). Format des pièces (nœuds, noms) non documenté. | +0,20 USD (image non texturée 0,20 → 0,40) | [image-to-model](https://developers.tripo3d.ai/en/docs/generation-image-to-model/standard), `tripo docs --topic commands/generate` | [doc] |
| `mesh segment` v2.0-20260430 | Découpe sémantique d'un modèle existant. Options `segmentation_granularity` simple / balanced / detailed, `split_by_connectivity`, ou `ref_image` (un masque de couleurs, qui remplace les deux autres). Entrée : tâche, fichier ou URL, GLB/FBX/OBJ/STL ≤ 150 Mo. | 0,40 USD | [mesh-segment](https://developers.tripo3d.ai/en/docs/mesh-segment), `commands/process` | [doc] |
| `mesh segment` v1.0 | Retiré le 1er décembre 2026 (400, code 2015). `tripo models` l'affiche encore comme défaut, mais le CLI n'envoie pas de `model` et le serveur prend alors v2.0. Passer `--model v2.0-20260430` explicitement. | | [mesh-segment](https://developers.tripo3d.ai/en/docs/mesh-segment), dry-run | [doc] |
| `mesh complete` | Referme les pièces d'une découpe. `ai_completion` (diffusion, invente la géométrie cachée) ou `quick_cap` (bouche les trous). `part_names` pour ne compléter que certaines pièces (`tripo_part_0`…). N'accepte qu'une tâche de découpe. | IA 0,50 USD, quick cap 0,30 USD | [mesh-complete](https://developers.tripo3d.ai/en/docs/mesh-complete), [prix](https://developers.tripo3d.ai/en/pricing) | [doc] |
| `mesh smartsegment` | Chaîne complète : image → modèle → découpe, ou GLB → découpe, avec un `hint` texte (« tunic, beard, helmet, body »). Sorties : GLB découpé, masque PNG, liste de labels. | modèle 0,55 USD, image 0,85 USD | [mesh-smartsegment](https://developers.tripo3d.ai/en/docs/mesh-smartsegment) | [doc] |
| Mesh edit (P2) | Refait une boîte englobante d'un modèle, guidée par une image. Caché derrière `TRIPO_EXPERIMENTAL_MESH_EDIT=1`, absent de la page de prix. Retouche, pas modularité. | non publié | `dist/commands/mcp-tools.generated.js` (`tripo_mesh_edit`), CHANGELOG 0.11 | [doc] |

- **La texture survit-elle à la découpe ?** Tripo l'affirme, sur son propre blog et sans preuve
  publiée : « Tripo stands out for keeping textures and UV information intact through
  segmentation » ([comparatif Tripo](https://www.tripo3d.ai/blog/ai-3d-model-segmentation-tools),
  lu en extrait de recherche, le site renvoie 403 aux robots). La doc de l'API ne dit rien. [non testé]
- **La zone bouchée par `complete` est-elle texturée ?** La doc ne le dit pas. Le blog Tripo
  conseille de « compléter avant de texturer » ([part-completion-quality-checks](https://www.tripo3d.ai/blog/part-completion-quality-checks),
  extrait). On doit donc s'attendre à retexturer après coup (+0,10 USD). [déduit]
- **Le corps sous la tunique n'existe pas** dans un modèle habillé : c'est une seule surface.
  Après découpe, le « torse » est un trou que `complete` referme en devinant. Pour nous, ce n'est
  pas grave : on garde le corps de male_v3 et on masque la région couverte. [déduit]
- **Rétention de 7 jours** pour réutiliser une tâche par son id. Ensuite il faut réimporter le
  GLB, et l'import le remet à l'échelle (`normalize_scale`, à diviser pour revenir à la taille
  d'origine). [doc : mesh-segment, `commands/process`]

### Texture

- **Retexturer notre propre maillage : oui.** `tripo model texture fichier.glb` importe le fichier,
  garde la géométrie et régénère la texture. Guidage par `texture_prompt` : `{"text": …}`,
  `{"image": …}` ou 2 à 4 vues. Le dry-run sur `male_v3` avec `fit-a.png` passe (`valid: true`).
  Prix : rapide ou standard 0,10 USD, HD 0,20, 8K 0,30.
  [doc : [models-texture](https://developers.tripo3d.ai/en/docs/models-texture), `commands/process`, [prix](https://developers.tripo3d.ai/en/pricing)]
- **Ce qu'on ignore :** si nos UV et la séparation en objets sont gardés, ou si Tripo
  redéplie tout et fusionne. Parade si c'est fusionné : la géométrie est conservée, donc on
  rapatrie la texture sur nos UV par un bake « selected to active » dans Blender. [non testé]
- **`part_names`** permet de ne texturer que certaines pièces d'un modèle découpé.
  [doc : models-texture, outil `tripo_texture`]
- **Même rendu que la base :** la base male_v3 a été texturée en texture v3.5 sans `delight`
  (voir le [manifest](../../characters/dwarf-male-v3/manifest.json)). Le défaut du CLI, v3.0,
  tourne en v3.5 sans delight d'après la doc : il donne donc le même réglage. Garder le PBR coupé
  (défaut du CLI) et le même niveau de qualité que la base. [doc + déduit]
- **Pas d'édition locale de texture par l'API.** La « Magic Brush » (repeindre une zone) n'existe
  que dans Tripo Studio, tout comme le pinceau qui redessine une pièce de découpe
  ([tutoriel Studio](https://www.tripo3d.ai/blog/tripo-studio-tutorial-english), extrait).
  [doc : liste des outils MCP hébergés du CLI, sans équivalent]
- **Zones de couleur :** Tripo ne sort ni ID de matériau ni masque de couleur, sauf le masque PNG
  de `smartsegment`. Pour des teintes propres en jeu, mieux vaut des pièces séparées, chacune
  texturée dans un ton neutre clair et peu saturé (prompt « single flat muted colour, no
  pattern »). Le shader multiplie alors la couleur cible par la luminance, comme pour la base.
  [déduit]

### Rig

- Le rig ajoute **son** squelette à un modèle. Rien ne permet de lier un maillage à un squelette
  fourni. [doc : [animations-rig](https://developers.tripo3d.ai/en/docs/animations-rig)] Le rig
  v3.0 biped `spec=tripo` redonne les mêmes 78 os d'un modèle à l'autre (vérifié sur le mineur et
  male_v3, [manifest](../../characters/dwarf-male-v3/manifest.json)).
- Un modèle **habillé** se gréera d'un bloc : vêtements et corps pondérés ensemble (c'est le cas
  du mineur, barbe et casque sur `Head`). [vérifié sur nos fichiers]
- Ce que deviennent les pièces d'une découpe après un rig (objets séparés ou fusionnés) : la doc
  ne le dit pas. La chaîne `rig → segment` passe en dry-run, ce qui ne prouve rien. [non testé]
- **Conclusion :** pas de rig Tripo pour les pièces. On fait un Data Transfer depuis male_v3 dans
  Blender, ou on pose les pièces rigides sur un `BoneAttachment3D`. [déduit]
- [METATAILOR](https://www.tripo3d.ai/blog/metatailor-x-tripo) (outil tiers, intégration en bêta
  via le DCC Bridge de Studio) promet l'ajustement et la pondération de vêtements Tripo sur
  n'importe quel avatar. Ce n'est qu'une annonce des éditeurs, et le prix n'est pas connu.
  [non testé]

### Limites utiles

- `smart_low_poly` (500 à 20 000 triangles) et `generate_parts` s'excluent l'un l'autre. Des
  pièces générées sont donc denses (Tripo conseille au moins 20 000 faces) et demandent un
  `mesh decimate` (v2 0,30 USD, `part_names` accepté). La doc ne dit pas si la décimation garde la
  séparation en pièces. [doc : generate, [mesh-decimate](https://developers.tripo3d.ai/en/docs/mesh-decimate)]
- **H3.5 Preview** (`v3.5-20261108`) existe dans l'API, mais `tripo-cli` 0.11.2 ne la connaît
  pas (absente de `tripo models`) et refuse les ids inconnus. Il n'a pas de `smart_low_poly`, donc
  il ne nous sert pas. [doc : [h35-model](https://developers.tripo3d.ai/en/docs/h35-model), `tripo models`]
- **Retraits du 1er décembre 2026 :** segment v1.0, texture v2.5 et génération v2.5. [doc : models-and-versions]
- `export_orientation` à la génération n'est pas hérité par les étapes suivantes : à poser
  seulement sur le `convert` final. [doc : `common-errors`]
- Aucun retour communautaire chiffré trouvé sur la séparation vêtements / corps. Les seules
  sources sont les pages de Tripo et des intégrateurs (ComfyUI, Scenario), sans exemples de
  personnages.

## 2. Trois façons de faire, classées

Prix : 1 crédit = 0,01 USD (soldes relevés dans les manifests). Prix lus sur la
[page de prix](https://developers.tripo3d.ai/en/pricing) le 10 décembre 2026.

### 1. Recommandé : forme ajustée dans Blender, texture refaite par Tripo sur l'ensemble

1. Géométrie de la pièce, au choix :
   - pour un vêtement près du corps (tunique), on la tire du corps lui-même : faces du torse de
     male_v3 dupliquées, gonflées (Solidify ou Displace), puis ourlet et fentes ;
   - pour le reste, une pièce Tripo générée seule, ajustée comme prévu (Shrinkwrap).
2. On exporte en A-pose **l'ensemble base + pièce** (statique, sans squelette), et on lance
   `tripo model texture` avec `fit-a.png` en image de guidage.
3. On ne garde que la texture de la pièce (le corps garde la sienne). Si besoin, on la rebake sur
   nos UV.
4. Poids : Data Transfer depuis male_v3 pour les vêtements, un os pour les pièces rigides.

- **Pourquoi ça colle :** même forme que le corps par construction, et une texture peinte en
  contexte, éclairage et style continus à la jointure, densité de texels réglée par nous.
- **Coût par pièce :** 0,10 USD si la forme vient du corps ; 0,40 à 0,50 USD avec une pièce Tripo
  (0,30 pour la générer sans texture, plus la retexture 0,10 ; plus 0,05 pour une image de
  concept).
- **Risques :**
  - la projection de l'image sur un maillage importé (alignement face / dos, côtés inventés) ;
  - les UV et les objets peut-être refondus (parade : le bake) ;
  - la remise à l'échelle de l'import (`normalize_scale`) ;
  - un corps retexturé inutilement à chaque passe (ce n'est que du temps de calcul).

### 2. Habiller puis découper : un seul modèle habillé, découpé en pièces

1. Image-to-model H3.1 `smart_low_poly` depuis `fit-a.png` (le nain déjà habillé, issu de
   v3-b) : 0,40 USD.
2. `mesh segment --model v2.0-20260430`, avec un `ref_image` (masque de couleurs peint sur
   `fit-a.png` : corps, tunique, barbe, casque) pour imposer les frontières : 0,40 USD.
3. `mesh complete --completion-mode quick_cap` sur les pièces seulement : 0,30 USD (0,50 en IA).
4. On jette le corps découpé et on ajuste tunique, barbe et casque sur male_v3, comme en 1.

- **Pourquoi ça colle :** les trois pièces sortent d'une même génération (même atlas, même
  lumière, positions et proportions justes entre elles).
- **Coût :** 1,10 à 1,30 USD par tenue de 3 pièces, soit environ 0,40 USD par pièce, plus 0,05
  d'image.
  - Variante `generate_parts` + `decimate` + `texture` : 0,40 + 0,30 + 0,10 = 0,80 USD par tenue,
    mais avec des pièces denses et une séparation après décimation inconnue.
- **Risques :**
  - la découpe d'une surface unique suit les arêtes du low poly : bords en escalier, tunique sans
    épaisseur ;
  - la texture et la complétion sont [non testé] ;
  - les pièces épousent le corps du modèle habillé, pas celui de male_v3 : il faut quand même les
    ajuster ;
  - c'est le plus cher.

### 3. Le plan actuel, renforcé : pièces générées seules, ajustées dans Blender

C'est le pipeline d'[ETUDE.md](ETUDE.md) (« Pipeline modulaire »), avec quatre parades contre le
« collé dessus » :

- générer les pièces dans un ton neutre (teinte au shader), avec les mêmes réglages de texture que
  la base ;
- ramener la texture de chaque pièce à la densité de texels du corps (une pièce 6 fois plus petite
  que le corps garde environ 1/6 de 2048 px de côté, soit 256 à 512 px) ;
- cuire dans Blender une occlusion de contact là où la pièce touche le corps ;
- masquer la région du corps couverte, pour qu'aucune peau ne perce.

- **Coût :** 0,45 USD par pièce (image 0,05 + modèle 0,40).
- **Risques :** décalage de style entre pièces et corps, seulement atténué ; c'est la crainte de
  départ. Bien adapté aux pièces rigides (casque, barbe), dont la jointure est petite.

**Bon mélange :** la voie 1 pour les vêtements, la voie 3 pour le casque et la barbe, et en option
une passe de texture de la voie 1 sur le casque et la barbe s'ils détonnent (0,10 USD chacun).

## 3. Prochaine étape et test minimal

**Ce qu'on ne sait pas, et qui décide de tout :** une retexture Tripo d'un maillage ajusté par nous
donne-t-elle une pièce du même style que le corps, en gardant la géométrie (et si possible les UV
et les objets) ?

**Test proposé (à ne lancer qu'après accord) : 0,10 USD (10 crédits).**

1. Dans Blender (gratuit) : une tunique sans manches tirée du torse de male_v3 (dupliquer,
   Solidify, ourlet), en A-pose, exportée en un GLB avec le corps, sans squelette.
2. Planifier puis lancer :

   ```sh
   tripo model texture out/tunic-test/base_plus_tunic.glb \
     -p 'texture_prompt={"image":"./assets/concept/dwarf-variants/pieces-v1/fit-a.png"}' \
     -p pbr=false --json        # d'abord avec --dry-run (déjà valide hors ligne)
   ```

3. Regarder :
   - la géométrie est-elle identique (nombre de sommets, `normalize_scale`) ?
   - les deux objets et nos UV sont-ils gardés ?
   - la tunique est-elle rouge sourd comme dans `fit-a`, sans peau peinte dessus ?
   - la jointure cou / bras ressemble-t-elle à une seule figurine ?
   Rendu au zoom du jeu, à côté d'une tunique de la voie 3.

**Si c'est bon :** voie 1 pour tous les vêtements. Le budget de B2 (1,35 USD prévu) baisse.

**Si c'est raté :** le second test utile coûte 0,40 USD : `mesh segment --model v2.0-20260430` sur la
tâche du mineur habillé `75c87484-4261-4254-86fa-036ab5515afc` (même style, encore dans les 7 jours
de rétention jusqu'au 16 décembre environ ; ensuite il faut réimporter `model.glb`). Il dit, sans
rien générer, si Tripo sépare barbe, casque et tunique du corps en gardant la texture. Il tranche
pour ou contre la voie 2.

Budget : il reste environ 2,00 USD sous le plafond de 5 USD (2,20 d'après ETUDE.md, moins
0,20 pour les concepts B2). [déduit des manifests, solde non relu]

## Sources

- Doc embarquée de `tripo-cli` 0.11.2 : `tripo docs --llm`, `--topic commands/generate`,
  `commands/process`, `commands/make`, `common-errors`, `examples/game-asset`,
  `examples/animation` ; `tripo models` ; descriptions des outils MCP hébergés dans
  `…/node_modules/tripo-cli/dist/commands/mcp-tools.generated.js`.
- Dry-runs du 10 décembre 2026 (aucun réseau) : habillé + segment v2 + complete, `generate_parts`
  (40 crédits estimés), `generate_parts` + `smart_low_poly` (refusé), `model texture` sur
  male_v3 guidé par `fit-a.png` (valide).
- Docs officielles lues le 10 décembre 2026 : [prix](https://developers.tripo3d.ai/en/pricing),
  [modèles](https://developers.tripo3d.ai/en/docs/models-and-versions),
  [image-to-model](https://developers.tripo3d.ai/en/docs/generation-image-to-model/standard),
  [H3.5](https://developers.tripo3d.ai/en/docs/h35-model),
  [segment](https://developers.tripo3d.ai/en/docs/mesh-segment),
  [complete](https://developers.tripo3d.ai/en/docs/mesh-complete),
  [smartsegment](https://developers.tripo3d.ai/en/docs/mesh-smartsegment),
  [texture](https://developers.tripo3d.ai/en/docs/models-texture),
  [rig](https://developers.tripo3d.ai/en/docs/animations-rig),
  [decimate](https://developers.tripo3d.ai/en/docs/mesh-decimate).
- Blog et Studio Tripo (403 aux robots, lus seulement en extraits de recherche, ce sont des
  affirmations de l'éditeur) : [comparatif segmentation](https://www.tripo3d.ai/blog/ai-3d-model-segmentation-tools),
  [contrôle de la complétion](https://www.tripo3d.ai/blog/part-completion-quality-checks),
  [tutoriel Studio](https://www.tripo3d.ai/blog/tripo-studio-tutorial-english),
  [METATAILOR x Tripo](https://www.tripo3d.ai/blog/metatailor-x-tripo).
- Intégrateurs : [nœud ComfyUI Mesh Complete](https://docs.comfy.org/built-in-nodes/TripoMeshCompleteNode)
  (rétention de 7 jours depuis le 1er décembre 2026, sortie GLB sans précision sur la texture),
  [Scenario](https://www.scenario.com/blog/tripo-segmentation-3d-mesh-editable-parts-scenario).
