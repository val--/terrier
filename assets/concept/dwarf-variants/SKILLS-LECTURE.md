# Lecture de « skills » Blender communautaires (rig facial et clips)

Lu le 10 décembre 2026, sans rien installer ni exécuter. But : en tirer des techniques pour le rig
facial v1 de `male_v3` (os, pas de shape keys) et le lot de clips (3 idles, talk, listen).

## 1. Les skills lus

| Skill | Ce qu'il contient vraiment | Qualité | Risques vus |
|---|---|---|---|
| **EL4CTEO/blender-skills** (skills.sh `el4cteo/blender-skills/*`, source <https://github.com/EL4CTEO/blender-skills>) : `blender-character-rigging`, `blender-animation`, `blender-export-pipelines`, `blender-facial-shapekeys` | SKILL.md courts et denses, et des scripts CLI (`bind_mesh.py`, `rig_check.py`, `rigify_build.py`, `stress_poses.py`, `bake_action.py`, `loop_check.py`, `retarget.py`, `export_asset.py`). Tout le pipeline est centré sur Rigify (metarig, génération, squelette de jeu). Pour le visage, le skill conseille Rigify ou des shape keys. | Le meilleur des quatre pour nous. Cible Blender 5.3 (dit « vérifié sur 5.3 »), headless (`blender -b -P x.py -- args`, une ligne JSON en sortie), MIT, ~5 500 étoiles, dernier commit le 7 déc. 2026. La CI ne lance pas Blender (lint et tests unitaires seulement). | Aucun appel réseau dans les scripts lus. `run_in_blender.py` lance Blender par `subprocess` (c'est son rôle). L'installation passe par `npx` ou un marketplace de plugins, et écrit dans `~/.claude/skills` et `~/.agents/skills`. |
| **TerminalSkills `blender-animation`** (<https://skills.sh/terminalskills/skills/blender-animation>, source `TerminalSkills/skills/skills/blender-animation/SKILL.md`) | Un SKILL.md seul, de type tutoriel : keyframes, armature, IK, shape keys, NLA, drivers, bake. Pas de script. | Correct mais générique. Annoncé 4.4+, vérifié sur 5.2.2 ; utilise bien l'API des actions à slots. Dernière modification le 25 oct. 2026. Rien de spécifique au visage, au jeu ou à Godot. | Aucun : il n'y a pas de script. |
| **scenario-labs `scenario-blender-rigging`** et `-animation`, `-export` (<https://www.skills.sh/scenario-labs/skills/scenario-blender-rigging>, source `scenario-labs/skills/skills/dcc/blender/`) | Le plus expert : SKILL.md, puis `references/expert-notes.md` (des savoir-faire d'animateurs connus, avec horodatages vidéo) et `procedures.md` (du code testé). `scripts/bx_rig.py` fait 3 400 lignes (poids en numpy, bind, rapports de déformation, correctives). `bx_anim.py` fait 2 200 lignes. | Testé sur 5.2.1, headless et GUI. La CI lance un vrai Blender 5.2.1 (archive vérifiée par SHA-256). MIT, ~5 000 étoiles, commit le 8 déc. 2026. N'a pas été testé sur 5.3. | `cycle_check()` relance Blender par `subprocess` sur une copie `.blend` dans `tempfile.mkdtemp()`, donc écrit hors du projet. Le module importe d'autres skills par `sys.path` et renvoie vers le MCP Scenario pour en installer d'autres. Aucun appel réseau dans les scripts. |
| **sandraschi/blender-mcp**, outils de visage (`handlers/shapekeys_handler.py`) | Blink, visèmes VRM (A, I, U, E, O) et expressions. | Ce sont des **coquilles vides** : les clés sont créées égales à la Basis (`pass  # Would modify vertex positions`), et les expressions ne mélangent rien. Rien à reprendre. | `eval()` sur la sortie de Blender, et du code Python généré par f-string. |

La page claudecodehq (playbook) n'est qu'une présentation d'EL4CTEO. Je ne l'ai pas utilisée.

## 2. Techniques à reprendre

**Rig facial (ajout d'os à l'armature existante)**

1. **Créer les os avec une tête et une queue explicites, et choisir le roll.** Le helper `new_bone`
   de scenario (`bx_rig.py` §`new_bone`, `reparent`) prend tête, queue, parent `Head`,
   `use_deform` et `align_roll(vecteur_monde)`. Attention : ce helper met `deform=False` par défaut,
   alors que nos os de visage doivent déformer. Pour reparenter un os, couper d'abord `use_connect`,
   sinon sa tête saute sur la queue du parent. Placement d'après les notes de CGDive
   (`expert-notes.md` §2 « Fitting rules » et §6) : le pivot de la mâchoire est « extremely
   important » (sous l'oreille, pas au menton), les os des lèvres au milieu de la lèvre, les
   paupières alignées verticalement. Nommage : garder notre convention `L_`/`R_` (comme `L_Eye`),
   par exemple `L_BrowInner`, `L_LidUpper`, `L_MouthCorner`, `Jaw`. Les outils de miroir des skills
   n'attendent que `.L` ou `_L` (`rig_check.py` §`_mirror`), donc notre propre check doit gérer le
   préfixe.
2. **Peindre les poids du visage sur les données, en numpy, pas avec les opérateurs.**
   `weight_matrix`, `write_weights` et `clean_weights` (`bx_rig.py`) lisent et écrivent une matrice
   sommets × groupes, puis nettoient, limitent à N influences et normalisent sans changer de mode.
   Les opérateurs `vertex_group_smooth`/`_clean` exigent le mode Weight Paint en headless (SKILL.md
   rigging §« Blender 5.2 notes »). Recette de Demeter (`expert-notes.md` §6) : d'abord la lèvre et
   le menton du bas à 100 % sur `Jaw` et le haut à 100 % sur `Head`, puis les coins de bouche par
   Multi-Paint. Le profil « football » de Rik Schutte (trois courbes : chute nette au coin, milieux
   linéaires qui se chevauchent) donne des formes propres par les seuls poids. On restreint au
   masque de la tête (nos `regions` font déjà ce découpage) et on finit par `max_influences=4`.
3. **Les pièces suivent parce qu'elles tirent leurs poids de la même source.** Tout ce qui se
   déforme ensemble reçoit ses poids du corps, par Data Transfer `POLYINTERP_NEAREST` appliqué,
   jamais laissé actif (`expert-notes.md` §« Clothes and accessories », `bx_rig.py`
   §`transfer_weights`). Notre `fit_pieces.py` copie déjà les poids du plus proche. La barbe et la
   moustache passent donc de « rigides sur `Head` » à « skinnées » (Head, Jaw, coins). Côté Godot,
   le lien par nom d'os de `dwarf_rig.gd` les rattache sans autre changement. Les sourcils se font
   de la même façon, sur les os de sourcil. Une pièce qui doit rester rigide est assignée à 1,0 sur
   un seul os (`assign_rigid`) et vérifiée par `rigid_check`, qui mesure la variation de longueur
   des arêtes dans une pose (≈ 0 attendu). C'est un bon test à ajouter à `check_dwarf.py`.
4. **Lier des os par des facteurs, puis cuire en clés.** CGDive (`expert-notes.md` §6, « CGDive
   bone face ») : les paupières suivent l'œil à ≈ 0,15 (Copy Rotation Local, Mix Add) et les coins de
   bouche suivent la mâchoire à 0,5 (SKILL.md rigging, tableau « Numbers »). Le glTF n'exporte pas
   les contraintes, donc deux options : appliquer ces facteurs dans notre script au moment de poser
   les clés (le plus simple), ou cuire avec `anim_utils.bake_action` en visual keying puis couper les
   contraintes (EL4CTEO `bake_action.py`).

**Clips**

5. **Les expressions comme bibliothèque de poses en données.** Un dict `{os: {canal: valeur}}`
   appliqué en mélange partiel sur un sous-ensemble d'os (scenario `procedures.md` P12,
   `apply_library_pose`). `poselib.apply_pose_asset` ne marche pas en headless (il lui faut un
   contexte d'asset). Les poses neutral, happy, surprised, angry et sad se dosent ensuite dans talk
   et listen. Construire chaque pose au maximum de son amplitude, jamais sur l'os de la tête.
6. **Talk : le rythme d'abord.** Procédure P6 (`procedures.md`) : mâchoire en clés CONSTANT,
   ouverte en grand seulement sur les accents, petite ouverture avant la phrase, la forme une image
   avant le son. Les coins rentrent quand la mâchoire s'ouvre, jamais pile au centre, avec une
   légère asymétrie. Sans audio, un rythme de syllabes pseudo-aléatoire suffit (la barbe cache la
   bouche).
7. **Les durées du visage.** Les yeux sautent en 1 à 2 images et précèdent la tête ; les sourcils
   changent en 3 à 10 images ; une réaction vient ≈ 6 images après le stimulus (SKILL.md animation,
   tableau des nombres, et P7 `transitions`). Pour listen : un hochement de tête jamais sur un seul
   axe, avec un retard de la tête de 2 à 3 images dans un cycle (SKILL.md animation §« Lead with one
   part » et étape 6).
8. **Idles vivants et bouclés.** Des « moving holds » (jamais un personnage figé), un décalage de
   1 à 2 images par maillon de chaîne (`offset_keys`, scenario étape 6), et une couche de bruit si
   besoin. Le modificateur NOISE d'une F-curve n'est exporté qu'avec `export_force_sampling`, que
   nous avons déjà. Vérifier la couture de boucle comme le fait `loop_check.py` (EL4CTEO) : comparer
   la pose de la dernière image à celle de la première par os (en degrés et en mètres), et la
   vitesse de part et d'autre de la couture.
9. **Export : ce que nous faisons déjà est confirmé.** Une action par clip, avec un fake user et un
   slot assigné, en mode `ACTIONS` avec échantillonnage forcé, en quaternions, sans os feuilles, une
   seule racine (EL4CTEO export SKILL.md §« Universal pre-export checklist » ; scenario P9).

## 3. Pièges signalés qui nous concernent

- **Une action sans slot ne joue rien et n'est pas exportée** (API 5.x). Assigner l'action ne
  suffit pas : régler `action_slot` (scenario P9 ; EL4CTEO export §Gotchas).
- **`pb.matrix = …` puis `keyframe_insert`** : appeler `scene.frame_set(f)` avant, sinon
  l'évaluation écrase la pose (EL4CTEO animation §Gotchas).
- **Plus de 4 influences** : l'exporteur (`export_influence_nb=4`) tronque sans prévenir.
  Nettoyer, limiter et normaliser après avoir ajouté les os du visage, puis le vérifier
  (`rig_check.py`).
- **Fuites gauche/droite** des poids de sourcil, de paupière et de coin : `strip_opposite_side`
  retire les poids `.L` du côté droit et inversement (`bx_rig.py`). Le contrôle d'asymétrie de
  `rig_check.py` (miroir par KD-tree, échantillonné) se transpose facilement.
- **Roll** : Y suit l'os ; les os miroirs doivent avoir un roll miroir (EL4CTEO rigging §« Bone
  rules », contrôle dans `rig_check.py`).
- **Édition des os** : changer la queue d'un parent déplace la tête d'un enfant connecté, et un os
  connecté ne peut pas être translaté. Les os du visage doivent donc être non connectés (scenario
  §« Blender 5.2 notes » ; EL4CTEO animation §Gotchas).
- **Ne pas animer l'échelle des os** (EL4CTEO animation §« Game animation rules »).
- **Godot** : un GLB compressé avec meshopt échoue à l'import dans Godot 4.7.2 (scenario
  `references/engines.md` §Godot 4, mesuré). Les suffixes `-loop` ne nous servent pas, car la
  boucle est réglée dans le code (`dwarf_view.gd`).
- **Pesée automatique sur un mesh Tripo** : la « bone heat » échoue en silence (renvoie FINISHED),
  d'où le repli sur un proxy voxel (les deux skills). Pour nous, cela confirme qu'il faut peindre la
  région du visage nous-mêmes plutôt que relancer une pesée automatique de tout le corps.
- **Non traité par les skills, à vérifier chez nous** : quand une action ne contient que des os du
  visage, l'export échantillonné écrit-il des pistes pour tous les os ? Si oui, un clip de visage
  écraserait le corps dans Godot, sauf avec un filtre d'`AnimationTree`.

## 4. Verdict : aucun à installer

**Non.** EL4CTEO est propre, vise 5.3 et tourne en headless, mais son pipeline suppose de
regénérer un rig Rigify et de traiter le visage par shape keys. Nous gardons le rig Tripo à
79 articulations et ajoutons quelques os : il faudrait le contourner plutôt que s'en servir. Il
ajouterait aussi plus de 25 skills au contexte. Scenario est le plus riche en savoir-faire (à
relire au besoin), mais il est testé sur 5.2.1, lance des sous-processus, écrit dans un dossier
temporaire et dépend d'autres skills. TerminalSkills est trop générique, et les outils de visage de
sandraschi sont vides. Adapter ces techniques dans nos scripts (`build_dwarf.py`, `fit_pieces.py`,
`check_dwarf.py`) demande moins de code que de brancher l'un d'eux.
