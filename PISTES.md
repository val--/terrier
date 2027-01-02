# Terrier : pistes à creuser

Des idées notées pour ne pas les perdre. Rien ici n'est tranché ni commencé : chaque piste est à
consolider avant d'être conçue, puis passe dans `DESIGN.md` une fois décidée.

## La Guilde et les expéditions (notées le 27 décembre 2026)

Les trois pistes forment une boucle : la guilde lance une expédition, l'expédition fonde une
colonie, la colonie produit et découvre, et ce qu'elle gagne renforce l'expédition suivante.

### 1. Un hub : la « Guilde des Marchands Nains »

- Le joueur est accueilli par ce hub, d'où il lance des expéditions.
- Une expédition aboutit à la création d'une colonie.
- L'endroit se choisit sur une carte, avec des critères de « facile » à « difficile », et des
  récompenses à la clé.

À creuser :

- Qu'est-ce qui rend un endroit difficile ? Le pilier « exigeant mais juste » demande que le joueur
  le sache avant de partir : la carte doit annoncer les dangers.
- Quelles récompenses, et quand : à l'arrivée, à un objectif atteint, au retour ?
- Quand une expédition est-elle finie ? Peut-on revenir à une ancienne colonie, en garder
  plusieurs, en perdre une ?
- Le hub est-il un simple écran (carte, contrats, départ) ou un lieu en 3D où l'on voit ses nains ?

### 2. Un nain savant dans chaque colonie

- Dans chaque partie, un nain pourrait être spécialisé dans les découvertes scientifiques ou
  l'observation de l'environnement, pour débloquer des choses.

À creuser :

- Que débloque-t-il : des outils, des constructions, des recettes, des informations sur le
  sous-sol (signes d'eau, de minerai, d'éboulement) ?
- Comment apprend-il : en observant ce que la colonie met au jour (cavernes, roches, créatures),
  ou à un poste de travail, avec le temps ? La première façon sert le pilier du sous-sol inconnu.
- Est-ce un métier fixe, ou une compétence que tout nain peut développer ? Que se passe-t-il si la
  colonie n'a plus de savant ?
- Ce qui est découvert reste-t-il dans la colonie, ou la guilde le garde-t-elle ?

### 3. L'artisanat et la vente

- Créer des objets et les vendre rapporte de l'argent.
- Cet argent renforce les expéditions suivantes. Exemple : commencer la partie suivante avec un
  chien de chasse et 5 rations de légumes en plus.

À creuser :

- Que fabrique-t-on d'abord, avec les seules pierres et bûches d'aujourd'hui ?
- À qui vend-on, et comment les objets partent-ils : une caravane de la guilde, un retour
  d'expédition ?
- Comment éviter que les premières parties soient trop dures, ou les suivantes trop faciles ?
  Des départs variés plutôt que toujours plus forts, par exemple.
- L'exemple suppose des animaux (chien de chasse) et des sortes de nourriture (légumes) : ni les
  uns ni les autres n'existent.

### Liens avec ce qui est déjà prévu

- « Les expéditions » et « le nain voyageur » de `DESIGN.md` (section « Plus tard ») : le hub leur
  donnerait un lieu. Un nain qui revient à la guilde et repart garderait son identité, ses
  compétences et ses souvenirs.
- Il faudra une sauvegarde au-dessus de celle d'une partie : la guilde, son argent, ses nains, ses
  découvertes.
- Ordre possible : l'artisanat dans une seule partie d'abord (il a un sens sans le hub), puis le
  savant, puis la guilde et sa carte, qui ont besoin des deux.

## Un cycle jour / nuit (noté le 27 décembre 2026)

- Le jour et la nuit se succèdent, et changent l'éclairage à l'extérieur et l'ambiance.

À creuser :

- La nuit doit rester lisible : on doit toujours voir les nains, les ordres et le relief.
- Combien de temps dure un jour ? Celui que voit le joueur dure 15 minutes de jeu (`DAY_TICKS`,
  `day.rs`), et l'heure est affichée. Celui sur lequel sont réglés les besoins des nains en dure 10
  (`NEEDS_DAY_TICKS`, `needs.rs`).
- Est-ce seulement une ambiance, ou les nains changent-ils de rythme : dormir la nuit, rentrer,
  travailler dehors plus lentement ?
- Quelles lumières dehors la nuit : les lampes de casque, qui n'éclairent aujourd'hui que ce qui
  est creusé, des torches ou des lanternes à poser ?
- Sous terre, rien ne devrait changer, sauf la lumière qui tombe par les ouvertures.

## Bâtir à l'extérieur (noté le 29 décembre 2026)

- Construire des pièces et des bâtiments en surface, et pas seulement creuser des salles.
- Le joueur choisit les matériaux, le toit, la forme, etc.

À creuser :

- L'outil doit rester aussi simple que l'outil Salle : tracer le sol, tirer les murs et le toit dans
  la coupe, avec les mêmes étiquettes d'état et les mêmes boutons. Est-ce le même outil, qui creuse
  sous terre et bâtit dehors, ou un second ?
- Quels matériaux d'abord : la pierre et le bois, que la colonie a déjà ? Changent-ils seulement
  l'aspect, ou aussi la solidité, la chaleur, le bonheur des nains ?
- Quels toits (plat, à une pente, à deux pentes) et quelles formes : le rectangle d'abord, puis des
  pièces accolées, des étages ? Comment voit-on l'intérieur : la coupe par niveau suffit-elle ?
- Portes et fenêtres : posées d'office comme l'entrée d'une salle, puis déplaçables à la souris ?
- Comment les nains montent-ils les murs hauts et le toit : échafaudage, échelle provisoire ?
- À quoi sert un bâtiment plutôt qu'une salle creusée : s'abriter en attendant de creuser, stocker,
  accueillir des marchands, loger un atelier ?
- L'outil Combler pose déjà un sol, une pierre par bloc : les murs pourraient partir de là.

## Descendre et monter autrement (étudié le 23 décembre 2026)

**L'échelle posée, en rondins.** L'échelle d'aujourd'hui se creuse dans la roche ; celle-ci se
dresserait dans le vide.

- Un seul objet pour toute sa hauteur, un rondin par niveau. Elle tient sur un sol, et son sommet
  doit donner sur une case où l'on tient debout.
- Le même outil Échelle : il creuse les niveaux de roche et pose dans le vide, sans que le joueur
  ait à choisir. Même vitesse de montée que l'échelle creusée.
- Un nain va chercher les rondins ; s'il n'y en a pas, l'ordre attend. Ce serait la première vraie
  construction du jeu. Elle apparaît de bas en haut.
- On refuse de creuser sous son pied.
- Elle sert à entrer dans une caverne par son plafond, à monter au milieu d'une grande salle ou
  sur une corniche en surplomb.

**La perche de pompier.** Une case, à la descente seulement, 2 à 3 ticks par niveau.

- Il faut son signe, son modèle et une pose de glissade (l'icône existe : `godot/ui/icons/pole.svg`).
- Ce serait le premier passage à sens unique : revoir l'accessibilité, le réveil des ordres qui
  attendent et la règle qui évite de piéger un nain.
- On refuse une perche dont le pied n'a aucun chemin pour remonter.

**Ce que les autres jeux apprennent sur les escaliers.**

- Un signe propre à l'escalier sur chaque niveau qu'il traverse.
- Sous la coupe, montrer un ou deux niveaux, pas plus.
- Montrer d'avance ce qu'un ordre va faire.
- La coupe verticale manque presque partout : c'est une force à garder.

## « Ça d'abord » : choisir ce qui passe avant (noté le 2 janvier 2027)

- Le joueur désigne une zone ou une salle déjà ordonnée, et les nains la font avant le reste.
- La simulation sait déjà le faire : chaque ordre a une priorité de 1 à 7 (`Sim::set_priority`), mais
  rien dans le jeu ne permet de la changer. Tous sont à 4, et c'est la distance qui décide.

À creuser :

- Un simple « d'abord » (oui ou non) plutôt que sept degrés ? Faut-il aussi un « plus tard » ?
- Le geste : un outil que l'on glisse comme Annuler, un bouton sur l'étiquette de la salle, ou les deux ?
- Comment voit-on sur la scène ce qui passe avant, sans charger les marques des ordres ?
- Un nain déjà au travail finit-il son bloc avant d'y aller ? C'est le cas aujourd'hui.
- Le transport vient après tous les ordres qu'un nain peut prendre : tant qu'il en reste pour tous,
  personne ne range. Faut-il pouvoir le faire passer avant, lui aussi ?

## Des nains qui ont leurs goûts, leurs amis et leurs affaires (noté le 2 janvier 2027)

- **Des émotions et des goûts** qui pèsent sur ce qu'un nain fait : l'un n'aime pas travailler dehors, un
  tire-au-flanc préfère bavarder avec ses amis.
- **Des relations** entre eux : ami, neutre, ennemi, amoureux.
- **Un équipement** : une tenue choisie selon ses goûts ou la nature de son travail. Elle s'use, et son état
  joue sur l'humeur : un vieux pantalon, des bottes abîmées à force de marcher sur la roche.

### Étude : ce que l'équipement demande au jeu

Aujourd'hui, l'habit n'est qu'une apparence. La simulation n'en sait rien : il est tiré de la graine et du
rang du nain, et les choix du joueur sont gardés à côté de la sauvegarde. Il y a une tenue d'une seule
pièce, du cou aux pieds, et un chapeau.

1. **L'objet appartient à la simulation, l'image reste à la vue.** La simulation dit ce qu'il porte et dans
   quel état ; la vue choisit le modèle et les couleurs. Le choix fait dans la penderie devient alors une
   préférence, pas l'objet lui-même.
2. **Peu d'emplacements** : tête, corps, pieds, peut-être les mains. Chacun porte une chose, avec une sorte,
   une usure, et plus tard une qualité ou son fabricant.
3. **L'usure se compte aux moments qui existent déjà** : un pas terminé use les bottes, plus vite sur la
   roche que sur l'herbe ; un coup de pioche use la tenue. Rien à calculer à chaque instant, et la
   simulation reste rapide et rejouable.
4. **Peu de paliers visibles** : neuf, usé, abîmé. Cela se voit sur le nain (teinte, accrocs) et se lit d'un
   coup d'œil. L'humeur ne bouge qu'au passage d'un palier : c'est juste, et facile à expliquer au joueur.
5. **Se changer est une activité** comme manger ou dormir : aller chercher, réserver, enfiler. Il faut un
   endroit où les habits attendent, et quelqu'un qui les fabrique ou les répare.

À faire avant, le moment venu :

- L'apparence et le visage gardés par l'identité du nain, et non par son rang dans la liste (défaut connu,
  dans `docs/todo.md`).
- Des bottes et un pantalon séparés de la tenue, si chacun doit s'user de son côté. Le modèle de la tenue de
  mineur est d'un seul tenant : c'est du travail de modélisation.
- Chaque pièce portée en plus coûte à l'affichage, pour chaque nain. Une nouvelle pièce doit garder les mêmes
  os, dans le même ordre, que le corps : elle partage alors son calcul. Les sourcils, qui en ont trois de
  moins, ne le peuvent pas.

### Étude : où les goûts et les relations pèsent

- **Un seul endroit où un nain classe ce qu'il peut faire.** Aujourd'hui la simulation classe ensemble tous
  les nains et tous les ordres, par priorité puis par distance. Un goût y devient un détour en plus, propre
  au nain : « dehors me coûte dix pas ». Il départage, il ne bloque jamais un ordre du joueur.
- **Trois questions à garder séparées** : ce qui est possible (le chemin), ce qui est déjà pris (les
  réservations), ce qu'il préfère. Seule la troisième change d'un nain à l'autre, et les calculs partagés
  des deux premières restent valables.
- **L'humeur est une somme de raisons**, chacune avec son texte et sa durée (« bottes abîmées », « a bavardé
  avec un ami »). Le joueur lit pourquoi un nain va mal.
- **Les relations se gardent par paire, et seulement quand elles ne sont pas neutres.** Elles changent lors
  d'un événement : une conversation, un repas côte à côte, un service.

À creuser :

- Jusqu'où un nain mécontent peut-il refuser ? Le pilier « exigeant mais juste » demande qu'il prévienne avant.
- Combien de goûts par nain ? Deux ou trois, bien visibles, valent mieux que dix.
- Le joueur habille-t-il chaque nain, ou donne-t-il une règle (« les mineurs en tenue de mineur »), chacun
  faisant à son goût le reste du temps ?
- Par quoi commencer ? Proposition : l'humeur et ses raisons, avec ce qui existe déjà (faim, sommeil,
  bavardages), puis les goûts, puis les relations, puis l'équipement, qui demande aussi un artisanat.

## Autres envies (notées en décembre 2026)

- **Les rêves d'un nain**, dans sa propre vue, pendant qu'il dort.
- **La fatigue et le bonheur** : les échelles usent ceux qui y montent toute la journée, les salles
  hautes plaisent.
- **Dehors** : papillons le matin, étoile filante la nuit, bêtes sauvages la nuit.
- **Des wagonnets** qui remontent la pierre : le jeu est vertical, le transport devrait l'être aussi.
- **Une interface qui s'enrichit** : des cadrans et des pièces de machine qui apparaissent avec les
  découvertes du nain savant.
