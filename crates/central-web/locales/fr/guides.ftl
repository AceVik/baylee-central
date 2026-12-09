# Guides : des pages qui répondent à ce que les joueurs cherchent (docs/proposals/frontend-rewrite.md §29).
# Le jeu n’est nommé que comme ce dont Baylee est un jeu de fan ; Baylee est le sujet.

foot-guides = Guides
guide-questions = Questions et réponses
guide-more = Autres guides
guide-cta = Télécharger Baylee gratuitement
guide-cta-note = Windows, macOS et Linux · gratuit et open source · aucun compte nécessaire pour jouer hors ligne

## /commander
title-commander = Jouer à Commander (EDH) gratuitement sur PC, avec IA
desc-commander = Jouez à Commander sur Windows, macOS ou Linux : tables de 2 à 8 joueurs, IA maison à chaque place libre, règles vérifiées. Gratuit, open source, hors ligne.
commander-crumb = Commander
commander-eyebrow = Commander · EDH
commander-title = Jouer à Commander (EDH) sur votre ordinateur
commander-lead = Baylee est un jeu de fan gratuit pour Magic: The Gathering avec Commander intégré : des tables de deux à huit joueurs, l’IA maison à chaque place libre, et un moteur de règles qui gère la zone de commandement, la taxe du commandant et les dégâts de commandant, pour que votre table parle de la partie et pas des règles.
commander-table-title = Une table Commander de deux à huit joueurs
commander-table-body =
    Créez une table et choisissez le modèle <b>Commander</b> : chaque joueur commence à 40 points de vie, et l’hôte règle le reste. De deux à huit places, en chacun pour soi ou par équipes, même des équipes inégales comme trois contre deux, le nombre de mulligans gratuits de chacun, et des points de vie de départ différents pour une place si votre groupe de jeu aime ça ainsi.

    Chaque joueur choisit son deck à sa propre place ; l’hôte choisit les decks des joueurs IA. Le modèle <b>Mixte</b> permet à des decks de formats différents de se rencontrer à une même table, et sur une gateway, l’hôte décide si des spectateurs peuvent regarder.
commander-ai-title = L’IA maison prend chaque place libre
commander-ai-body =
    Pas de pod ce soir ? Donnez les chaises vides à l’IA maison et jouez une partie à quatre tout seul, hors ligne et sans compte. Chaque place d’IA a son propre niveau, de <i>Novice</i>, qui garde toutes ses mains de départ, à <i>Expert</i>, qui prépare une attaque face à plusieurs adversaires et se demande ce que chacun pourrait riposter. <ai>Jouer contre l’ordinateur</ai> explique chaque niveau.

    Sur une gateway, une place peut aussi accueillir un modèle de langage que vous connectez avec votre propre clé : un pod de quatre peut donc être vous, un ami, l’IA maison et un modèle.
commander-rules-title = Zone de commandement, taxe du commandant et dégâts de commandant
commander-rules-body =
    Le moteur de règles de Baylee suit les règles complètes de Magic, dont font partie celles de Commander. Votre commandant commence dans la zone de commandement et coûte deux de plus chaque fois que vous l’y avez lancé. Quand il irait dans votre main ou votre bibliothèque, ou vient d’aller au cimetière ou en exil, la partie demande s’il retourne plutôt dans la zone de commandement. Le moteur compte les blessures de combat que chaque commandant inflige à chaque joueur, et 21 d’un même commandant mettent fin à la partie de ce joueur.

    Deux commandants dirigent ensemble là où leurs cartes le disent : Partner, Background, Friends forever et Doctor’s companion. À chaque instant, la table vous propose exactement ce que vous avez le droit de faire, si bien que personne n’a à chercher à qui est la priorité ni quelle capacité déclenchée va sur la pile en premier.
commander-deck-title = Construire et vérifier votre deck Commander
commander-deck-body =
    L’éditeur de decks cherche parmi toutes les cartes que Baylee sait jouer pendant que vous tapez, avec la syntaxe de recherche que les joueurs connaissent : <code>is:commander</code> trouve les créatures qui peuvent diriger un deck, <code>id:</code> restreint la réserve à une identité de couleur. Il vérifie un deck Commander en direct : 100 cartes avec les commandants, un seul exemplaire de chaque carte sauf les terrains de base, et chaque carte dans l’identité de couleur des commandants, faces arrière des cartes à deux faces comprises. Un deck pas encore légal peut quand même être enregistré ; l’éditeur indique ce qui cloche.

    Collez une liste exportée de Moxfield ou écrite en lignes « 1 Nom de la carte », ou partez d’un deck préconstruit dont toutes les cartes fonctionnent. La liste officielle des cartes bannies en Commander est là, et votre groupe de jeu peut tenir sa propre liste de bannissements maison.
commander-online-title = Entre amis en ligne, ou en classé
commander-online-body =
    Les tables en ligne vivent sur des <gateways>gateways</gateways>, des serveurs que n’importe qui peut faire tourner. Baylee Sanctuary est ouverte à tous avec un compte gratuit, et un groupe de jeu peut faire tourner la sienne. Amis, invitations à une table et chat chiffré de bout en bout viennent avec le compte, et un joueur qui perd la connexion a trois minutes pour revenir à sa place.

    En <ranked>jeu classé</ranked>, Commander est l’un des trois formats : des duels à deux joueurs à 40 points de vie, un Elo pour chaque joueur et chaque deck, des saisons et des classements publics.
commander-limits-title = Ce qui n’existe pas encore
commander-limits-body =
    Baylee est en bêta ouverte, et le dit sans détour. La plupart des cartes de Magic se jouent exactement comme imprimées, mais pas encore toutes : la page d’accueil montre <cards>combien la dernière version en connaît</cards>. Brawl, Oathbreaker et Planechase ne sont pas construits. Le jeu tourne sur Windows, macOS et Linux ; il n’existe pas encore de version pour le navigateur ni pour le téléphone, et ses menus sont en anglais et en allemand.
commander-q1 = Commander est-il gratuit dans Baylee ?
commander-a1 = Oui. Baylee est gratuit et le reste : pas de paywall, pas de boosters, pas de publicité. Vous ne collectionnez pas non plus les cartes ; l’éditeur de decks propose toutes les cartes que Baylee sait jouer.
commander-q2 = Puis-je jouer à Commander contre l’ordinateur, hors ligne ?
commander-a2 = Oui. Choisissez « Play offline », créez une table avec le modèle Commander et donnez les places libres à l’IA maison. Il ne vous faut ni compte ni connexion internet.
commander-q3 = Combien de joueurs peut accueillir une table Commander ?
commander-a3 = De deux à huit, personnes et joueurs IA dans n’importe quel mélange, en chacun pour soi ou par équipes.
commander-q4 = Puis-je utiliser une liste de deck de Moxfield ou d’un autre site ?
commander-a4 = Oui. Copiez la liste sous forme de texte, avec l’export de Moxfield ou en lignes « 1 Nom de la carte », et collez-la dans l’éditeur de decks. Baylee ne récupère pas lui-même les decks sur des sites web.

## /play-vs-ai
title-play-vs-ai = Jouer à MTG contre l’ordinateur : IA gratuite, hors ligne
desc-play-vs-ai = Entraînez-vous à Magic: The Gathering contre une IA maison à six niveaux, hors ligne et sans compte, en duel ou en Commander. Gratuit pour Windows, macOS et Linux.
vsai-crumb = Contre l’IA
vsai-eyebrow = L’IA maison
vsai-title = Jouer à Magic: The Gathering contre l’ordinateur
vsai-lead = Pas de groupe de jeu ce soir ? L’IA maison de Baylee joue avec vous des duels et du Commander sur votre ordinateur, hors ligne et sans compte, au niveau que vous choisissez : cinq niveaux loyaux, de Novice à Expert, et Seer, qui triche exprès en regardant.
vsai-offline-title = Hors ligne, gratuit, sans compte
vsai-offline-body =
    <download>Téléchargez Baylee</download>, lancez-le, choisissez « Play offline », et vous êtes à une table. Pas de compte, pas de connexion internet, rien à acheter. L’éditeur de decks fonctionne aussi hors ligne et garde vos decks sur votre ordinateur, et les vingt dernières parties contre l’IA maison sont conservées comme rediffusions que vous pouvez revoir depuis n’importe quelle place.

    Un duel est le départ le plus rapide ; une table avec le modèle Commander accueille jusqu’à huit joueurs, avec autant de joueurs IA que vous voulez.
vsai-levels-title = Six niveaux, de Novice à Seer
vsai-levels-body =
    <b>Novice</b> garde toutes ses mains de départ, dépense tout son mana et échange ses créatures une par une : un adversaire contre qui apprendre le jeu.

    <b>Casual</b> examine sa main de départ pour les premiers coups et ses couleurs, mais dépense encore tout son mana.

    <b>Steady</b> met les terrains en trop au fond de sa bibliothèque, garde du mana pour un contresort et retient un sort de combat jusqu’à ce que les blocages soient déclarés.

    <b>Sharp</b> évalue des attaques entières et toutes les façons de les bloquer, blocages multiples compris, et produit du mana pour une capacité quand elle en vaut le prix.

    <b>Expert</b> simule aussi ce que les adversaires survivants pourraient riposter et évalue une attaque d’après les points de vie qu’elle laisse.

    <b>Seer</b> joue comme Expert mais connaît la main et la liste de deck de chaque adversaire, ainsi que les trois cartes suivantes de chaque bibliothèque. C’est injuste exprès, signalé comme tel partout, et aucune table ne le choisit à votre place.
vsai-fair-title = Il joue selon les mêmes règles et ne voit que ses propres cartes
vsai-fair-body =
    Chaque niveau sauf Seer joue d’après la vue de sa propre place et sa propre liste de deck, exactement ce qu’une personne assise là saurait. Il utilise le même moteur de règles que vous, donc il ne peut faire que ce que les règles permettent, et le moteur vérifie chacun de ses coups comme les vôtres. Une partie est déterministe : la même partie rejouée donne le même résultat.
vsai-tables-title = Un pod complet, une partie par équipes ou une série de défis
vsai-tables-body =
    Chaque chaise vide peut accueillir l’IA maison, chacune à son niveau. Jouez une partie de <commander>Commander</commander> à quatre contre trois IA, un deux contre deux avec une IA comme coéquipière, ou un chacun pour soi à huit. L’hôte choisit les decks des joueurs IA, vous pouvez donc tester votre nouveau deck contre ceux qu’il doit battre.
vsai-model-title = Un modèle de langage à la table
vsai-model-body =
    À une table sur une gateway, une place peut aussi accueillir un modèle de langage avec votre propre clé : Claude d’Anthropic, tout service qui parle l’interface d’OpenAI, comme DeepSeek, ou un modèle qui tourne sur votre ordinateur dans LM Studio. La clé reste dans le trousseau de votre système d’exploitation, et des plafonds quotidiens, mensuels et par partie maîtrisent le coût. Le modèle voit les places comme P1 à P8 et jamais votre nom, et certaines gateways proposent leurs propres modèles, payés par leur exploitant. Hors ligne, l’IA maison joue seule.
vsai-people-title = Prêt pour de vrais adversaires ?
vsai-people-body =
    Quand vous voulez un adversaire qui pense par lui-même, jouez sur une <gateways>gateway</gateways> avec des amis, ou entrez en file pour le <ranked>jeu classé</ranked>. Vous y choisissez si vous ne rencontrez que des personnes, l’IA maison aussi, ou également des modèles de langage, et chaque compte IA est marqué comme tel dans les classements.
vsai-q1 = Puis-je jouer gratuitement à Magic: The Gathering contre l’ordinateur ?
vsai-q1-a = Oui. Baylee est un jeu de fan gratuit pour Magic: The Gathering, et son IA maison joue des duels et du Commander hors ligne, sans compte et sans rien à acheter.
vsai-q2 = L’IA triche-t-elle ?
vsai-q2-a = Non, sauf si vous choisissez Seer, qui est signalé comme injuste. Tous les autres niveaux ne voient que ce que leur place a le droit de voir et jouent avec le même moteur de règles que vous.
vsai-q3 = Puis-je jouer contre l’IA sans connexion internet ?
vsai-q3-a = Oui. Le jeu hors ligne n’exige ni compte ni connexion ; seules les tables en ligne et le jeu classé demandent un compte.
vsai-q4 = L’IA sait-elle jouer à Commander ?
vsai-q4-a = Oui. N’importe quelle place d’une table Commander, de deux à huit joueurs, peut accueillir l’IA maison à son propre niveau.

## /formats
title-formats = Formats MTG : Commander, Standard, Highlander, casual
desc-formats = Les formats de Magic: The Gathering jouables dans Baylee : Commander, Standard, Baylee Highlander et tables casual, légalité vérifiée pour Modern, Pauper, etc.
formats-crumb = Formats
formats-eyebrow = Formats
formats-title = Les formats de Magic: The Gathering dans Baylee
formats-lead = Jouez n’importe quel deck à une table casual, du Commander de deux à huit joueurs, ou les trois formats classés : Standard, Baylee Highlander et Commander. L’éditeur de decks vérifie un deck selon le format que vous indiquez avant que vous vous asseyiez.
formats-casual-title = Tables casual : n’importe quel deck, vos règles maison
formats-casual-body =
    Une table part d’un modèle et l’hôte l’ajuste : <b>Commander</b> à 40 points de vie, un <b>duel</b> à 20, ou <b>Mixte</b>, où des decks de formats différents se rencontrent. De deux à huit places, en chacun pour soi ou par équipes, des points de vie de départ de 1 à 999 pour tout le monde ou pour une seule place, de zéro à sept mulligans gratuits, et jusqu’à 32 permanents avec lesquels une place commence, pour un handicap ou une règle maison.

    À une table casual, le moteur applique les règles du jeu, pas celles d’un format : un deck de 40 cartes joue aussi bien qu’un deck de 60, et ce qui est légal relève de l’accord du groupe de jeu. L’hôte peut choisir une liste de bannissements pour la table, une liste officielle ou la vôtre.
formats-commander-title = Commander
formats-commander-body =
    100 cartes avec le commandant, un seul exemplaire de chaque carte sauf les terrains de base, chaque carte dans l’identité de couleur du commandant, 40 points de vie, et une table jusqu’à huit joueurs. Deux commandants dirigent ensemble là où leurs cartes le permettent. Le <commander>guide Commander</commander> dit tout à ce sujet, de la zone de commandement à une partie de pod contre l’IA maison.
formats-standard-title = Standard : 60 cartes, quatre exemplaires
formats-standard-body =
    Un deck Standard compte au moins 60 cartes, pas plus de quatre exemplaires d’une carte sauf les terrains de base, et jusqu’à 15 cartes de réserve, toutes légales en Standard selon la liste officielle d’aujourd’hui. À 20 points de vie, il se joue à une table de duel, et en jeu classé, le Standard est l’un des trois formats.
formats-highlander-title = Baylee Highlander : 100 cartes, les cartes du Vintage
formats-highlander-body =
    Baylee Highlander est un format singleton à part entière : exactement 100 cartes dans le deck principal, jusqu’à 15 en réserve, un seul exemplaire de chaque carte sauf les terrains de base, réserve comprise, et l’ensemble de cartes du Vintage, avec ses cartes bannies et restreintes, à 20 points de vie. Ce n’est ni le Highlander européen ni le canadien avec leurs listes de points : c’est l’esprit singleton de Commander pour un duel, sans commandant et sans identité de couleur.
formats-more-title = Modern, Pioneer, Pauper et plus dans l’éditeur de decks
formats-more-body =
    L’éditeur de decks vérifie un deck selon les listes de bannissements officielles de bien d’autres formats : Pioneer, Modern, Legacy, Vintage, Pauper, Premodern, Old School, Penny Dreadful, Historic, Timeless, Gladiator, Alchemy, Duel Commander et d’autres. Leurs decks se jouent à une table casual avec le modèle qui convient, un duel à 20 points de vie pour la plupart.

    Les règles particulières de certains formats ne sont pas encore vérifiées : la rareté du commandant d’un Pauper Commander, par exemple. Brawl, Oathbreaker et Tiny Leaders ne sont pas construits comme formats, et il n’y a ni draft ni scellé.
formats-ranked-title = Classé : trois formats, Elo et saisons
formats-ranked-body =
    En <ranked>jeu classé</ranked>, deux personnes s’affrontent en Standard, Baylee Highlander ou Commander. La gateway vérifie les deux decks quand vous entrez en file d’attente, puis de nouveau au début de la partie ; chaque carte doit être entièrement jouable, il n’y a pas de mulligans gratuits, et celui qui commence est tiré au sort. Chaque joueur et chaque deck a un Elo ; après dix parties de placement, l’Elo décide de la ligue et de la division, et les saisons, de quelques mois chacune, ont des classements publics. Vous choisissez si vous rencontrez aussi l’IA maison ou des modèles de langage, et leurs comptes sont signalés comme IA.
formats-q1 = Puis-je jouer à Modern ou à Pioneer dans Baylee ?
formats-a1 = Oui, à une table casual : construisez le deck, laissez l’éditeur de decks le vérifier selon la liste de bannissements du format, et jouez un duel à 20 points de vie. Le jeu classé ne propose que Standard, Baylee Highlander et Commander.
formats-q2 = Qu’est-ce que Baylee Highlander ?
formats-a2 = Un format de duel singleton : exactement 100 cartes, un seul exemplaire de chacune sauf les terrains de base, une réserve de 15 cartes au plus, l’ensemble de cartes du Vintage et 20 points de vie. Pas de commandant et pas de liste de points.
formats-q3 = Y a-t-il des événements de draft ou de scellé ?
formats-a3 = Non. Baylee est fait pour les decks construits ; il n’y a pas de boosters à ouvrir.

## /rules
title-rules = Moteur de règles MTG : chaque règle vérifiée pour vous
desc-rules = Le moteur de règles de Baylee suit les règles complètes de Magic: The Gathering : priorité, pile, couches, capacités déclenchées, combat. Gratuit, open source.
rules-crumb = Moteur de règles
rules-eyebrow = Le moteur de règles
rules-title = Un moteur de règles pour Magic: The Gathering
rules-lead = Baylee connaît les règles, donc votre table n’a pas à en discuter. À chaque instant, il détermine exactement ce que chaque joueur a le droit de faire, et la table propose cela et rien d’autre.
rules-what-title = Ce que le moteur suit
rules-what-body =
    Le moteur de règles de Baylee, écrit en Rust, suit les règles complètes de Magic : la priorité et la pile, les capacités déclenchées et l’ordre dans lequel elles sont mises sur la pile, les effets de remplacement, les effets continus avec leurs couches et leurs horodatages, les actions basées sur l’état, et le combat avec l’initiative, la double initiative et chaque répartition des blocs et des blessures. Les coûts se paient comme le disent les règles, convocation, excavation et les augmentations et réductions de coût d’autres permanents compris.

    Les règles de Commander en font partie : la zone de commandement, la taxe du commandant et les dégâts de commandant, comme l’explique le <commander>guide Commander</commander>.
rules-legal-title = Seulement des coups légaux, donc personne ne cherche rien
rules-legal-body =
    Le moteur calcule les choix légaux à chaque étape, et la table montre exactement ceux-là : les sorts que vous pouvez lancer, les cibles qu’ils peuvent prendre, les attaquants et les bloqueurs qui peuvent être déclarés. Le paiement d’un coût se fait dans une fenêtre de paiement où vous mettez des terrains de côté avant que quoi que ce soit ne soit engagé, et vous les reprenez d’un clic jusqu’au paiement. Vous pouvez jouer à la souris ou entièrement au clavier.
rules-fair-title = Équitable par construction
rules-fair-body =
    En ligne, la partie tourne sur la gateway, et votre ordinateur reçoit uniquement ce que votre place a le droit de voir. Les mains de vos adversaires et chaque bibliothèque arrivent sous forme de nombres, jamais de cartes, si bien qu’un programme modifié ne peut pas espionner : l’information n’est tout simplement pas là. L’IA maison obéit à la même règle ; seul son niveau <ai>Seer</ai> en sait davantage, et il est signalé comme déloyal.
rules-replay-title = Déterministe et rejouable
rules-replay-body =
    Une partie est déterministe : les mêmes coups donnent la même partie. C’est pourquoi chaque partie peut être conservée comme rediffusion et revue depuis n’importe quelle place à une vitesse de la moitié à huit fois la normale, et pourquoi un rapport de bug, envoyé depuis le jeu avec F8, contient tout ce qu’il faut pour rejouer le moment où il s’est produit.
rules-cards-title = Combien de cartes se jouent
rules-cards-body =
    Baylee implémente les cartes de Magic une par une, chacune vérifiée d’après son texte de règles imprimé, et la plupart se jouent exactement comme imprimées aujourd’hui. Les chiffres ci-dessous sont ceux de la dernière version. Parmi les éditions qui se jouent complètement figurent Alpha, Arabian Nights, Antiquities, Legends, The Dark et Fallen Empires.
rules-limits-title = Là où cela reste insuffisant
rules-limits-body =
    Toutes les cartes ne sont pas encore au catalogue, et une carte marquée comme partiellement implémentée manque encore d’une capacité ou d’un cas limite. Les cartes sur la mise (ante), la dextérité et les sous-parties ne seront jamais construites. Quand quelque chose se joue autrement que selon les règles, appuyez sur F8 dans le jeu : le rapport contient la partie, et la carte est corrigée pour tout le monde.
rules-q1 = Baylee applique-t-il toutes les règles de Magic ?
rules-a1 = Il suit les règles complètes pour chaque carte qu’il sait jouer, et ne propose que les coups que les règles permettent. Les cartes pas encore implémentées ne peuvent pas être mises dans un deck dont la légalité est vérifiée.
rules-q2 = Que se passe-t-il quand une carte se joue mal ?
rules-a2 = Appuyez sur F8 dans le jeu pour envoyer un rapport avec la partie jointe. Le moteur est déterministe, donc le moment peut être rejoué exactement et la carte corrigée.
rules-q3 = Un joueur peut-il tricher avec un client modifié ?
rules-a3 = Pas en regardant : en ligne, la gateway fait tourner la partie et n’envoie à chaque ordinateur que ce que sa place a le droit de voir, et elle vérifie chaque coup d’après les règles.

## /deck-builder
title-deck-builder = Éditeur de decks MTG gratuit avec légalité, hors ligne
desc-deck-builder = Construisez vos decks Magic: The Gathering dans Baylee : recherche en tapant, courbe de mana, statistiques, légalité, import Moxfield. Gratuit, hors ligne.
deck-crumb = Éditeur de decks
deck-eyebrow = L’éditeur de decks
deck-title = Un éditeur de decks pour Magic: The Gathering
deck-lead = Cherchez toutes les cartes que Baylee sait jouer en tapant, voyez votre courbe et vos couleurs, vérifiez le deck selon son format, puis asseyez-vous avec lui à une table, hors ligne ou en ligne, gratuitement.
deck-search-title = Chercher comme cherchent les joueurs
deck-search-body =
    Tapez quelques mots et la sélection se réduit au fil de la frappe. La recherche comprend la syntaxe que les joueurs connaissent des grands sites de recherche de cartes : <code>t:creature</code> pour un type, <code>c:wu</code> pour des couleurs, <code>id:</code> pour une identité de couleur, <code>mv=3</code> pour la valeur de mana, <code>o:</code> pour le texte de règles, <code>pow</code>, <code>tou</code> et <code>loy</code>, <code>r:</code> pour la rareté, <code>s:</code> pour une édition, <code>f:modern</code> pour un format, <code>banned:</code> et <code>restricted:</code>, et <code>is:commander</code>. Combinez-les avec <code>or</code>, des parenthèses et un moins pour exclure.

    La recherche correspond à la langue du client et à l’anglais, et les textes des cartes peuvent se lire en jusqu’à 19 langues quand la gateway dispose du catalogue de cartes.
deck-stats-title = Courbe, couleurs et main d’essai
deck-stats-body =
    Les statistiques montrent la courbe de mana, la répartition des symboles de couleur, le nombre de cartes de chaque type dans le deck et sa part de terrains. <b>Draw seven</b> (piocher sept) distribue une main de départ d’essai, aussi souvent que vous voulez.
deck-legal-title = Légal, ou ce qui manque
deck-legal-body =
    Après chaque modification, l’éditeur dit si le deck est légal dans son format, et sinon, quel est le problème : une carte bannie, un exemplaire de trop, une carte hors de l’identité de couleur du commandant, trop peu de cartes. Un deck pas encore légal peut toujours être enregistré. Les listes de bannissements officielles de chaque format sont là, et vous pouvez tenir vos propres listes, jusqu’à 50, pour les règles maison de votre groupe de jeu ; l’hôte d’une table choisit la liste selon laquelle elle se joue.
deck-import-title = Import et export
deck-import-body =
    Collez une liste de deck sous forme de texte : l’export de Moxfield, des lignes comme « 1 Lightning Bolt » ou « 4x Counterspell », des en-têtes de section pour le commandant et la réserve. Baylee lit aussi son propre format texte, le JSON et le YAML, et exporte vers tous. Il ne récupère pas lui-même les decks sur des sites web : copiez la liste là-bas, collez-la ici.

    Ou partez d’un deck préconstruit : ceux dont toutes les cartes fonctionnent sont proposés comme modèles.
deck-offline-title = Hors ligne, gratuit, sur votre ordinateur
deck-offline-body =
    L’éditeur de decks n’a besoin ni d’un compte ni d’une connexion internet, et toutes les cartes que Baylee sait jouer y sont : il n’y a aucune collection à acheter ou à débloquer. Emportez un nouveau deck directement à une table contre l’<ai>IA maison</ai>, ou à une partie entre amis.
deck-q1 = L’éditeur de decks de Baylee est-il gratuit ?
deck-q1-a = Oui, et toutes les cartes que Baylee sait jouer y sont ; rien ne s’achète ni ne se débloque.
deck-q2 = Puis-je importer mon deck depuis Moxfield ?
deck-q2-a = Oui. Exportez le deck sous forme de texte sur Moxfield et collez-le dans l’éditeur de decks ; des lignes comme « 4x Nom de la carte » fonctionnent aussi.
deck-q3 = L’éditeur de decks vérifie-t-il les decks Commander ?
deck-q3-a = Oui : 100 cartes avec les commandants, un seul exemplaire de chaque carte sauf les terrains de base, et chaque carte dans l’identité de couleur des commandants, faces arrière comprises.
## /cards
title-cards = Cartes MTG jouables dans Baylee, extension par extension
desc-cards = Combien de cartes Magic: The Gathering Baylee joue, extension par extension d’Alpha à la plus récente : testées, générées ou partielles. Mis à jour à chaque version.
sets-crumb = Cartes et extensions
sets-eyebrow = Les cartes
sets-title = Quelles cartes Magic Baylee joue, extension par extension
sets-lead = Baylee implémente les cartes de Magic une à une. Cette page montre où en est chaque extension dans la dernière version : combien de ses cartes se jouent, et quelles extensions se jouent en entier.
sets-how-title = Comment une carte arrive dans Baylee
sets-how-body =
    Le texte de règles de chaque carte est écrit dans le langage de cartes propre au moteur et vérifié face à la carte imprimée. Une carte compte comme <b>implémentée</b> quand chacune de ses règles fonctionne et a été testée à la main, et comme <b>générée</b> quand le générateur de Baylee l’a écrite à partir du texte de règles et que chaque phrase en a été relue, sans qu’il existe encore de test propre à la carte ; les deux se jouent comme imprimées. Une carte <b>partiellement implémentée</b> est jouable, mais il manque encore l’une de ses capacités ou un cas limite.

    Les cartes sur la mise, la dextérité ou les sous-parties ne seront jamais construites, et une extension compte comme complète quand toutes ses autres cartes se jouent. Le <rules>guide du moteur de règles</rules> explique ce que le moteur en fait.
sets-missing-title = Il manque une carte dont vous avez besoin ?
sets-missing-body =
    La plupart des extensions s’enrichissent à chaque version, et une version sort tous les quelques jours. Si une carte de votre deck manque ou se joue mal, appuyez sur F8 dans le jeu ou ouvrez un ticket sur <source>GitHub</source> : le rapport indique de quelle carte il s’agit, et la version suivante l’a souvent déjà. Dans l’<deckbuilder>éditeur de decks</deckbuilder>, <code>is:playable</code> trouve les cartes qui se jouent aujourd’hui.
sets-table-title = Toutes les extensions
sets-table-lead = De la plus récente à la plus ancienne, telles que la version { $tag } les a comptées le { $date }. Une extension marquée complète joue toutes les cartes qui peuvent être construites.
sets-col-set = Extension
sets-col-released = Sortie
sets-col-playable = Cartes jouables
sets-col-share = Part
sets-of = { $playable } sur { $total }
sets-complete = complète
sets-q1 = Combien de cartes Magic Baylee prend-il en charge ?
sets-q1-a = La plupart : les chiffres en haut de cette page indiquent combien de cartes de Magic la dernière version joue, et le tableau le détaille pour chaque extension.
sets-q2 = Quelles extensions se jouent en entier ?
sets-q2-a = Celles marquées complètes dans le tableau. Parmi les premières figuraient Alpha, Arabian Nights, Antiquities, Legends, The Dark et Fallen Empires.
sets-q3 = À quelle fréquence arrivent de nouvelles cartes ?
sets-q3-a = Avec presque chaque version, tous les quelques jours. Le client se met à jour tout seul, donc les nouvelles cartes arrivent sans rien télécharger à la main.

## /linux
title-linux = MTG sous Linux : jeu de fan natif, gratuit, open source
desc-linux = Jouez à Magic: The Gathering sous Linux avec Baylee : client natif x86-64 et ARM64 en AppImage, .deb ou archive, hors ligne contre l’IA ou en ligne. Gratuit.
linux-crumb = Linux
linux-eyebrow = Linux
linux-title = Magic: The Gathering sous Linux, en natif
linux-lead = Baylee est un jeu de fan gratuit et open source pour Magic: The Gathering qui tourne en natif sous Linux : ni Wine, ni Java, ni onglet de navigateur. Commander et duels jusqu’à huit joueurs, l’IA maison hors ligne, et une gateway à vous sur votre propre serveur.
linux-native-title = Un client natif, conçu aussi pour Linux
linux-native-body =
    Baylee est écrit en Rust avec le moteur Bevy et dessine sa table 3D avec Vulkan. Les versions Linux sont construites pour x86-64 et ARM64, sous Ubuntu 22.04, et tournent sur toute distribution avec glibc 2.35 ou plus récente, sous X11 ou Wayland. Linux n’est pas une réflexion après coup : la même version sort pour Linux, Windows et macOS le même jour.
linux-install-title = L’installer : AppImage, .deb ou archive
linux-install-body =
    <download>La page de téléchargement</download> propose trois voies. L’<b>AppImage</b> n’exige que <code>chmod +x</code> et un double-clic. Le <b>paquet Debian</b> s’installe avec <code>sudo apt install ./baylee_*.deb</code> et tire tout ce dont il a besoin. L’<b>archive</b> ne demande aucune installation : décompressez-la et lancez <code>baylee</code>.

    Outre un pilote Vulkan, le jeu utilise les bibliothèques habituelles d’un bureau : ALSA, udev, xkbcommon et la bibliothèque cliente Wayland. Chaque fichier a sa somme de contrôle <code>.sha256</code> à côté, et un client installé se met à jour à partir d’archives signées, en vérifiant la signature avant de remplacer quoi que ce soit.
linux-play-title = Tout ce qu’offrent les autres systèmes
linux-play-body =
    Sous Linux, Baylee est le même jeu qu’ailleurs : l’<deckbuilder>éditeur de decks</deckbuilder>, des parties contre l’<ai>IA maison</ai> hors ligne et sans compte, <commander>Commander</commander> de deux à huit joueurs, des tables en ligne entre amis avec un chat chiffré de bout en bout, et le <ranked>jeu classé</ranked>. Les joueurs sous Linux, Windows et macOS s’assoient aux mêmes tables.
linux-server-title = Une gateway à vous, sur votre propre serveur
linux-server-body =
    Les tables en ligne vivent sur des gateways, et une gateway est un programme serveur Linux : la gateway avec PostgreSQL, un agent et le serveur du moteur, le tout construit à partir du code open source de Baylee. <host>Héberger la vôtre</host> demande quelques commandes, et votre groupe joue sur son propre serveur, listé dans l’annuaire de Baylee une fois approuvé, ou pour vous seuls.
linux-q1 = Baylee tourne-t-il sous Linux ?
linux-q1-a = Oui, en natif, sur x86-64 et ARM64, en AppImage, paquet Debian ou archive. Il faut glibc 2.35 ou plus récente et un pilote Vulkan.
linux-q2 = Ai-je besoin de Wine, de Java ou de Steam ?
linux-q2-a = Non. Baylee est un programme Linux natif ; il ne lui faut que les bibliothèques d’un bureau et un pilote Vulkan.
linux-q3 = Sur quelles distributions tourne-t-il ?
linux-q3-a = Sur toute distribution avec glibc 2.35 ou plus récente, soit Ubuntu 22.04 et suivantes et les distributions du même âge, sous X11 ou Wayland.

## /compare (chaque fait sur les autres projets vient de leurs propres pages, consultées le 9 décembre 2026)
title-compare = Forge, XMage, Cockatrice ou Baylee ? Clients MTG gratuits
desc-compare = Quatre façons gratuites de jouer à Magic: The Gathering sur PC, comparées d’après les pages de chaque projet : règles, IA, jeu en ligne, Commander, licence.
compare-crumb = Comparatif
compare-eyebrow = Clients gratuits comparés
compare-title = Forge, XMage, Cockatrice et Baylee comparés
compare-lead = Quatre programmes gratuits et open source pour jouer à Magic: The Gathering sur ordinateur, chacun avec ses points forts. Voici ce que chacun dit de lui-même, côte à côte, tel que leurs propres pages se lisaient le 9 décembre 2026.
compare-short-title = En bref
compare-short-body =
    <b>Forge</b> est la référence pour jouer seul : le plus de cartes, avec draft, scellé, quêtes et un mode aventure contre l’IA. <b>XMage</b> fait appliquer les règles par un serveur, avec un serveur public, des drafts, des tournois et des classements. <b>Cockatrice</b> est une table virtuelle : on joue avec les cartes et on applique soi-même les règles, comme à une vraie table. <b>Baylee</b> est le plus jeune : un moteur de règles sur une table 3D, Commander jusqu’à huit joueurs avec l’IA maison aux places libres, des comptes avec un chat chiffré de bout en bout, des parties classées avec Elo, et des programmes natifs qui n’ont pas besoin de Java.
compare-forge-title = Forge
compare-forge-body =
    Forge se présente comme un moteur de règles non officiel pour Magic, et c’est contre l’IA qu’il est le meilleur : en scellé, en draft, en Commander et en cube, dans un mode quête et dans un mode aventure avec une carte du monde. Son wiki compte plus de 32 000 cartes différentes. Il tourne sous Windows, macOS et Linux avec Java 17 ou plus récent, ainsi que sous Android ; une version iOS en est à un stade précoce.

    En ligne, le Forge d’un joueur héberge la partie et jusqu’à sept autres s’y connectent ; le projet lui-même qualifie le jeu en réseau de travail en cours. Forge est sous GNU GPL 3.0, et sa dernière version était la 2.0.16 du 11 novembre 2026.
compare-xmage-title = XMage
compare-xmage-body =
    XMage se présente comme un moteur complet d’application des règles pour jouer à Magic contre des personnes ou l’ordinateur, en ligne ou sur son propre serveur. Les règles et chaque carte cachée restent sur le serveur, et le projet cite environ 9 000 tests unitaires. Il a un serveur public, des parties jusqu’à dix joueurs, des drafts, des tournois jusqu’à seize et des classements Glicko, et il compte plus de 32 000 cartes différentes.

    Pour jouer contre son IA, on lance son serveur sur son propre ordinateur. XMage tourne sous Windows, Linux et macOS avec Java 8 ou plus récent, est sous licence MIT, et sa dernière version était la 1.4.63V2 du 17 novembre 2026.
compare-cockatrice-title = Cockatrice
compare-cockatrice-body =
    Cockatrice se présente comme une table virtuelle pour jeux de cartes joués en réseau. Ses pages ne décrivent ni règles automatiques ni adversaires informatiques : les joueurs déplacent les cartes et font respecter les règles eux-mêmes, comme à une vraie table, ce qui permet aussi d’y jouer à d’autres jeux de cartes. Son serveur, Servatrice, fait tourner des serveurs publics tenus par leurs propres administrateurs, et son outil Oracle construit la base de données des cartes.

    Cockatrice est écrit en C++ avec Qt, tourne sous Windows, macOS et Linux, aussi en Flatpak, a un client web appelé Webatrice, est sous GNU GPL 2.0, et sa dernière version stable était la 3.1.2 du 31 octobre 2026.
compare-baylee-title = Baylee
compare-baylee-body =
    Baylee est un jeu de fan pour Magic: The Gathering avec un moteur de règles qui suit les Règles complètes et ne propose que des actions légales, sur une table 3D. En ligne, la gateway fait tourner la partie et n’envoie à chaque ordinateur que ce que sa place a le droit de voir. L’IA maison joue à cinq niveaux équitables, et à un niveau qui ne l’est pas, hors ligne et sans compte ; les tables <commander>Commander</commander> accueillent de deux à huit joueurs.

    Un compte apporte des amis, un chat chiffré de bout en bout et des <ranked>parties classées</ranked> avec Elo et saisons. Baylee est écrit en Rust et tourne en natif sous Windows, macOS et Linux, en x64 et ARM64, sans Java. Il est sous GNU AGPL 3.0, et une version sort tous les quelques jours.

    Ce qu’il n’a pas encore : draft et scellé, une version pour téléphones ou navigateur, des menus dans d’autres langues que l’anglais et l’allemand, et <cards>toutes les cartes</cards> : la plupart des cartes de Magic se jouent, mais moins que dans Forge ou XMage.
compare-choose-title = Lequel vous convient
compare-choose-body =
    Toutes les cartes et des drafts contre l’IA dès aujourd’hui : Forge. Un serveur public avec drafts, tournois et classements : XMage. Une table où vous gardez vous-mêmes les règles, pour Magic ou un autre jeu de cartes : Cockatrice. Commander entre amis et contre l’IA sur une table 3D, des duels classés, un chat chiffré et rien à installer que le jeu : Baylee.

    Les quatre sont gratuits et open source, et rien ne vous empêche d’en essayer plusieurs.
compare-sources-title = Sources
compare-sources-body =
    Chaque affirmation sur Forge, XMage et Cockatrice vient de leurs propres dépôts, wikis et sites web, consultés le 9 décembre 2026 : <forge>Forge sur GitHub</forge>, <xmage>XMage sur GitHub</xmage>, <cockatrice>Cockatrice sur GitHub</cockatrice>. Les projets évoluent ; si quelque chose ici n’est plus à jour, dites-le-nous via la <contact>page de contact</contact>.
compare-table-title = Côte à côte
compare-row-rules = Règles appliquées par le programme
compare-row-ai = Adversaires informatiques
compare-row-online = Jeu en ligne
compare-row-commander = Commander
compare-row-draft = Draft et scellé
compare-row-platforms = Systèmes
compare-row-runtime = Nécessite
compare-row-licence = Licence
compare-yes = oui
compare-no = non
compare-unsaid = non précisé
compare-tabletop = non, une table virtuelle
compare-ai-offline = oui, hors ligne
compare-online-baylee = gateways, publiques ou les vôtres
compare-online-forge = hébergé par un joueur (en cours)
compare-servers = serveurs publics ou les vôtres
compare-commander-baylee = oui, de 2 à 8 joueurs
compare-platforms-cockatrice = Windows, macOS, Linux, client web
compare-native = rien d’autre
compare-q1 = Quel client MTG gratuit compte le plus de cartes ?
compare-a1 = Forge et XMage : chacun compte plus de 32 000 cartes différentes sur ses propres pages. Baylee joue la plupart des cartes de Magic et en ajoute à chaque version.
compare-q2 = Quel client MTG gratuit applique les règles ?
compare-a2 = Forge, XMage et Baylee, chacun avec son propre moteur de règles. Cockatrice est une table virtuelle où ce sont les joueurs qui gardent les règles.
compare-q3 = Baylee est-il lié à Forge ou à XMage ?
compare-a3 = Non. Baylee est un projet indépendant avec son propre moteur de règles, écrit en Rust ; ce n’est pas un fork de Forge ou de XMage.

## /standard
title-standard = Jouer à Standard (MTG) gratuitement, en classé et contre l’IA
desc-standard = Jouez au Standard de Magic: The Gathering dans Baylee : decks de 60 cartes vérifiés, duels contre des joueurs ou l’IA, ladder Elo classé. Gratuit.
standard-crumb = Standard
standard-eyebrow = Standard
standard-title = Jouer à Standard sur votre ordinateur
standard-lead = Le Standard est le format des extensions les plus récentes de Magic, et Baylee le joue en duel : construisez un deck avec les extensions actuelles, vérifiez-le d’après la liste officielle, entraînez-vous contre l’IA maison hors ligne, puis grimpez au classement contre d’autres joueurs.
standard-deck-title = Un deck Standard dans Baylee
standard-deck-body =
    Au moins 60 cartes, pas plus de quatre exemplaires d’une carte sauf les terrains de base, et jusqu’à 15 cartes de réserve, toutes légales en Standard selon la liste officielle d’aujourd’hui. L’éditeur de decks la vérifie à chaque modification et dit ce qui ne va pas, une carte sortie de la rotation ou un cinquième exemplaire, et <code>f:standard</code> restreint la recherche aux cartes que vous pouvez jouer. Baylee lit les cartes légales d’après la légalité publiée des cartes : un bannissement ou une rotation arrive donc dans l’éditeur sans nouvelle version.
standard-practise-title = S’entraîner contre l’IA maison
standard-practise-body =
    Un duel à 20 points de vie est la table la plus rapide de Baylee : choisissez « Play offline », donnez la deuxième place à l’IA maison et choisissez son niveau. Donnez-lui le deck que votre nouveau deck doit battre, et rejouez ce matchup autant de fois que vous voulez, sans compte et sans connexion internet. Chaque partie contre l’IA maison est conservée comme rediffusion : vous pouvez revoir le tour où tout a mal tourné, depuis l’une ou l’autre place. <ai>Jouer contre l’ordinateur</ai> explique les niveaux.
standard-ranked-title = Le Standard en classé
standard-ranked-body =
    En <ranked>jeu classé</ranked>, le Standard est l’un des trois formats qui ont leurs propres classements. Deux personnes s’affrontent, la gateway vérifie les deux decks quand vous entrez en file d’attente, puis de nouveau au début de la partie ; il n’y a pas de mulligans gratuits, et celui qui commence est tiré au sort. Chaque joueur et chaque deck a un Elo ; après dix parties de placement, il décide de la ligue, de Paper à Champion, et chaque division atteinte vous rapporte un protège-cartes et un tapis de jeu qui restent à vous.
standard-online-title = Entre amis
standard-online-body =
    À une table casual sur une <gateways>gateway</gateways>, un duel Standard est ce que vous en faites : une manche ou autant que vous voulez, les points de vie de départ de votre choix, des spectateurs si l’hôte les autorise. Les parties par équipes contre d’autres decks fonctionnent aussi, jusqu’à huit joueurs à une même table.
standard-q1 = Puis-je jouer à Standard gratuitement ?
standard-q1-a = Oui. Baylee est gratuit, et toutes les cartes qu’il sait jouer sont dans l’éditeur de decks ; il n’y a rien à acheter ni à débloquer.
standard-q2 = Baylee sait-il quelles cartes sont légales en Standard ?
standard-q2-a = Oui. L’éditeur de decks vérifie chaque deck d’après la liste officielle du Standard et nomme les cartes qui ne sont pas légales.
standard-q3 = Puis-je jouer au Standard en classé ?
standard-q3-a = Oui, avec un compte Baylee gratuit : des duels en un contre un avec un Elo pour vous et pour votre deck, des saisons et des classements publics.

## /highlander
title-highlander = Baylee Highlander : duels MTG singleton à 100 cartes
desc-highlander = Baylee Highlander, format de duel singleton pour Magic: The Gathering : 100 cartes différentes, cartes du Vintage, 20 points de vie, classé ou contre l’IA. Gratuit.
highlander-crumb = Highlander
highlander-eyebrow = Baylee Highlander
highlander-title = Baylee Highlander : 100 cartes, une de chaque
highlander-lead = Baylee Highlander prend le deck singleton que les joueurs aiment dans Commander et le met dans un duel : 100 cartes, un exemplaire de chacune, tout l’ensemble de cartes du Vintage, et pas de commandant. Chaque partie se joue différemment, et chaque carte peut apparaître.
highlander-rules-title = Les règles du format
highlander-rules-body =
    Exactement 100 cartes dans le deck principal et jusqu’à 15 en réserve, avec un seul exemplaire de chaque carte, réserve comprise, sauf les terrains de base. Chaque carte doit être légale en Vintage, avec les cartes bannies et restreintes du Vintage, et les deux joueurs commencent à 20 points de vie. Il n’y a pas de commandant, donc pas d’identité de couleur : un deck peut jouer toutes les couleurs qu’il sait payer.
highlander-not-title = Pas le Highlander européen ni canadien
highlander-not-body =
    Les formats Highlander joués en boutique limitent souvent les cartes les plus fortes par une liste de points. Baylee Highlander n’a pas de points : ce que le Vintage autorise, il l’autorise. C’est un format à part, conçu pour les duels classés de Baylee, et nommé ainsi pour que personne ne le confonde avec les autres.
highlander-ranked-title = Le Highlander en classé
highlander-ranked-body =
    En <ranked>jeu classé</ranked>, Baylee Highlander a ses propres classements, pour les joueurs et pour les decks, à côté du Standard et de Commander. La gateway vérifie les deux decks quand vous entrez en file d’attente, puis de nouveau au début de la partie ; votre Elo après dix parties de placement décide de votre ligue, et les classements de la saison sont publics.
highlander-build-title = Le construire et le tester
highlander-build-body =
    L’éditeur de decks vérifie un deck Highlander en direct : 100 cartes, une de chaque, chaque carte légale en Vintage. Une liste collée depuis Moxfield ou en lignes « 1 Nom de la carte » fonctionne, et l’IA maison est là, hors ligne, pour tester le deck au niveau de votre choix. <deckbuilder>Le guide de l’éditeur de decks</deckbuilder> montre la syntaxe de recherche.
highlander-q1 = Qu’est-ce que Baylee Highlander ?
highlander-q1-a = Un format de duel singleton : exactement 100 cartes, un exemplaire de chacune sauf les terrains de base, une réserve jusqu’à 15 cartes, l’ensemble de cartes du Vintage et 20 points de vie.
highlander-q2 = Est-ce la même chose que le Highlander canadien ?
highlander-q2-a = Non. Il n’a pas de liste de points ; toute carte légale en Vintage est autorisée, avec les restrictions du Vintage.
highlander-q3 = Puis-je jouer au Highlander contre l’ordinateur ?
highlander-q3-a = Oui, hors ligne et sans compte, à n’importe quel niveau de l’IA maison.

## /modes
title-modes = Défis quotidiens, la Tour et le calendrier de l’Avent
desc-modes = Plus que des duels : défis quotidiens et hebdomadaires avec badges et classements, la Tour (run roguelike en Commander) et un calendrier de l’Avent de 24 énigmes.
modes-crumb = Défis et la Tour
modes-eyebrow = Mini-jeux
modes-title = Défi quotidien, hebdomadaire, la Tour et le calendrier de l’Avent
modes-lead = Entre vos parties, Baylee a plus à jouer : un nouveau défi quotidien chaque jour et un défi hebdomadaire chaque semaine, les mêmes pour tout le monde ; la Tour, une run roguelike de duels Commander ; et en décembre un calendrier de l’Avent avec une énigme en duel derrière chaque porte.
modes-daily-title = Le défi quotidien
modes-daily-body =
    Chaque jour à minuit UTC, une nouvelle tâche vous attend : une position préparée, un deck qui vous est donné et un adversaire de l’IA maison qui joue de la même façon pour tout le monde. Chaque tâche indique un objectif, une victoire avant un certain tour en quelques minutes actives, et chacune a été vérifiée comme gagnable d’au moins trois façons différentes. Personne ne publie les solutions.
modes-weekly-title = Le défi hebdomadaire
modes-weekly-body =
    Chaque lundi commence un défi hebdomadaire : un duel entier avec un deck construit autour d’un seul plan, plus long et plus difficile que le quotidien, et le même pour tout le monde jusqu’au lundi suivant. Un compte à rebours dans le client indique combien de temps dure celui en cours.
modes-rankings-title = Classements et badges
modes-rankings-body =
    Chaque tâche a trois classements : la première victoire avec le moins d’essais ratés, la victoire en le moins de tours, et les décisions les plus rapides. Un indice vous aide, mais sort cette tâche des classements ; votre nom n’y apparaît que si vous le voulez. Les badges restent à vous pour de bon, sans série à maintenir : Daily explorer, Weekly adventurer, Tactician, First try et Regular visitor, chacun en Bronze, Silver, Gold, Platinum et Obsidian. Vous y jouez dans le jeu avec un compte Baylee gratuit.
modes-tower-title = Echoes of the Tower
modes-tower-body =
    La Tour est une run roguelike. Vous choisissez l’un des trois decks Commander qui vous sont proposés parmi cinquante, chacun avec son propre commandant, 39 cartes et 18 pièces d’or, et montez de duel en duel. Entre les duels, vous faites vos achats, remplissez six emplacements d’équipement avec des objets et des potions, trois semblables fusionnent en un plus fort, et après chaque victoire vous prenez trois cartes sur cinq du deck que vous avez battu ; après une défaite, une seule.

    Vos adversaires sont les échos des decks d’autres joueurs ou l’IA maison, et une run s’arrête après huit victoires ou cinq défaites. Rien ne passe à la run suivante, sauf vos médailles, qui restent : Duel master, Crown conqueror et Immaculate, chacune de Bronze à Obsidian, avec leurs propres classements.
modes-advent-title = Le calendrier de l’Avent
modes-advent-body =
    Du 1er au 24 décembre, une porte s’ouvre chaque jour à minuit, heure allemande, et derrière elle attend un duel-énigme fait main de un à trois tours sur une table de fête : d’abord les portes pour débutants, puis les mots-clés, les synergies, et à la fin les portes des maîtres. Chaque porte a deux indices, vous pouvez recommencer autant de fois que vous voulez, et les portes précédentes restent ouvertes jusqu’au 6 janvier.

    Chaque porte gagnée vous donne un protège-cartes ou un tapis de jeu qui reste à vous et que vous pouvez mettre sur n’importe quel deck, en classé aussi. Vous ouvrez le calendrier connecté, depuis l’onglet « Play » du jeu.
modes-q1 = Faut-il un compte pour les défis ?
modes-q1-a = Oui, un compte Baylee gratuit : les défis, la Tour et le calendrier de l’Avent sont comptés par Baylee Central. Le jeu hors ligne contre l’IA n’en demande pas.
modes-q2 = Que gagne-t-on ?
modes-q2-a = Des badges pour les défis, des médailles dans la Tour, et un protège-cartes ou un tapis de jeu pour chaque porte de l’Avent gagnée. Il n’y a ni lots ni rien à acheter.
modes-q3 = Où y joue-t-on ?
modes-q3-a = Dans le client Baylee, sur Windows, macOS ou Linux ; le site web n’en montre aucun.

## /technology
title-technology = Rapide, moderne et efficace : la technologie derrière Baylee
desc-technology = Baylee est écrit en Rust : moteur de règles déterministe, client 3D natif sur Bevy, builds optimisés x64 et ARM64 pour Windows, macOS et Linux, mises à jour signées.
technology-crumb = Technologie
technology-eyebrow = Sous le capot
technology-title = Rapide, moderne et efficace
technology-lead = Baylee n’est pas une page web dans une fenêtre ni un programme Java : c’est un jeu natif écrit en Rust, avec son propre moteur de règles et une table en 3D, conçu pour le processeur de votre ordinateur.
technology-engine-title = Un moteur de règles en Rust
technology-engine-body =
    Le moteur de règles est un programme à part, écrit en Rust, séparé du client qui dessine la table. Il calcule chaque coup légal à chaque étape, et il est déterministe : une partie, c’est sa position de départ et la liste des coups joués, si bien que chaque partie peut être rejouée exactement, revue depuis n’importe quelle place et jointe à un rapport de bug.

    Il a été rendu rapide là où les grands plateaux le ralentissent. Deux mesures de l’automne 2026 sur un Apple M1 Max : le rafraîchissement d’une pile de 20 000 capacités est passé de 129,6 microsecondes à 8,65 nanosecondes, et la déclaration de 900 attaquants est devenue 8,5 fois plus rapide.
technology-client-title = Un client 3D natif
technology-client-body =
    La table est dessinée par le moteur Bevy sur Vulkan, Metal ou DirectX, en 3D avec des lignes de combat claires et des aperçus de cartes instantanés. Il existe un build natif pour chaque système sur lequel tourne Baylee : Windows, macOS et Linux, chacun en x64 et en ARM64, de sorte qu’un Mac avec Apple silicon ou un portable Windows sur ARM fait tourner Baylee sans émulation. Les builds x64 utilisent le jeu d’instructions x86-64-v2.
technology-pgo-title = Optimisé avec le profil du jeu lui-même
technology-pgo-body =
    Les builds pour Apple silicon, Windows x64 et Linux x64 sont compilés avec une optimisation guidée par profil : on montre au compilateur comment le jeu tourne réellement, et il organise le programme en conséquence. Sur un Mac, cela a économisé environ 7 % du temps de processeur d’une partie entière, et sous Windows environ 15 % du temps dont la table a besoin pour dessiner une image (novembre 2026). Les profils sont joints à chaque version, si bien que n’importe qui peut recompiler les mêmes programmes.
technology-update-title = Des mises à jour qui se vérifient toutes seules
technology-update-body =
    Le client cherche une nouvelle version au démarrage et toutes les six heures, la télécharge par morceaux qui survivent à une connexion coupée, et ne l’installe que si sa signature Ed25519 correspond aux clés intégrées au jeu. « Restart to update » reprend là où vous en étiez. Une version sort tous les quelques jours.
technology-fair-title = Équitable par conception
technology-fair-body =
    En ligne, la gateway fait tourner la partie et n’envoie à chaque ordinateur que ce que sa place a le droit de voir : les autres mains et les bibliothèques n’arrivent que sous forme de nombres. Le chat entre amis est chiffré de bout en bout, et votre mot de passe ne quitte jamais votre appareil ; la <security>page de sécurité</security> montre comment, pas à pas.
technology-q1 = En quoi Baylee est-il écrit ?
technology-q1-a = En Rust : le moteur de règles, le client 3D construit sur Bevy, les serveurs et ce site web.
technology-q2 = Baylee tourne-t-il nativement sur Apple silicon et ARM ?
technology-q2-a = Oui. Il existe des builds ARM64 natifs pour macOS, Windows et Linux, à côté des builds x64.
technology-q3 = Baylee est-il open source ?
technology-q3-a = Oui, sous la GNU AGPL 3.0. Le code du jeu et de Baylee Central est public sur GitHub.

## /features
title-features = Toutes les fonctions de Baylee, le jeu de fan gratuit pour MTG
desc-features = Tout ce que sait faire Baylee : Commander, Standard, Highlander à 2–8 joueurs, hors ligne ou en ligne, IA maison, Elo classé, éditeur de decks, défis, chat chiffré.
features-crumb = Toutes les fonctions
features-eyebrow = Tout en un coup d’œil
features-title = Tout ce que sait faire Baylee
features-lead = Baylee est un jeu de fan gratuit pour Magic: The Gathering sur Windows, macOS et Linux. Voici tout au même endroit, avec les guides qui en disent plus.
features-play-title = Jouer hors ligne et en ligne
features-play-body =
    <b>Hors ligne</b>, sans compte ni connexion internet : duels et Commander contre l’IA maison, éditeur de decks, rediffusions. <b>En ligne</b>, sur des gateways : des tables de <b>deux à huit joueurs</b>, en chacun pour soi ou par équipes, même inégales, avec des amis, des inconnus ou des joueurs IA aux places vides, des spectateurs si l’hôte les autorise, et trois minutes pour revenir après une connexion perdue. N’importe qui peut faire tourner une gateway ; Baylee Sanctuary est ouverte à tous avec un compte gratuit.
features-formats-title = Tous les formats à la table
features-formats-body =
    <commander>Commander</commander> avec sa zone de commandement, sa taxe et ses dégâts ; <standard>Standard</standard> avec la liste actuelle ; <highlander>Baylee Highlander</highlander>, 100 cartes avec l’ensemble de cartes du Vintage ; des tables casual pour n’importe quel deck, avec des points de vie de départ, des mulligans gratuits et des permanents de départ de votre choix ; et l’éditeur de decks vérifie Pioneer, Modern, Legacy, Vintage, Pauper et plus. <formats>Le guide des formats</formats> les présente tous.
features-opponents-title = Des adversaires de toutes sortes
features-opponents-body =
    L’<ai>IA maison</ai> à six niveaux, de novice au Seer sans pitié, hors ligne à n’importe quelle place ; des personnes, bien sûr ; et en jeu classé des adversaires IA, l’IA maison et l’IA propre à Baylee, qui jouent selon les mêmes règles et sont signalés comme IA dans chaque classement.
features-assistant-title = Un assistant pour les tâches fastidieuses
features-assistant-body = Connecté, l’assistant de Baylee transforme une phrase en recherche de cartes (« créatures rouges avec la célérité pour trois manas ou moins »), remplit le formulaire d’une nouvelle table ou lit une liste de deck qu’aucun format n’a su lire. Baylee Central vérifie chaque réponse et vous la montre pour la garder ou l’annuler : rien ne se passe sans vous. Vos mots partent chez un fournisseur externe de modèles de langage, jamais votre nom ni votre compte, et le jeu vous le dit avant que vous les envoyiez.
features-decks-title = Un éditeur de decks qui connaît les formats
features-decks-body =
    Cherchez parmi toutes les cartes jouables pendant que vous tapez, avec la syntaxe que les joueurs connaissent ; courbe de mana, couleurs, types de cartes et main d’exemple ; légalité en direct pour de nombreux formats avec les listes de bannissements officielles et vos propres listes ; import depuis Moxfield et des listes en texte, export en quatre formats ; des decks préconstruits pour commencer. <deckbuilder>En savoir plus sur l’éditeur de decks</deckbuilder>.
features-rules-title = Un moteur de règles qui connaît les règles
features-rules-body =
    Priorité, pile, couches, effets de remplacement, capacités déclenchées et combat, selon les règles complètes, avec seulement des coups légaux proposés et une fenêtre de paiement qui prépare les terrains avant que rien ne soit engagé. La plupart des cartes de Magic se jouent exactement comme imprimées, et <sets>la page des cartes</sets> montre l’état de chaque extension. Jouez à la souris ou entièrement au clavier.
features-ranked-title = Jeu classé avec Elo et saisons
features-ranked-body =
    Des duels classés en un contre un en Standard, Baylee Highlander et Commander, un Elo pour chaque joueur et chaque deck, dix parties de placement, des ligues de Paper à Champion, des saisons avec des <ranked>classements</ranked> publics, et un protège-cartes et un tapis de jeu pour chaque division atteinte.
features-modes-title = Défis, la Tour et le calendrier de l’Avent
features-modes-body =
    Un nouveau défi quotidien et hebdomadaire pour tout le monde avec classements et badges, la Tour, une run roguelike de duels Commander avec objets, potions et médailles, et en décembre un calendrier de l’Avent de 24 duels-énigmes avec un protège-cartes ou un tapis de jeu derrière chaque porte. <modes>En savoir plus sur les mini-jeux</modes>.
features-social-title = Des amis et un chat chiffré
features-social-body =
    Amis, invitations à votre table, chuchotements, chats de groupe, de table et d’équipe, chiffrés de bout en bout, et un chat de salon public. L’historique de votre chat est sauvegardé chiffré, si bien qu’un nouvel ordinateur reprend là où le précédent s’était arrêté, et le chat s’ouvre aussi sur ce site web. Une page de joueur publique montre vos classements et vos badges.
features-platform-title = Rapide, natif et gratuit
features-platform-body =
    Des builds natifs pour Windows, macOS et Linux en x64 et en ARM64, optimisés avec le profil du jeu lui-même, en Rust ; des mises à jour signées qui s’installent toutes seules ; des textes de cartes dans jusqu’à 19 langues ; gratuit et open source sous la GNU AGPL 3.0, sans publicité, rien à acheter. <technology>La technologie derrière tout cela</technology>.
features-q1 = Baylee est-il gratuit ?
features-q1-a = Oui, entièrement : pas de paywall, pas de boosters, pas de publicité, rien à débloquer.
features-q2 = Puis-je jouer à Baylee hors ligne ?
features-q2-a = Oui : les duels et Commander contre l’IA maison et l’éditeur de decks fonctionnent sans compte et sans connexion internet.
features-q3 = Combien de joueurs peut accueillir une table ?
features-q3-a = De deux à huit, personnes et joueurs IA dans n’importe quel mélange, en chacun pour soi ou par équipes.
