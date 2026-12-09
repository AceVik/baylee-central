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
