# Étude : des nains variés à partir d'un ou deux modèles

Étude du 9 décembre 2026, avec sondes gratuites et images de concept. Rien n'a été généré en 3D,
et rien n'est encore branché dans le jeu.

## En bref

- **Pour avoir 2 nains bien distincts à l'écran, il n'y a rien à acheter.** Il suffit de recolorer
  le nain actuel (barbe, tunique, peau), avec des masques tirés automatiquement de sa texture, et
  d'ajouter au besoin un couvre-chef rigide sur l'os `Head`. Au zoom du jeu, une barbe rousse avec
  une tunique rouge et une barbe noire avec une tunique bleue se distinguent tout de suite
  ([lineup_zoom12](probes/lineup_zoom12.png)).
- **Pour une foule :** une seule base « nue » (chauve, imberbe, vêtements près du corps en
  aplats), un seul squelette, et par-dessus des couleurs, des pièces rigides sur les os (barbes,
  coiffures, couvre-chefs, sacs) et une silhouette légèrement modulée par les os. Comptez environ
  2,5 USD de génération 3D, sous le plafond.
- **Les échelles d'os ne servent qu'en finesse.** À ±10-15 %, elles ne se voient presque pas,
  même de près. Au-delà, les jambes faussent la marche (les pieds glissent si on ne corrige pas la
  vitesse) et les escalades (les mains entrent dans le rebord ou flottent au-dessus).

## Options à choisir (recommandation en premier)

1. **Recommandé : une base partagée + pièces.** Il faut générer une base chauve et imberbe,
   aux vêtements unis, puis la gréer et la retargeter une fois (0,85 USD). On reconstruit les clips
   avec `build_dwarf.py`, on dérive les masques de couleur, et on génère 2 ou 3 pièces organiques
   (barbes, chignon) à 0,40 USD pièce. Les pièces simples (chapeaux, sacs) se modélisent à la main
   ou en primitives. Une femme, c'est alors la même base, sans barbe et avec un chignon (ou une
   barbe tressée). Total d'environ 2,10 à 2,50 USD.
2. **Deux bases (homme, femme).** Les visages sont plus typés, mais tout est doublé : rig,
   retarget, reconstruction des clips, ajustement de chaque pièce sur chaque tête. Total d'environ
   2,95 à 3,35 USD, donc au ras du plafond, sans marge pour refaire.
3. **Garder le nain actuel comme seule base.** Couleurs et couvre-chefs par-dessus le casque, pour
   0 USD. En revanche, tous les nains restent casqués et portent la même barbe en forme : la
   variété plafonne vite. C'est la bonne étape immédiate (le 2e nain), pas la cible.

Pour l'apparence des femmes, je ne tranche pas. Trois options, toutes compatibles avec l'option 1 :

- F1 : imberbe, avec un chignon ([base-female-a](base-female-a.png)) ;
- F2 : une barbe courte tressée, à la Dwarf Fortress ([base-female-b](base-female-b.png)) ;
- F3 : selon le nain, la barbe étant de toute façon une pièce facultative.

## 1. Les bases

- **Comment les générer.** Image-to-image `banana` à partir de `miner-a.png` : le style est
  conservé, le visage et les proportions aussi, et l'image coûte 0,05 USD. Le prompt demande la
  même pose en A et le même cadrage, rien sur le crâne, la mâchoire ou le cou (pour que casque,
  cheveux et barbe soient des pièces), des vêtements près du corps en quelques zones d'une seule
  couleur nette (pour que les masques se dérivent facilement), et les mains nues. Les prompts sont
  dans [prompts.md](prompts.md).
- **Une base ou deux ?** Dans les trois images, homme et femmes ont le même corps : même carrure,
  mêmes jambes, mêmes vêtements. Tout se joue sur la tête (cheveux, barbe, visage un peu plus
  doux). Une base partagée suffit donc pour le corps. Ce qu'elle ne donne pas, c'est un visage
  différent, puisqu'il est cuit dans la texture.
- **Avant de passer en 3D**, il faut refaire la base retenue en « chauve, **imberbe**, yeux
  ouverts ». `base-male.png` a les yeux fermés et garde une barbe courte cuite dans la texture.

## 2. Partager le squelette

**Vérifié** (sur les fichiers du dépôt) :

- Le rig Tripo actuel compte 78 joints (`BoneRoot`, `Hip`, …, doigts, os de torsion). Les noms
  et la hiérarchie sont identiques dans `03-rig` et dans `04-retarget`, et `dwarf.glb` y ajoute
  `R_Tool` (79 os).
- Seuls 32 os portent du poids (au-delà de 0,05). Les os de torsion, `NeckTwist*`, `FacialBone`, les yeux et
  `R_Hand` n'en portent aucun. `Head` porte 1 385 des 3 328 sommets, soit toute la tête avec le
  casque et la barbe : la barbe actuelle est déjà rigide sur la tête. Aucun os ne pilote le nez
  ni le visage.
- Tous les clips de `dwarf.glb` ont des pistes de translation, de rotation et d'échelle pour les
  79 os.
- La doc Tripo dit seulement : `spec=tripo` donne le « Tripo native bone naming », et les presets
  de retarget dépendent du modèle et du type de rig.

**Déduit, non vérifié :**

- Un 2e rig `v3.0 biped spec=tripo` donnerait les mêmes 78 noms et la même hiérarchie (squelette
  gabarit). En revanche, les positions des joints seraient recalées sur le nouveau maillage, donc
  la pose de repos serait différente. Pour vérifier, il faut un rig (0,25 USD) : à faire sur la
  prochaine base.
- **Ce qui casse d'un corps à l'autre :**
  - idle et walk : Tripo les retargete pour chaque rig (0,20 USD les deux). Rejouer directement les
    clips d'un corps sur un autre imposerait les longueurs d'os du premier, puisque les
    translations sont clées sur tous les os. Il faudrait enlever ces translations (sauf `Hip`) ou
    passer par le retarget de Godot ; rien de cela n'est testé.
  - dig, climb et ramps : on les reconstruit par corps avec `build_dwarf.py`. Les cibles sont
    surtout relatives à la première pose d'idle, mais certaines constantes sont réglées sur ce
    corps : le seuil `v.co.y < -0.33` de `fist_frame`, la trajectoire des hanches et `grab` à 0,435
    dans `climb_up_keys`, les cibles de pieds, les foulées des rampes (0,30 / 0,28), et les seuils
    0,33 / 0,52 de `check_dwarf.py`. Il faut s'attendre à des ratés d'IK et à du réglage.
  - La correction de l'avant-bras droit est calculée sur le défaut de ce rig (`R_Hand` comparé au
    miroir de `L_Hand`). Sur un rig sain, elle tomberait vers 0°, mais elle suppose que le côté
    gauche est juste : il faut la conditionner à un angle minimal (le README le signale déjà).
  - `FootPlacement` (`feet.rs`, alors `foot_placement.gd`) est générique (noms d'os, longueurs lues sur la pose) : rien à changer.
- **Ce que deviendrait `build_dwarf.py`** : un paramètre « corps » (source, GLB et
  `dwarf_clips.json` propres à chaque corps), des constantes mesurées sur le squelette plutôt que
  codées en dur, et `check_dwarf.py` lancé pour chaque corps. `dwarf_view.gd` chargerait la paire
  GLB / clips du corps. Comptez environ une journée, plus le réglage par corps. **Avec une seule
  base, rien de tout cela n'est nécessaire.**

## 3. Les couches de variation

| Couche | Mécanisme | Coût | Risques | Tient sur tous les clips ? |
| --- | --- | --- | --- | --- |
| (a) Couleurs | Shader : masques R barbe/cheveux, G tunique, B peau ; couleur cible × luminance du texel / luminance moyenne de la zone (le modelé est gardé) | 0 USD, environ ½ jour | Fuites des masques | Oui, c'est de la texture (vérifié) |
| (b) Pièces rigides | `BoneAttachment3D` sur `Head` (capuche, chapeau, barbe, chignon) ou `Spine02` (sac) | 0 USD en primitives ; 0,40 USD la pièce Tripo | Pièce longue qui pend : elle traverse le torse quand la tête bascule | Oui pour capuche, chapeau et sac (vérifié visuellement) |
| (c) Silhouette par les os | `SkeletonModifier3D` après le clip, avant le pied au sol : échelle uniforme d'un os avec compensation des enfants, longueur d'un os, jambes avec hanches abaissées | 0 USD | Marche et escalades faussées si les jambes changent | Voir les mesures ci-dessous |
| (d) Vêtements ou cheveux skinnés | Transfert de poids dans Blender (modificateur Data Transfer depuis le corps) | Faible côté script ; élevé pour l'ajustement | Le vêtement doit épouser la base ; interpénétrations en accroupi | Non testé ; à remettre à plus tard |

- **(a) Masques tirés de la texture ?** Oui, à environ 90 %, sans peinture
  ([tools/blender/probe_regions.py](../../../tools/blender/probe_regions.py), par teinte,
  saturation et valeur). La barbe couvre 11 % de la texture, la tunique 13 %, la peau 3 % ; le
  casque en laiton est exclu de la peau par sa teinte. Fuites visibles : des mèches orange dans les
  barbes noire et blanche, une bande rose sur la manche près du coude, une partie des cheveux de
  dos ([colours](probes/colours.png)). Un passage de retouche (peinture 3D dans Blender, ou un vote
  par face) les corrige. Sur une base aux aplats nets, la séparation sera plus simple. Côté rendu,
  le shader pourra passer en `instance uniform` pour garder un seul matériau.
- **(b)** Quelle que soit l'animation, la barbe actuelle suit déjà rigidement `Head`, donc une
  barbe-pièce se comportera pareil. Une capuche à pèlerine ou une barbe très longue devra être
  skinnée par transfert de poids, comme en (d).
- **(c) Pas de nez :** aucun os n'est pondéré sur le visage. Les écarts de ±10-15 % ne se voient
  pas au zoom du jeu ; la tête et le ventre se voient à partir de +20-25 %.
- **(d)** À reporter tant que la base n'est pas choisie. L'exception, ce sont les pièces qui
  touchent le torse (barbe longue, pèlerine), où le transfert de poids est le bon outil.
- **Tripo peut-il générer une pièce seule ? (déduit)** Oui, en image-to-model H3.1 avec
  `smart_low_poly` et `face_limit` entre 500 et 1 500, à partir d'un recadrage de planche ou d'une
  image dédiée. Prix : 0,30 USD texturé + 0,10 USD pour le smart low poly = 0,40 USD (page de prix
  Tripo). La pièce arrive normalisée à environ 1 unité (le nain sortait à 0,97) et tournée vers +X :
  il faut l'ajuster une fois à la main (échelle et position), puis la garder. Chaque pièce a sa
  propre texture, donc un appel de dessin en plus par pièce visible. `generate_parts` ne produit
  pas de pièces avec `smart_low_poly` ni avec texture (doc Tripo) : à écarter.

## Résultats des sondes

Sondes (supprimées le 2 janvier 2027, voir l'historique git) : `godot/probes/variants.tscn`, `variants.gd`,
`body_shape.gd`, `variant_body.gdshader` ; reste `dwarf_regions.png`, dont se sert le créateur (produit par `tools/blender/probe_regions.py`). Le jeu, `main.tscn` et les
clips ne sont pas touchés (fichiers de `godot/` vérifiés inchangés). Rendu d'alors, sous xvfb :
`tools/xvfb-godot --path godot res://probes/variants.tscn -- --out="$PWD/out/variants"`.

Les planches sont dans `out/variants/` (ignoré par git) et copiées dans [probes/](probes/). Dans
chaque planche de clip, les rangées sont : 1 l'original ; 2 brun, trapu, capuche ; 3 noir,
costaud, sac ; 4 blanc, élancé, chapeau.

- [colours](probes/colours.png) : les 4 colorations de face, de trois-quarts et de dos.
- [clip_idle](probes/clip_idle.png), [clip_walk](probes/clip_walk.png),
  [clip_dig](probes/clip_dig.png), [clip_climb_up](probes/clip_climb_up.png).
- [lineup_zoom8](probes/lineup_zoom8.png), [lineup_zoom12](probes/lineup_zoom12.png) : les 4 nains
  au zoom du jeu (repos, marche, coup).
- [metrics.json](probes/metrics.json), mesures par variante :

| Variante | Marche (m/s, clip à 1×) | Semelle au repos | Poing au rebord (climb, image 30) | Glissement des pieds plantés (climb) |
| --- | --- | --- | --- | --- |
| original | 0,409 | 2,2 cm | +6,7 cm | 0 cm |
| trapu (jambes ×0,8, ventre ×1,25, tête ×1,2) | 0,335 (−18 %) | 1,9 cm | +0,9 cm (le poing rentre dans le rebord) | 3,9 / 6,3 cm |
| costaud (épaules, bras ×1,2-1,25) | 0,409 | 2,2 cm | +6,1 cm | 0 cm |
| élancé (jambes ×1,2, buste +15 %) | 0,486 (+19 %) | 2,4 cm | +14,1 cm (le poing flotte) | 3,9 / 6,3 cm |

À retenir :

- Les hanches abaissées gardent les pieds au sol à 3 mm près.
- La marche se corrige en jouant le clip au rapport des vitesses.
- Les escalades, elles, demanderaient des clips reconstruits pour chaque gabarit de jambes.
  Modifier épaules, tête ou ventre ne change rien aux escalades (moins de 1 cm).
- Sur « costaud », la prise de la pioche est décalée de 6 cm à l'impact. Les effets ne dépendent
  pas de la pioche, mais la main droite est skinnée sur `R_Forearm` : grossir l'avant-bras la
  déplace aussi.
- Aucun clipping visible pour la capuche, le chapeau et le sac, ni à l'impact du coup, ni au
  rétablissement de l'escalade.

**Limite de mesure.** Lus depuis le script, les os donnent la pose du clip sans les modificateurs.
La silhouette mesurée est donc recalculée avec les mêmes formules (`shaped_global_poses`) ; le
calage du pied au sol est omis, car il ne fait rien sur ce sol plat. Contrôle : la marche de
l'original mesurée à 0,409 m/s, contre 0,398 dans `dwarf_clips.json` (+2,6 %, biais de
l'estimateur). Les rampes et les terrains en pente n'ont pas été testés.

## Images de concept (0,30 USD)

[manifest.json](manifest.json), [prompts.md](prompts.md). Solde Tripo : 875 avant, 845 après.

- [base-male](base-male.png) : chauve, barbe courte, tee-shirt gris. Les yeux sont fermés : à
  refaire avant la 3D.
- [base-female-a](base-female-a.png) : imberbe, chignon, même corps.
- [base-female-b](base-female-b.png) : barbe tressée, chignon, même corps.
- [sheet-heads](sheet-heads.png) : 9 têtes (barbes, coiffures, couvre-chefs). Le style dérive : c'est
  plus sculpté que miner A, et il y a une lampe sur le casque. À prendre comme catalogue.
- [sheet-gear](sheet-gear.png) : sacs, ceinture, outils, corde, chope. Le style dérive vers plus
  réaliste. Catalogue.
- [lineup](lineup.png) : 5 nains « même corps, pièces différentes ». Rendu facetté, et la femme
  est plus fine que les autres. Illustration seulement.
- Deux appels image-to-image du lineup ont échoué côté Tripo (code 1001, remboursés, aucune
  image), puis ont été remplacés en text-to-image. Aucune image n'a été rejetée.

## Budget de la phase 3D (option 1)

| Poste | USD |
| --- | --- |
| Image de base refaite (imberbe, yeux ouverts) | 0,05 |
| Base : image-to-model H3.1 low poly texturé, rig, idle + walk | 0,85 |
| 2 à 3 pièces organiques (barbe longue, barbe tressée, chignon) | 0,80 à 1,20 |
| Une reprise de pièce | 0,40 |
| **Total** | **2,10 à 2,50** |

Il reste 3,45 USD sous le plafond de 5 USD (3,75 − 0,30 dépensés ici). L'option 2 ajoute 0,85 USD
pour une base femme.

## Vérifié ou déduit

- **Vérifié** :
  - les noms, la hiérarchie et les poids du rig actuel ;
  - les pistes des clips ;
  - les masques dérivés et leurs fuites ;
  - le comportement des couleurs, des pièces rigides et des silhouettes sur idle, walk, dig et
    climb_up (planches) ;
  - les mesures de marche, de pieds et d'escalade (avec la limite indiquée plus haut) ;
  - les prix lus sur la page Tripo le 9 décembre 2026 ;
  - le coût réel des images (5 crédits chacune, soldes relevés).
- **Déduit, non testé** :
  - qu'un 2e rig donne le même squelette ;
  - que la correction d'avant-bras tombe à 0° sur un rig sain ;
  - le format des pièces générées par Tripo (échelle, orientation, nombre de faces) ;
  - le partage de clips entre corps de proportions différentes ;
  - le skinning des vêtements ;
  - le comportement sur rampes et pentes ;
  - l'effort de reconstruction par corps.

## Phase A : bases modulaires (9 décembre 2026, suite)

Cette section remplace la recommandation « recolorer + primitives » ci-dessus : le résultat n'a
pas convaincu. La nouvelle direction : des bases presque nues (en sous-vêtements), et des
vêtements, cheveux, barbes et accessoires générés comme pièces Tripo séparées. Rien n'a été
généré en 3D.

### Images (0,30 USD)

[base-v2/manifest.json](base-v2/manifest.json), [base-v2/prompts.md](base-v2/prompts.md).
Text-to-image seedream_v4 en 2048², 6 appels à 5 crédits. Solde Tripo : 845 avant, 815 après.

| Image | Verdict |
| --- | --- |
| [male-a-v2](base-v2/male-a-v2.png) | **Recommandée (homme).** Chauve, imberbe, bottes simples, A-pose, paumes en avant, 5 doigts séparés. |
| [male-b](base-v2/male-b.png) | Bonne. Barbe courte fixe, pieds nus. Sert de référence pour la première pièce barbe. |
| [female-b](base-v2/female-b.png) | **Recommandée (femme).** Cheveux ras, débardeur et short, visage doux, pieds nus, mains nettes. |
| [female-a-v2](base-v2/female-a-v2.png) | Secours. Bottes, mains nettes, mais mâchoire carrée (lit « homme ») et haut et short fondus en un bloc. |
| male-a-v1-rejected, female-a-v1-rejected (images supprimées le 2 janvier 2027) | Rejetées : 1024 px, T-pose, doigts en moufle. Refaites en excluant la T-pose. |

Les 4 images gardées ont le rendu lisse de jouet en vinyle de miner A, sans facettes.

### Barbe fixe ou non

**Pas de barbe fixe sur la base homme.** Le rig n'a ni os de mâchoire ni poids faciaux : toute
barbe est de toute façon une pièce rigide sur `Head`. C'est la pièce la plus simple et la moins
exposée au clipping. Une barbe fixe rapporte donc peu, mais elle coûte cher : pas de nain
imberbe possible, et les barbes plus courtes ou d'une autre forme la laissent dépasser. La barbe
de male-b sert de modèle pour la première pièce barbe.

### Pieds : bottes fixes

**Je recommande des bottes simples, modelées avec la base.**

- Un mineur ne se montre jamais pieds nus : changer de chaussures apporte peu de variété.
- Les orteils coûtent des faces, et une semelle plate donne des contacts nets aux os `Foot` et
  `ToeBase` (marche, escalade).
- Des bottes en pièce séparée devraient masquer le pied et suivre la cheville dans tous les
  clips : c'est une source de clipping de plus.

Pour la femme, female-b a les pieds nus. Avant la 3D, on lui ajoute les bottes de male-a-v2 en
image-to-image (0,05 USD). Sinon, on prend female-a-v2 telle quelle.

### Les mains

- **Faces.** Le `face_limit` actuel est de 5 000, et le nain actuel a des poings en bloc. Pour
  des doigts lisibles, il faut monter à 8 000-10 000. La plage acceptée par `smart_low_poly` et
  un éventuel effet sur le prix ne sont **pas vérifiés** : la page des prix annonce un supplément
  fixe de 0,10 USD. On teste d'abord sur la base, et on mesure les doigts dans Blender.
- **Os.** Le rig a déjà Thumb, Index, Mid, Ring et Pinky 1 à 3 sur chaque main. Aujourd'hui,
  seule une partie des doigts gauches porte des poids, et `R_Hand` n'en porte aucun (la main
  droite suit `R_Forearm`). Sur la nouvelle base, on vérifie que chaque phalange a ses poids.
  Sinon, on les reprend dans Blender (Data Transfer ou poids automatiques sur la seule main).
- **Prise de pioche.** Il faut une pose de doigts repliés (phalanges 1 à 3, pouce en opposition),
  posée par `build_dwarf.py` sur la main droite pendant tout le clip dig, et pour les prises de
  climb. Il faut aussi remplacer `fist_frame` : il cherche les sommets du poing avec `v.co.y < -0.33`
  (constante propre au corps actuel), alors qu'il devra partir des os des doigts.

### Pipeline modulaire

Le format des fichiers suit **le contrat de catalogue du créateur** (bases et pièces avec leur
fiche JSON : slot, mode rigide ou skinné, os et décalage, zones de couleur, masquages et
conflits). Cette section ne définit pas d'autre format.

1. **Base.**
   - Image-to-model H3.1 depuis l'image retenue (low poly texturé, `face_limit` relevé).
   - Rig biped, puis retarget idle et walk.
   - `build_dwarf.py` reconstruit tous les clips (dig, climb, rampes), avec la pose de doigts.
   - On reprend ses constantes propres au corps : `fist_frame`, la trajectoire des hanches de
     climb, `grab` 0,435, les cibles de pieds, les foulées 0,30 / 0,28, et les seuils de
     `check_dwarf.py`.
2. **Pièces.**
   - Une image de concept par pièce : image-to-image depuis la base, pour garder l'échelle et la
     pose.
   - Puis image-to-model H3.1 de la pièce seule. Pour un vêtement, la génération à part n'a pas
     de corps dedans ; le portage de la forme sur la base est fait dans Blender.
3. **Alignement.** Un script Blender en `-b` :
   - met la pièce à l'échelle et à la position de la base, en A-pose (boîte englobante et repères
     tête, épaules, hanches) ;
   - corrige la pose si le bras de la pièce ne tombe pas au même angle ;
   - « rétrécit » les vêtements sur le corps avec un léger décalage vers l'extérieur
     (Shrinkwrap).
4. **Poids.**
   - Pièces rigides (casque, sac, barbe, coiffure) : un seul os et un décalage, posés par le
     jeu sur un `BoneAttachment3D`, comme dans la sonde.
   - Pièces skinnées (tunique, pantalon) : poids copiés de la base par Data Transfer (sommet le
     plus proche, puis interpolation sur les faces), puis normalisés et limités à 4 os.
5. **Script de construction.** Un seul script relance tout depuis les GLB bruts : il aligne,
   transfère les poids, exporte vers le catalogue et écrit les fiches. Aucune retouche à la main
   ne doit être nécessaire pour reconstruire.
6. **Contrôle de clipping.**
   - Pour chaque pièce skinnée, sur tous les clips (idle, walk, dig, climb, rampes), on
     échantillonne des images et on compte les sommets du corps qui sortent du vêtement
     (raycast vers l'extérieur ou distance signée).
   - Échec au-delà d'un seuil, avec l'image fautive en sortie.
   - Les zones couvertes du corps sont masquées (« hides » de la fiche) pour réduire le travail.

### Risques

- **Les pièces arrivent hors pose ou hors échelle.** Tripo ne garantit ni l'A-pose ni la taille.
  L'image-to-image depuis la base limite le problème, mais ne le règle pas.
- **Clipping aux articulations** (coudes et genoux dans dig et climb). C'est le risque principal
  des vêtements skinnés. Les remèdes : vêtements amples, masquage du corps dessous, petite reprise
  de poids.
- **Deuxième rig différent du premier.** On suppose que le rig biped redonne les mêmes 78 os,
  sans l'avoir testé. Sinon, les clips existants ne se partagent pas tels quels.
- **Doigts fusionnés en 3D,** même avec une image nette, si le `face_limit` reste trop bas.
- **Pièces texturées en couleurs cuites.** Les zones de couleur du contrat se dérivent de la
  texture, avec environ 90 % de masques propres dans la sonde.
- **Bottes fixes** : on ne pourra pas varier les chaussures sans regénérer la base.

### Budget de la phase B

| Poste | USD |
| --- | --- |
| Base homme (male-a-v2) : H3.1 texturé + low poly, rig, idle + walk | 0,85 |
| Images de concept des pièces, 3 × image-to-image | 0,15 |
| Tunique, barbe ou coiffure, casque : 3 × H3.1 texturé + low poly | 1,20 |
| Reconstruction des clips (`build_dwarf.py`, local) | 0 |
| **Total sans reprise** | **2,20** |
| Une reprise de pièce (image + modèle) | 0,45 |
| **Total avec une reprise** | **2,65** |

Il reste **3,15 USD** sous le plafond (3,45 − 0,30 dépensés en phase A).

**Base femme.** Elle coûte 0,85 USD, plus 0,05 USD pour lui ajouter des bottes en image. La
preuve homme et la femme font 3,10 USD sans aucune reprise : ça passe à 0,05 près, sans marge.
Avec une reprise, on arrive à 3,55 USD, soit 0,40 de trop. **Pour faire la femme dans la phase B,
il faut relever le plafond d'environ 0,50 USD.** Sinon, on la fait après la preuve sur l'homme.
Cette deuxième option est aussi la plus prudente : on ne l'achète qu'une fois le pipeline validé.

### À choisir

1. **Recommandé : male-a-v2 pour la base homme, female-b (avec des bottes ajoutées) pour la base
   femme.** Toutes les barbes sont des pièces.
2. male-b (barbe fixe, pieds nus) : plus « nain » tout de suite, mais moins modulaire.
3. female-a-v2 pour la femme : bottes déjà là, mais visage moins féminin.

## Base homme v3 (9 décembre 2026, suite)

Spécification revue, pour la base homme seulement :
- slip ajusté gris clair, pour qu'un pantalon passe par-dessus et que la couleur se reprenne ;
- chauve, sans sourcils, sans barbe, sans poils ;
- pieds nus simplifiés, sans orteils détaillés ;
- mains ouvertes à cinq doigts séparés ;
- yeux ouverts avec iris, bouche fermée, oreilles visibles ;
- proportions de miner A : tête d'un tiers de la hauteur, jambes courtes, torse trapu.

**Décision :**
- vêtements, chaussures, barbe, cheveux et sourcils = pièces ;
- couleurs des yeux, de la peau et du slip = zones ;
- le corps est masqué sous les pièces qui le couvrent.

Images : [base-v3/manifest.json](base-v3/manifest.json), [base-v3/prompts.md](base-v3/prompts.md).
Solde Tripo : 815 avant, 805 après (0,10 USD).

- [v3-a](base-v3/v3-a.png) (text-to-image, 2048 px). Slip, crâne, absence de sourcils, mains,
  yeux, oreilles, pose et rendu sont conformes. Défauts : de petits orteils restent dessinés, et le
  corps mou aux épaules étroites fait bébé plutôt que nain costaud.
- [v3-b](base-v3/v3-b.png) (image-to-image depuis male-a-v2, 1024 px). Mêmes bonnes mains que
  male-a-v2, torse adulte trapu, jambes courtes, pas de sourcils. Défauts : un boxer ajusté plutôt
  qu'un vrai slip, des orteils dessinés, un œil brun et un œil vert, et seulement 1024 px.

## Reprise (fin du 9 décembre 2026)

### Fait (phase B1, base homme v3)

- **Tripo** : image-to-model depuis v3-b (`face_limit` 10 000, même prix qu'à 5 000), puis
  rig-check, rig biped et retarget idle + walk. Coût 0,85 USD, solde 720 crédits. Les tâches sont
  dans [assets/characters/dwarf-male-v3/manifest.json](../../characters/dwarf-male-v3/manifest.json).
- **Modèle** : 8 690 triangles, cinq doigts séparés à chaque main.
- **Rig** : mêmes 78 os que le mineur, mêmes noms et mêmes parents. Les deux côtés sont
  symétriques : pas de défaut d'avant-bras, aucune correction appliquée. Tous les os de doigts
  portent des poids.
- **Pieds** : nouveau défaut trouvé. Les clips idle et walk de Tripo font entrer les orteils
  droits dans le sol (25 mm en idle, 49 mm en walk). Le build les relève. Il reste 14 mm au
  talon pendant quelques images de walk.
- **Pipeline par base** :
  - `tools/blender/dwarf_bases.py` regroupe les fichiers et les constantes propres à chaque
    corps ;
  - `build_dwarf.py` et `check_dwarf.py` prennent `-- --base <id>` ;
  - le mineur se reconstruit à l'octet près (sha256 inchangé), et `check_dwarf` donne la même
    sortie qu'avant ;
  - male_v3 a ses 7 clips, avec la main qui se ferme sur le manche et les doigts posés sur le
    rebord ; `check_dwarf` passe pour les deux bases.
- **Créateur** : `godot/models/bases/male_v3/` contient `base.json`, le modèle, `clips.json`,
  `zones.png` (peau, slip, iris) et `regions.png` (9 régions du corps). Les deux images sont
  dérivées par `tools/blender/base_masks.py`. J'ai aussi ajouté une palette `eyes` à
  `catalogue.json`. Le `--shots` du créateur passe.
- **Images** : sonde `godot/probes/male_v3_shots.tscn`, rendus dans `out/male_v3/` (vue
  tournante, mains, prise de la pioche, escalade, rampe, vue du jeu, 3 recolorations).

### Reste en B1

- Documenter `--base` et la base male_v3 dans le README (section « Dwarf model »). Je ne l'ai pas
  fait : l'autre agent modifie le README en ce moment.
- Le créateur ne sait pas encore cacher une région du corps. Côté code, il faudrait :
  - lire `regions` dans `base.json` ;
  - un champ `covers` dans la fiche d'une pièce (liste de régions) ;
  - dans `tint.gdshader`, un uniform masque de bits, une lecture de `regions.png` sans filtre, et
    `discard` sur les régions couvertes par les pièces portées.
- La teinte de peau la plus claire (Porcelain) sort presque blanche sur cette base : à regarder
  dans le shader du créateur.

### Plan B2 et budget

Il reste 2,20 USD sous le plafond de 5 USD.

| Pièce | Mode | Coût |
| --- | --- | --- |
| Tunique | skinnée : poids de la base par Data Transfer | 0,05 (image) + 0,40 (modèle) |
| Barbe | rigide sur `Head` | 0,45 |
| Casque | rigide sur `Head` | 0,45 |
| **Total** | | **1,35 USD** (1,80 avec une reprise) |

Les images de pièces se font en image-to-image depuis v3-b, pour garder l'échelle et la pose.

### Commandes pour reprendre

```sh
blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3
blender -b --factory-startup -P tools/blender/check_dwarf.py -- --base male_v3
blender -b --factory-startup -P tools/blender/base_masks.py -- --base male_v3
godot --headless --path godot --import
tools/xvfb-godot --path godot res://probes/male_v3_shots.tscn -- --out="$PWD/out/male_v3"
tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/creator"
```

Sans `--base`, les deux premières commandes reconstruisent et vérifient le mineur du jeu.

## Pièces B2 : concepts (10 décembre 2026)

Quatre images `image-to-image`, 0,20 USD (720 → 700 crédits), dans `pieces-v1/` :

- `fit-a.png` et `fit-b.png` : la base v3-b habillée des trois pièces, pour la taille et la
  position ;
- `pieces-a.png` et `pieces-b.png` : les mêmes pièces seules, à découper pour l'image-to-model ;
- `game-zoom.png` : les deux tenues réduites à la taille du jeu (nain d'environ 35 px).

| | A | B |
| --- | --- | --- |
| Tunique | sans manches, rouge sourd, ceinture, fentes | mancherons courts, bleu-vert, ceinture, fentes |
| Barbe | ronde, rousse, jusqu'au haut du torse | carrée, brun foncé, jusqu'au haut du torse |
| Casque | dôme laiton, petit bord, lampe | casque de chantier ocre, large bord, grosse lampe |

- **Recommandation :** tunique A (sans manches : rien ne plie au coude ni ne s'étire à
  l'épaule en dig et climb), barbe B et casque B (meilleur contraste à la taille du jeu). Les
  pièces se mélangent : ce sont des pièces séparées.
- **Défauts :**
  - la barbe A seule garde un nez couleur peau, à effacer avant l'image-to-model ;
  - la tunique B seule a perdu ses mancherons ;
  - en A, tunique rouge et barbe rousse se confondent un peu à la taille du jeu.

## Test de retexture Tripo : corps + tunique A (10 décembre 2026)

Choix de l'utilisateur : tunique A, barbe B, casque B. Test de la voie 1 de
[TRIPO-MODULARITE.md](TRIPO-MODULARITE.md), 0,15 USD (700 → 685 crédits), détails dans
`../../characters/pieces/tunic-a/manifest.json`.

- **Tunique :** `tools/blender/tunic_shell.py` la tire du torse de male_v3 : coque lissée à 7 mm
  de la peau, sans manches, ceinture en léger relief, jupe jusqu'au-dessus des genoux, fentes
  sur les côtés. Elle a ses propres UV, et ses poids viennent du corps (`tunic_skinned.glb`).
- **Image guide** `pieces-v1/guide-tunic-a.png` : v3-b avec la seule tunique A, chauve, sans
  barbe ni casque.
- **`tripo model texture`**, qualité standard, sans PBR, sur `body_plus_tunic.glb` :
  - la géométrie est gardée au sommet près, à une remise à l'échelle de 1,002 près
    (`normalize_scale`, avec recentrage) ;
  - les deux objets, leurs matériaux et nos UV sont gardés : une texture par objet, sans bake ;
  - la tunique est rouge sourd, avec un ombrage doux de la même famille que le corps, mais
    **sans ceinture** : la boucle du guide n'est pas peinte ;
  - la peau est à peu près la même que l'originale. Le torse sous la tunique a été repeint en
    rouge, et les îlots UV sont bordés de noir sans marge.
- **Verdict :** on retient la voie 1 pour les vêtements, avec quatre règles :
  - garder la texture d'origine du corps ;
  - étendre les bords des îlots de la texture de la pièce ;
  - donner à la ceinture sa propre géométrie (ou son propre objet, qui fera aussi sa zone de
    couleur) ;
  - corriger l'échelle et le centrage au retour.

## Pièces B2 : génération et ajustement sur male_v3 (10 décembre 2026)

Tunique A, barbe B, casque B. Dépense : 120 crédits sur le plafond de 140 (685 → 565). Les
tâches et les soldes sont dans `../../characters/pieces/<id>/manifest.json`, et la méthode dans
le README (« Pieces for `male_v3` », `tools/blender/fit_pieces.py`).

- **Génération** (H3.1, smart low poly, sans PBR) depuis les découpes propres de `pieces-v1/` :
  - tunique sans texture (30 crédits) : un vrai vêtement creux, avec emmanchures, fentes,
    ceinture et boucle en relief ;
  - barbe (40 crédits) : un fer à cheval fermé. La bouche est un creux fermé peint en lèvres,
    pas un trou ; on la garde, hors de la zone de couleur des poils ;
  - casque (40 crédits) : creux, la lampe à l'avant.
- **Tunique :**
  - posée sans shrinkwrap : mise à l'échelle sur le torse en pose de liaison, puis poussée vers
    l'extérieur seulement là où la peau arrive à moins de 6 mm. Chaque poussée s'étale sur 6 cm,
    pour que le vêtement garde sa forme au lieu d'épouser le ventre ;
  - poids pris sur le corps, puis mélangés sur 5 cm dans la jupe, pour que ses deux faces et les
    bords des fentes bougent ensemble ;
  - ceinture : la bande de ceinture de la tunique elle-même, décollée et épaissie, plus une
    boucle ; les deux prennent leurs poids sur la tunique ;
  - retexture (10 crédits) du corps, de la tunique, de la ceinture et de la boucle, guidée par
    `guide-tunic-a.png`. Tripo garde nos triangles et nos UV, et cette fois il peint la ceinture
    et la boucle. On n'en prend que les textures de la tunique, de la ceinture et de la boucle,
    bords d'îlots étendus. Il reste une petite tache sombre peinte par Tripo sur la poitrine.
- **Casque :** à plat (0°), centré sur le crâne et descendu jusqu'à y reposer, à la taille qui
  met le bord juste au-dessus des sourcils : yeux et sourcils visibles, oreilles libres, lampe
  vers l'avant. Une première version, inclinée de 9° vers l'avant, cachait les sourcils et
  semblait glisser. Le test de contact se fiait aux normales de Tripo, peu fiables à l'intérieur
  du casque, et le laissait 25 mm au-dessus du crâne ; il mesure maintenant une distance sans
  signe.
- **Barbe :** glissée vers l'arrière jusqu'à toucher la mâchoire sous le nez ; les favoris
  passent le long des joues jusqu'aux oreilles.
- **Corps :** dans `idle` et `walk`, Tripo pose les mains sur les hanches. Les bras de male_v3
  sont maintenant écartés de 11° aux épaules, sinon les mains traversent la tunique et la
  ceinture. `check_dwarf` est vert, et le mineur legacy reste identique à l'octet.
- **Recouvrement :** la tunique ne couvre que les hanches. Couvrir le torse ouvrait des trous :
  le haut du dos et le bout des épaules dépassent des bretelles et de l'encolure.
- **Contrôles, sur tous les clips :**
  - `idle` et `walk` sont propres à la taille du jeu. Le pire contact est un coin de l'ourlet
    dans la cuisse avancée de `walk`, sur 9 sommets ;
  - les contacts plus francs ne viennent que des poses extrêmes : l'accroupi en haut de
    `climb_up`, où la jupe se froisse, et `dig` penché, où la barbe rentre dans la poitrine et
    les mains passent dans la barbe ;
  - le créateur charge les trois pièces sur male_v3, et ses `--shots` passent.

## Pièces d'identité (10 décembre 2026)

Cheveux, barbes, moustache et sourcils pour male_v3, teintés par la couleur de cheveux partagée
(barbes et moustache par `beard`, qui la suit). Détails et commandes : README, « Identity pieces
for `male_v3` ». Dépense : 1,05 USD sur 1,10 (quatre planches de concepts, la retouche des
nattes, deux image-to-model à 0,40) ; solde Tripo 1 460 crédits ; 0,05 USD gardés.

- **Méthode :** une planche de quatre bustes v3-b par famille, cheveux en gris, puis un seul
  image-to-model par planche. Dans Blender, on garde les texels gris (la pièce), on jette la tête
  et les sourcils peints par Tripo, on recale chaque buste sur la tête de male_v3 par sa peau
  (ICP puis déformation douce), on rogne les pointes du bord et on décolle de la peau.
- **Pièges :** Tripo peint couleur peau les cheveux qu'il ne voit pas (l'arrière du crâne) ; ils
  sont gardés et repeints en gris. Ses grands triangles plats laissaient le crâne traverser le
  milieu des faces : on subdivise près du corps avant de pousser.
- **Nattes :** option (a), sans dépense : le quart des nattes de `braids-back.png` collé dans
  sheet-h2. Une natte passait encore devant l'épaule : coupée, et la moitié avec la natte de dos
  recopiée en miroir.
- **Cheveux longs et nattes :** rigides sur `Head`, ils entraient de 30 à 35 mm dans le haut du
  dos en marchant. Ils sont maintenant liés à la tête, au cou et au dos (pas aux épaules) ; pire
  contact en `idle`/`walk` : 14 mm.
- **Sous le casque :** carte de régions par pièce de cheveux (contrat « Head layers »). Les
  cheveux qui dépassent de plus de 25 mm du crâne au-dessus du bord sont comptés `hair_top`,
  sinon le chignon traversait le casque. Il en dépasse encore deux petites mèches à l'arrière.
- **De près (vue première personne éventuelle) :** textures molles partout (chaque pièce n'a
  qu'environ 500 px de la planche 2048) ; bords du haut des barbes en escalier sur les joues ;
  coupe nette du chignon au front ; nattes : front dégarni, rabats carrés au-dessus des oreilles,
  bourrelet horizontal à la nuque ; cheveux longs : tranche visible du rideau près de l'oreille ;
  coupe courte : bord effiloché à la tempe. Invisible au zoom du jeu. Une passe plus fine
  (une planche par pièce ou un face_limit plus haut) serait à prévoir pour une vue rapprochée.
- **Retouches (même jour, sans dépense) :** moustache réduite d'un tiers, et sa largeur à 0,54,
  sinon ses pointes dépassaient de la tête vue de dos ; le script échoue si elles dépassent. Le
  chignon passe entièrement en `hair_top` au-dessus du bord : plus rien ne traverse le casque.
  Le front des nattes est tiré vers le bas jusqu'à la ligne de la coupe courte : plus d'air
  dégarni.
- **Barbes collées au visage (même jour, sans dépense) :** la barbe carrée flottait à côté des
  joues et de la mâchoire (jusqu'à 36 mm d'air). Son haut est resserré vers la largeur du
  visage, puis son bord et son intérieur sont posés sur la peau (joues, mâchoire, lèvre
  supérieure), le reste suit sur 20 mm ; pas sous le menton, où elle entrait dans le torse en
  `idle`. Même pose pour les trois barbes Tripo (17 à 30 mm d'air avant, 3 mm après). Contacts
  en `idle`/`walk` toujours sous 25 mm (barbe carrée 8 mm, barbe tressée 21 mm).
- **Sourcils sous le casque B :** le bord les cachait (28 %, 34 % et 10 % visibles). Le casque
  est reculé de 10 mm et remonté de 5 mm (toujours à plat, sans jour au front vu de face), les
  sourcils descendus de 2 mm, toujours sur l'arcade (le script échoue sous 0,816 m). Ils sont
  entièrement visibles sous le casque. La ligne de bord des cartes de zones des cheveux suit
  (0,866 m) ; il reste un petit jour sous l'arrière du bord, vu de dos, avec le chignon.

## Barbes procédurales : essai (10 décembre 2026)

Les barbes Tripo sont refusées en gros plan : coques ouvertes dont on voit l'intérieur, grand trou
autour de la bouche, plaque plate de profil, moustache sur le nez, texture floue. Essai sans
Tripo, sans dépense : `tools/blender/make_beards.py` modèle une barbe courte pleine,
`beard_short_proc`, à partir du visage de `male_v3`.

- **Forme (troisième version) :** une bande posée sur la peau, d'une patte à l'autre en passant
  par le menton (ligne des joues en haut, ligne du cou sous la mâchoire en bas ; pattes courtes,
  à bout rond, arrêtées à mi-oreille, longueur, largeur et effilement réglés séparément), et une
  moustache en deux lobes ronds séparés sous le nez, symétrique, qui passe sur les coins de la
  bouche et finit dans la bande ; la lèvre inférieure reste visible dessous. Deux volumes
  fermés ; leur bord est sous la peau et l'épaisseur part de zéro à la ligne des joues et à
  l'arrière de la mâchoire, pleine sur le menton (24 mm). La bande est découpée en mèches de
  largeur et de longueur inégales. 5646 triangles.
- **Couleur :** un seul matériau `beard`, une petite texture grise générée (chaque mèche plus
  claire en haut, plus sombre en bas et dans ses creux, poils fins ; jamais sous 0,6 de sa
  moyenne) que la couleur de barbe multiplie : le relief se lit encore du côté à l'ombre.
- **Contrôles (le script échoue sinon) :** rien dans le nez ni au-dessus de la ligne des narines
  (le plus haut sommet est 8,5 mm dessous), bords à 0,1 mm de la peau au plus et intérieur à
  0,3 mm (limite 2 mm), maillage fermé, moustache symétrique et à 4,2 mm devant les lèvres de
  profil (limite 5 mm), aucun contact avec le corps sous la tête en `idle` et `walk` (23 mm dans
  le torse en `climb_down` et `ramp_down`, 21 mm en `dig`, signalé seulement ; les 37 mm de la
  deuxième version venaient du dessous de la barbe du menton, là où une mèche plus longue que
  les autres tombait au milieu).
- **Images :** `out/beard-proc/v3/` (les versions précédentes dans `out/beard-proc/` et
  `out/beard-proc/v2/`), dont la comparaison avec l'ancienne `beard_short`
  (`godot/creator/tests/beard_shots.gd`, pose de repos, tête droite).
- **Défauts restants en gros plan :** les lobes de la moustache se lisent encore comme deux
  cigares sombres posés sur la barbe plutôt que fondus dedans, et leur bout extérieur est un peu
  pointu ; la patte est un doigt étroit légèrement courbé ; les mèches font un peu « écailles »
  de près ; la ligne des joues est irrégulière mais reste un bord ; le côté à l'ombre est
  sombre, avec du relief ; la pièce, rigide sur `Head`, ne suivra pas la mâchoire.
- **Suite si l'essai est retenu :** les autres styles sont d'autres entrées de `STYLES` (mêmes
  courbes, autres épaisseurs et longueurs) ; les barbes Tripo restent en place d'ici là.

## Visage : rig facial et expressions (10 décembre 2026)

Pour rendre les nains attachants, `male_v3` a maintenant un visage animé, visible dans le
créateur. Le nain du jeu (legacy) ne change pas : `dwarf.glb` et `dwarf_clips.json` restent
identiques à l'octet près (sha256 vérifiés après reconstruction).

- **Os :** 13 os ajoutés sous `Head`, après les os de la base, qui gardent leurs noms, leur
  repos et leur ordre. Il y a la mâchoire, les deux globes oculaires (que les clips tourneront
  pour le regard), les paupières haute et basse, deux os par sourcil et les coins de la bouche.
  Les paupières tournent autour du centre de l'œil, pour ne jamais rentrer dedans.
- **Poids :** calculés en numpy, sans peinture. Chaque os du visage prend sa part sur le poids
  `Head` du sommet. Le menton et la lèvre inférieure vont entièrement sur la mâchoire (Tripo y
  avait laissé quelques centièmes de colonne vertébrale), la lèvre supérieure jamais.
- **Expressions :** les poses sont des données, dans `face.json`, généré à côté de la base :
  neutre, content, surpris, en colère, triste, plus le clignement et la parole. Les coins de la
  bouche suivent la mâchoire à 0,5 (intégré aux poses) ; les paupières suivent le regard à 0,15
  (appliqué par le créateur).
- **Superposition aux clips :** l'export glTF écrit une piste pour chaque os dans chaque clip,
  os du visage compris (au repos). Le plus simple est donc un `SkeletonModifier3D`
  (`face_layer.gd`), qui pose les os du visage après le clip. On ne mélange pas d'animations et
  il n'y a pas de masque. Le clip garde le corps et les yeux.
- **Pièces qui suivent :** `face_rig.follow_face` donne à une pièce les poids du corps sous
  elle. Les barbes et la moustache suivent la mâchoire et les coins de la bouche, les sourcils
  leurs os et la paupière haute. Les cheveux et le casque restent rigides.
  - Écart au cahier des charges : la moustache suit aussi la mâchoire. Sa frange repose sur la
    lèvre inférieure aux coins ; sans la mâchoire, la lèvre glissait dessous et le contrôle de
    suivi la refusait (0,40 en parole).
  - Les sourcils sont remontés de 3 mm. Ils reposaient sur le pli de la paupière, qui avance de
    5 à 7 mm quand l'œil se ferme, et y rentraient.
- **Créateur :** une section « Face » avec le choix de l'expression, le clignement (activé, au
  hasard toutes les 2 à 6 s) et la parole, par-dessus n'importe quel clip. Deux contrôles
  `--shots` (`--only=face`) :
  - une pièce du visage doit suivre la peau sous elle dans chaque pose (une pièce rigide a un
    score de 0) ;
  - chaque pose doit changer le gros plan par rapport au neutre.
- **Rendus :** dans `out/face-rig/`.
  - `face_closeups_sheet.png` : sept poses × trois looks (barbe carrée + sourcils broussailleux,
    barbe courte + sourcils fins, moustache guidon + sourcils sévères) ;
  - `face_eyes_blink.png` : yeux ouverts, mi-clos, fermés ;
  - `face_profile_talk.png` : profil, neutre puis en pleine parole ;
  - `face_game_zoom_row.png` : la rangée au zoom du jeu.
- **Défauts vus en gros plan :**
  - L'œil fermé se lit comme une plaque brune à bord net. La texture peint une ombre sombre
    au-dessus de l'œil, que la paupière descend, et la ligne de fermeture est droite.
  - Les deux iris n'ont pas la même couleur (texture de la base).
  - De profil, la moustache guidon dépasse en volet.
  - L'ouverture de la mâchoire (5° au plus) reste discrète.
- **Bloqué :**
  - `beard_b` et `beard_short_proc` (barbe modélisée, autre chantier) sont encore rigides et
    échouent au contrôle de suivi. Pour `beard_short_proc`, il suffit d'appeler
    `face_rig.follow_face` et `fit_pieces.write_skinned`.
  - `fit_pieces.py --finish` ne passe plus le contrôle de la retexture de la tunique. À
    l'import, Blender recalcule les positions de repos à partir des poids. Les sommets du
    visage bougent donc d'un ulp (1,8e-7), et `push_out` amplifie l'écart jusqu'à 20 mm sur la
    ceinture.
  - Ni la tunique ni `beard_b` n'ont été réécrites. `body_tunic_belt.glb` a été remis tel que
    dans HEAD.


## Visage v2 : paupières, yeux, amplitude (10 décembre 2026)

La revue visuelle du premier rig a échoué en gros plan. Cette passe corrige la phase 1 avant
les clips.

- **Paupière haute = coquille.** Sur la base Tripo, la peau de la paupière forme une bande
  autour d'une orbite carrée.
  - Tournée sur l'œil, elle faisait face au sol et rendait sombre.
  - Glissée vers le bas (essai `LidEdge`), elle fermait en panneau plat, avec un bord droit et
    une marche au coin.
  - Retenu : une grille par œil sur une sphère à 0,8 mm de l'œil, entièrement sur `LidUpper`,
    ajoutée après les sommets de la source. Au repos, elle est rentrée sous le bord haut. En
    `blink`, elle tourne autour de l'axe latéral de l'œil (68,9°) et passe sous la paupière
    basse, qui remonte un peu. Restant sur sa sphère, elle s'éclaire comme l'œil : le
    rectangle sombre a disparu.
  - La paupière de la source ne prend plus de poids ; l'os `LidEdge` est retiré (13 os).
  - Perdu : `surprised` n'écarquille plus l'œil.
- **Couleur de la coquille :** peinte par le script dans une zone libre de la texture de base,
  jamais à la main.
  - La couleur du front était trop rouge. L'anneau autour de l'orbite porte une ombre cuite.
    Une couleur par joue donnait deux paupières différentes.
  - Retenu : la médiane des deux joues sous les yeux, avec un trait de cils au bord et un pli
    près du bord haut.
  - Limite : le contrôle compare la paupière à cette même joue, donc il garde surtout l'ombrage.
- **Poids :** Tripo a laissé quelques millièmes d'épine et de clavicule sur les côtés de la
  mâchoire. Avec 4 influences au plus, ces poids bloquaient la mâchoire et la peau se
  repliait. Les os du visage prennent la dernière place quand le reste de `Head` en vaut au
  plus 30 % (`HEAD_ABSORB`).
- **Amplitude :** la mâchoire s'ouvre de 12° (au lieu de 5°). Les sourcils et les coins de la
  bouche ont plus de course : joie, tristesse et mi-clos se distinguent par les sourcils et les
  paupières seuls.
- **Barbes qui pendent :** à 12°, les barbes longues entraient de 49 mm dans le torse en
  parole. Loin de la peau, un sommet garde moins de la part de la mâchoire et des coins
  (jusqu'à 0,35 à 6 cm). Un essai par la profondeur sous le menton faisait échouer le suivi de
  `beard_short` (0,49).
- **`beard_b` suit le visage**, habillée comme les barbes Tripo dans `fit_pieces.py`. Toutes les
  pièces du catalogue passent le contrôle de suivi, sans exception.
- **Tunique, cause réelle :** à l'import, les sommets du visage bougent d'au plus 1,8e-7.
  `push_out` (BVH, normales) amplifie cet écart jusqu'à 21 mm. La découpe de la ceinture change
  (2042 à 2164 triangles contre 2104), donc ses UV ne collent plus à la retexture.
  - Retenu (`adopt_retexture`) : `--finish` livre les mailles de la retexture elle-même
    (tunique, ceinture, boucle), ramenées par une transformation ajustée sur les coins de la
    tunique (échelle 1,002 ; 94 % des coins à moins de 1e-4).
  - `push_out` reste chaotique. La finition n'en dépend plus.
- **Coquilles hors ajustement :** elles inversent la parité de `inside()` et faussaient les
  cibles d'ICP (cheveux longs à 27 mm dans les bras). Les scripts d'ajustement les retirent du
  corps (`skin_vertices`, `load_base`). Les pièces habillées sur le corps comptent les poids du
  visage comme ceux de `Head`.
- **Contrôles :** chacun échoue sur l'ancien rendu (avant → après).
  - Écart de couleur entre les iris, 0,03 au plus : 0,155 → 0,011.
  - Paupière fermée contre la joue (luma 0,8 au moins, chroma 0,035 au plus) : 0,75 / 0,67 →
    0,82 / 0,99.
  - Silhouette de la mâchoire de profil, 3000 px au moins : 2330 → 3599. Le seuil de 1500
    laissait passer l'ancien rig, d'où 3000.
  - `check_dwarf` : un repli n'est exempté que pour la surface de l'œil cachée de face par une
    paupière. Un rayon ne compte comme « voit l'œil » que s'il touche la sphère de l'œil (la
    paroi de l'orbite n'est pas l'œil). Il vérifie aussi la maille des coquilles.
- **Rendus :** dans `out/face-rig/v2/`.
- **Défauts restants :**
  - L'œil fermé se lit comme un dôme en retrait dans l'orbite rectangulaire de Tripo. Son bord
    haut est irrégulier : c'est la paroi de l'orbite.
  - Le bord du mi-clos est un peu penché.
  - Au zoom du jeu, le visage ne se lit pas, et le cadrage met la tête bas.
  - Barbes et moustache (hors périmètre) : `beard_b` a des arêtes dures de profil, et la
    moustache guidon fait un éclat.
  - `make_beards.py` (non lancé, gelé) charge la base lui-même et voit les coquilles. Ses BVH
    les filtrent, mais pas sa sélection du nez.

## Visage : reste à faire (10 décembre 2026)

La revue indépendante de v2 confirme l'iris, le regard et l'orbite sombre, mais refuse le gros
plan (clignement, bouche en parole, planche). On passe d'abord aux attitudes du corps ; le
visage aura sa propre passe. Le clignement du créateur est coupé par défaut d'ici là.

- Paupière : un disque plat, sans ombrage, qui glisse devant l'œil ; bord haut déchiré ; trou
  à mi-clignement.
- Bouche : elle sourit au repos, ce qui tue la tristesse et la colère.
- Parole : un pli en V déchiré, coins dentelés, et de profil une couture jusqu'au cou.
- Joie : ne se distingue pas du neutre.

## En pause (11 décembre 2026) : pistes pour plus tard

Décision : le rendu des nains est mis en pause. Le jeu garde le nain de base du début
(`godot/models/dwarf.glb`, inchangé). L'éditeur de personnage et le nain modulaire `male_v3`
restent dans le dépôt tels quels, pour reprendre plus tard.

État au moment de la pause :
- Visage v2 (os du visage, 5 expressions, clignement, parole) : contrôles automatiques verts,
  mais refusé par la relecture visuelle en gros plan (voir « Visage : reste à faire »).
  Clignement désactivé par défaut dans l'éditeur.
- Animations faites à la main (phase 2) : arrêtées au début ; un clip « talk » est amorcé dans
  `build_dwarf.py` (GESTURES) et `clips.json` (`face_talk`), non relu.
- Barbe procédurale (`make_beards.py`) : arrêtée après 3 essais refusés en relecture.
- Bibliothèque Quaternius : seulement téléchargée (`assets/third_party/quaternius-ual/`,
  hors dépôt), pas encore testée.

Pistes à reprendre, dans l'ordre conseillé :
1. Animations : transférer la Universal Animation Library de Quaternius (CC0, 120+ animations
   humanoïdes, prévue pour Godot) sur notre squelette plutôt que d'écrire les clips à la main.
   Test prévu : 2 attentes, parler, écouter, saluer, se réjouir, et leur marche comparée à la
   nôtre. https://quaternius.com/packs/universalanimationlibrary.html
2. Visage « autocollant » : yeux, bouche et sourcils en textures échangées selon l'expression
   (atlas ou décalage d'UV), au lieu des os faciaux. Clignement = changement d'image. Lisible
   même en petit, et la barbe n'a plus à suivre la mâchoire. Demande de repeindre la zone des
   yeux et de la bouche de la base.
3. Barbes : une génération Tripo par barbe (0,40 $ pièce, plafond à relever) si la qualité en
   gros plan devient nécessaire (vue à la première personne).
4. Générateurs existants, à réévaluer seulement si la vue à la première personne devient
   réelle : MPFB2 (MakeHuman pour Blender, libre, vêtements ajustés automatiquement, mais style
   réaliste) et Synty Sidekick (éditeur modulaire commercial, outil communautaire pour Godot,
   style low-poly, pas de pack nain trouvé).
5. Mettre le nain modulaire dans le jeu à la place du mineur de base, une fois le rendu validé.

Règle de travail retenue : chaque rendu passe par une relecture visuelle indépendante
(proportions, gros défauts) avant d'être montré.
