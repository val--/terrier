# Terrier : document de conception

Une page. Ce qui est tranché, ce qui ne l'est pas, ce qu'on ne fait pas.
Dernière mise à jour : 18 décembre 2026.

## L'idée

Une petite colonie de nains creuse, s'installe et s'agrandit sous terre. On s'attache à chacun
d'eux, et le sous-sol cache des richesses et des dangers qu'on découvre en creusant. Inspiré de
Dwarf Fortress, sans en reproduire ni l'ampleur ni l'interface.

## Piliers

1. **Une communauté, pas des robots.** Chaque nain a un nom, un caractère, des compétences et une
   histoire. Il choisit ses tâches lui-même, et le joueur peut toujours savoir pourquoi il fait ce
   qu'il fait.
2. **Exigeant mais juste.** La difficulté vient des décisions du joueur, jamais d'un tirage au
   sort :
   - chaque danger s'annonce avant de frapper (fissures, suintements, traces) ;
   - chaque malheur a une cause que le jeu explique ;
   - le hasard porte sur ce qu'on trouve, pas sur la réussite d'un bon plan ;
   - la pression vient de besoins qui se concurrencent (nourriture, eau, sécurité, moral,
     minerai) ;
   - un revers coûte mais se rattrape ;
   - la mort est possible, au bout d'avertissements ignorés ;
   - un même danger se comporte toujours de la même façon.
3. **Le sous-sol est inconnu.** On ne voit que ce qui a été creusé ou aperçu. Les découvertes
   (minerais, cavernes, eau, ruines, créatures) font avancer la partie. La profondeur sert de
   curseur de risque : plus bas, c'est plus riche et plus dangereux.
4. **Micro-gestion facultative.** Le joueur donne des intentions (creuser ici, priorité à
   ceci). Les nains s'organisent seuls, et le joueur peut reprendre la main sur un nain s'il le
   veut.

## Échelle

On commence avec 2 ou 3 nains, chacun bien distinct. La colonie grandit jusqu'à 40 ou 50 nains
au maximum. Les outils de gestion (priorités, groupes, panneau « pourquoi ») doivent tenir à 50
nains sans tout faire à la main. Côté technique, il faut tenir 50 nains qui cherchent leur
chemin en même temps, pas des centaines.

## Plus tard (prévu, pas maintenant)

- **Le nain voyageur.** Un nain peut quitter une partie et en rejoindre une autre, avec son
  identité, ses compétences, ses souvenirs et ses affaires. Sa première version est un fichier
  exporté, sans serveur. Dès maintenant, un nain forme un bloc à part que l'on peut sortir de la
  partie.
- **Les expéditions** hors de la carte, qui rejoignent le nain voyageur.
- **La Guilde des Marchands Nains**, un nain savant, l'artisanat et la vente : des pistes à
  creuser, notées dans `PISTES.md`.
- **Le rendu soigné des nains** : visages, expressions, animations, éditeur complet. Le travail
  en pause est sur la branche `wip/dwarf-face`, et les pistes sont dans
  `assets/concept/dwarf-variants/ETUDE.md`.
- **Une vue à la première personne** : les modèles devront alors tenir en gros plan.

## Hors du jeu (pour l'instant)

- Le multijoueur et tout serveur. On fait le solo d'abord.
- Les raids d'autres joueurs.
- Une simulation au niveau de Dwarf Fortress (fluides complets, anatomie détaillée, des
  centaines de nains).

## Règles techniques

- **Une simulation indépendante.** `crates/sim` ne dépend ni de Godot ni de l'affichage, et se
  teste seule.
- **Une simulation déterministe.** Le hasard est tiré de la graine de la partie : même graine et
  mêmes ordres donnent le même état. Un test le vérifie.
- **Un journal des événements avec leurs causes.** C'est la base des explications « pourquoi
  c'est arrivé ».
- **Les dangers passent par un état visible avant de frapper.**

## Prochain jalon : le prototype de validation

Il doit montrer que 3 nains autonomes dans un sous-sol inconnu, avec deux dangers justes,
donnent déjà envie de jouer :

1. **Plusieurs nains et des tâches.**
   - Les ordres de creusage deviennent des tâches, et chaque tâche est réservée par un seul nain.
   - Les tâches sont attribuées automatiquement, par proximité et par priorité.
   - Creuser et creuser vers le bas se donnent aussi sur un rectangle, par un glisser : chaque
     bloc qu'un clic aurait accepté devient une tâche, et aussi chaque bloc qu'un nain atteindra
     une fois creusés les autres blocs du rectangle et les ordres déjà donnés (une salle tracée
     dans la roche se commande d'un seul geste) ; les autres sont ignorés. Un clic sur un bloc
     hors d'atteinte reste refusé. Plusieurs nains s'y répartissent, chacun sur son bloc.
   - La règle anti-piège s'applique à chaque nain.
   - Un test de déterminisme vérifie que la même partie se rejoue à l'identique.
2. **Le sous-sol inconnu.**
   - La simulation retient, pour chaque bloc, s'il est connu.
   - Les nains ne prévoient pas de trajet à travers l'inconnu.
   - À l'écran, ce qui est inconnu s'affiche comme de la roche pleine.
   - La génération du monde place quelques points d'intérêt.
3. **Deux dangers.**
   - L'éboulement : un plafond trop large sans soutien → fissures → effondrement après un délai.
   - La poche d'eau : des blocs humides visibles avant de la percer.
   - Pour les deux, le journal donne la cause.
4. **Deux besoins : le sommeil et la faim.**
   - Fait : chaque nain a deux jauges. Basse, le besoin prend son temps libre ; urgente, il passe
     avant les ordres : le nain quitte sa tâche entre deux coups, la tâche garde les coups donnés.
   - Fatigué, il dort par terre, faute de lit, hors des blocs à creuser.
   - La nourriture : des rations en vrac, en tas près du départ (cinq jours de vivres), qui se
     transportent comme les pierres. Les baies des buissons
     en redonnent : un nain sans rien à faire va en cueillir, sans ordre.
   - Une seule sanction : jauge vide, il creuse plus lentement. Pas de mort pour l'instant.
   - Plus tard : le chariot de départ comme stock, les champignons des cavernes, des sanctions
     par paliers (refus des ordres, puis la mort après plusieurs jours de manque, sa cause dans
     le journal).
   - Le moral, la soif, les lits, la cuisine et l'agriculture viennent après le prototype.

Pas de nouveau travail sur l'éditeur de personnage, les visages ou le multijoueur avant que ce
jalon tourne.

## Ressources : la première boucle

Tranché le 15 décembre 2026 :

- Chaque bloc de roche creusé donne exactement une pierre ; la terre ne donne rien.
- Les rochers et les arbres restent du décor (les arbres jusqu'à l'abattage, ci-dessous).

Règles choisies :

- La pierre tombe sur la case où se tient le nain quand le bloc part, quel que soit l'ordre
  (creuser, creuser vers le bas, rampe montante ou descendante, la hauteur libre d'une rampe
  comprise) : une case où il a marché, donc atteignable, jamais le bloc lui-même.
- Les objets posés ne bloquent rien, et une case en porte autant qu'on veut, d'un seul type.
  Ils ne reposent que sur un sol plat (pas une rampe, ni une case de zone, ni à côté d'un autre
  type) : posés ou tombés là où ils ne vont pas, ils vont à la case la plus proche où ils vont
  (18 décembre 2026).
- Quand le sol sous des objets disparaît, ils tombent tous jusqu'à la première case en dessous
  qui les porte (un sol ou une rampe) : rien ne se perd, rien ne se double, rien ne flotte.
- Les objets ne sont que dans des cases connues : ils naissent aux pieds d'un nain et tombent
  dans ce que le creusage vient de révéler.
- Zone de stock : des cases posées par le joueur (touche 5, un rectangle tiré sur un niveau),
  chacune avec une pile de 5 objets d'un seul type au plus. Une case de zone est un sol plat
  connu, sans rampe, arbre ni rocher ; les autres cases du rectangle sont ignorées. Un glisser
  qui part d'une case de zone retire les cases du rectangle : il n'existe pas d'annulation
  d'ordre à imiter, et cela évite une touche de plus.
- Les ordres de creusage restent permis sur le sol d'une case de zone. Quand ce sol est creusé
  ou taillé, la case quitte la zone et sa pile redevient des objets posés, qui tombent par la
  règle ci-dessus. Les objets posés sur une case qui entre dans la zone restent posés.
- Transport : un nain sans tâche, une fois toutes les tâches offertes, prend un transport (il
  quitte son temps libre). Il réserve dès le départ un objet posé qu'il peut atteindre et une
  place libre dans une pile de la zone qu'il peut atteindre, le plus proche de lui puis la place
  la plus proche de l'objet dans une pile commencée, sinon dans une case vide : les piles se
  complètent avant qu'une autre commence (18 décembre 2026). Creuser passe toujours avant, le temps libre après ; un porteur
  finit son transport avant de prendre une tâche. C'est un travail à part, pas une tâche de la
  liste : la liste et ses priorités restent celles du creusage, et rien ne change sans zone.
- Un objet à la fois : il presse le pas vers l'objet, marche en le portant (deux allures,
  ci-dessous). Les cases de ramassage et de dépôt sont les fins
  de ses marches, tenues comme celles de tout marcheur ; il ne s'arrête jamais avec ce travail,
  et compte comme travailleur (un nain libre arrêté là s'écarte).
- Une pierre déjà dans la zone n'est jamais transportée de nouveau. Sans place libre, personne
  ne transporte : le reste demeure posé et les nains retournent au temps libre. La livraison qui
  remplit la dernière place alors qu'il reste des objets posés le dit une fois au journal.
- Quand la case de dépôt quitte la zone, se remplit ou devient inatteignable, il va vers une
  autre place libre ; sans place, il pose l'objet sur sa propre case (avant le ramassage, il
  renonce). Un objet tombé avec son sol, il le suit ; un objet devenu inatteignable, il y
  renonce. Une partie sauvegardée en plein transport reprend à l'identique.
- Format de sauvegarde 8 (l'ordre d'abattage et les bûches, ci-dessous) ; le 7, qui n'a ni l'un
  ni l'autre, se lit tel quel ; le 6 est refusé, comme les anciens formats avant lui.

Abattage, 16 décembre 2026 :

- Outil 6, « Fell » : un clic sur un arbre l'ordonne abattu ; un glisser ordonne tous les arbres
  que la carte montre dans le rectangle. Arbre inatteignable refusé ; pas d'annulation.
- Un ordre d'abattage est une tâche comme un creusage, de la même classe : même priorité, classée
  avec les creusages par distance puis ancienneté, un nain par tâche et par case de travail.
- Le nain frappe 5 coups (3 s), autant qu'un bloc de roche, le creusage le plus long : un vrai
  travail, jamais plus long que le bloc le plus dur. L'arbre disparaît, sa case devient un sol
  ordinaire ; aucun bloc ne change, donc l'abattage n'enferme personne.
- Trois bûches par arbre (deux avant les arbres hauts, ci-dessous), posées sur sa case, un nouveau
  type d'objet : elles tombent, s'empilent par 5 et se transportent comme les pierres ; une pile
  ne mélange jamais pierres et bûches.
- Hors champ : repousse, souches, essences, usages du bois, rochers, filtres de zone.

Arbres hauts, 17 décembre 2026 :

- Un arbre est un vrai objet de plusieurs niveaux, d'une seule taille : 3 ou 4 niveaux, tirés de
  sa position (jamais du hasard de la génération : terrain, cavernes et arbres d'une graine
  restent les mêmes). Un tronc d'une case de large, une couronne sur les 8 cases autour du tronc
  à ses deux niveaux du haut, là où il y a de l'air. Rien de cela n'est sauvegardé : tout se
  déduit de la case de l'arbre.
- Le tronc bloque la marche à chaque niveau qu'il occupe ; la couronne ne bloque rien et n'a
  aucun effet de jeu.
- Abattre un arbre enlève tronc et couronne à tous les niveaux d'un coup ; le temps d'abattage ne
  change pas.
- Carte : `♣` au niveau de l'arbre, son tronc `○` aux niveaux au-dessus, ses feuilles `♧` sur le
  bord de sa couronne (dans un bosquet, le sol dessous). Ce qui appartient au niveau (sol, rampe,
  mur, zone) l'emporte ; nains, objets et ordres sont dessinés par-dessus les feuilles : retrouver
  un nain compte plus qu'elles. Les feuilles sont d'un vert ombré, plus sombre que tout signe du
  niveau : un bosquet passe derrière.
- Creuser le bloc sous un arbre est refusé (« abattre l'arbre d'abord ») ; à côté du tronc, on
  creuse comme partout.
- 3D : l'arbre fait 3 ou 4 m, deux allures (feuillu rond, conifère). La coupe de niveau le
  tranche comme le terrain : rien au-dessus de la coupe, tronc et couronne coupés montrent leur
  coupe, un arbre dont le pied est au-dessus du niveau disparaît. Abattu, il tombe loin du nain,
  ou sur un côté libre, jamais à travers le terrain.

Deux allures, 18 décembre 2026 :

- Sur le plat, un nain marche (8 ticks par case) ou presse le pas (5 ticks). Il presse le pas
  vers la case de travail d'un ordre (creuser, creuser vers le bas, rampes, abattage), vers un
  objet qu'il va transporter, les mains vides, et vers la nourriture quand sa faim est urgente.
  Il marche en portant un objet, fatigué (sommeil sous son seuil bas), sur son temps libre, pour
  aller dormir et pour aller manger quand il n'a que faim.
- Les pentes ne dépendent pas de l'allure : descendre une rampe prend 5 ticks, la monter 12 ;
  les escalades ne changent pas. Les chemins ne changent pas non plus : aucun détour pour
  profiter d'une pente rapide.
- L'allure se décide au début de chaque pas : un nain qui ramasse un objet ralentit au pas
  suivant.

## Questions ouvertes

- Le moral : il a besoin de relations entre nains et d'événements. C'est le cœur de
  l'attachement, à concevoir après le prototype.
- Objets et stocks au-delà des pierres et du stock de nourriture : quand et sous quelle forme ?
- Une version web : faut-il garder `crates/sim` compilable en WASM dès maintenant ?
