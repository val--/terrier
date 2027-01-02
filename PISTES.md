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

## Autres envies (notées en décembre 2026)

- **Les rêves d'un nain**, dans sa propre vue, pendant qu'il dort.
- **La fatigue et le bonheur** : les échelles usent ceux qui y montent toute la journée, les salles
  hautes plaisent.
- **Dehors** : papillons le matin, étoile filante la nuit, bêtes sauvages la nuit.
- **Des wagonnets** qui remontent la pierre : le jeu est vertical, le transport devrait l'être aussi.
- **Une interface qui s'enrichit** : des cadrans et des pièces de machine qui apparaissent avec les
  découvertes du nain savant.
