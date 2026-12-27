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
- Combien de temps dure un jour ? Le jeu a déjà une durée de jour pour les besoins des nains
  (`DAY_TICKS`, 10 minutes de jeu), mais n'affiche aucune heure.
- Est-ce seulement une ambiance, ou les nains changent-ils de rythme : dormir la nuit, rentrer,
  travailler dehors plus lentement ?
- Quelles lumières dehors la nuit : les lampes de casque, qui n'éclairent aujourd'hui que ce qui
  est creusé, des torches ou des lanternes à poser ?
- Sous terre, rien ne devrait changer, sauf la lumière qui tombe par les ouvertures.
