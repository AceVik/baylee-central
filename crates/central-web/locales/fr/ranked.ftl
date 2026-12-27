# Les classements du jeu classé (/ranked) : la page, sa barre, la liste et ses états.

nav-ranked = Classements
title-ranked = Parties classées : classements Elo par saison
desc-ranked = Le classement public de Baylee, jeu de fan pour Magic: The Gathering : Standard, European Highlander et Commander par saison et ligue, avec Elo, victoires et défaites.
ranked-title = Classements
ranked-lead = Qui mène le jeu classé de Baylee en un contre un, saison après saison, dans chaque format et chaque ligue.
ranked-script = Les classements ont besoin de JavaScript pour se charger.
ranked-help = Vous jouez les parties classées dans le client Baylee, en un contre un en Standard, Highlander ou Commander. Dix parties de placement dans un format vous placent dans votre première ligue, et chaque deck a son propre classement. <download>Télécharger Baylee</download>
ranked-ai-note = Les joueurs IA sont des comptes que Baylee gère lui-même. Ils jouent selon les mêmes règles que les humains et portent partout leur badge. Une partie contre eux compte pour vous comme n'importe quelle autre ; seuls l'allègement des défaites et les points en plus pour les victoires sont réservés aux humains.
ranked-how-title = Comment fonctionne le jeu classé
ranked-how-1 = Le jeu classé se joue en un contre un : deux personnes, le même format, et une passerelle qui héberge la partie et vérifie les deux decks avant le début. Vous vous placez en file dans le client Baylee avec un compte Baylee, en Standard, European Highlander ou Commander ; chaque joueur a exactement un mulligan gratuit, et le joueur qui commence est tiré au sort.
ranked-how-2 = Chaque joueur a un Elo dans chaque format, et chaque deck aussi. Vos dix premières parties dans un format sont des parties de placement ; ensuite, votre Elo seul décide de votre ligue et de votre division, de Papier, Bois, Fer, Bronze, Argent, Or, Platine et Diamant jusqu'à Maître, Grand Maître et Champion, et il monte et descend à chaque résultat. Chaque victoire vous rapporte au moins un point et, en dessous de Maître, plusieurs victoires d'affilée contre des adversaires plus faibles rapportent un peu plus. Une seule défaite vous coûte peu ; seules des défaites répétées contre des adversaires plus faibles coûtent davantage. À partir de Diamant, les défaites comptent de plus en plus, et à partir de Maître elles comptent pleinement. Maître et Grand Maître demandent de continuer à jouer, et Champion est réservé aux cent meilleurs au-dessus de 2 490 Elo.
ranked-how-3 = Une saison dure quelques mois, et ses classements restent publics une fois qu'elle est terminée. Vous choisissez de ne rencontrer que des personnes, aussi l'IA maison, ou encore des modèles de langage ; les comptes IA jouent selon les mêmes règles, une partie contre eux compte pour vous comme n'importe quelle autre, et leur badge s'affiche partout où ils figurent.
ranked-tools = Choisir un classement
ranked-format = Format
ranked-track = Ladder
ranked-track-players = Joueurs
ranked-track-decks = Decks
ranked-who = Qui
ranked-who-everyone = Tout le monde
ranked-who-people = Humains
ranked-who-ai = Joueurs IA
ranked-league = Ligue
ranked-league-all = { $league } · toutes les divisions
ranked-division = Division
ranked-season = Saison
ranked-season-current = Saison en cours
ranked-season-since = { $name } · depuis le { $date }
ranked-season-span = { $name } · du { $from } au { $until }
ranked-reload = Actualiser
ranked-pages = Pages du classement
ranked-previous = Page précédente
ranked-next = Page suivante
ranked-page = Page { $page }
ranked-page-count = { $n ->
    [one] Page { $page } · 1 place
   *[other] Page { $page } · { $n } places
}
ranked-list = Classement { $format }, { $league }
ranked-place = Place { $place }
ranked-unnamed = Joueur sans nom
ranked-you = Vous
ranked-deck = Deck { $id }
ranked-wins-short = V
ranked-losses-short = D
ranked-draws-short = N
ranked-record-said = Victoires : { $wins }, défaites : { $losses }, nuls : { $draws }
ranked-rate = { $rate } %
ranked-rate-said = Taux de victoire : { $rate }
ranked-games = { $n ->
    [one] 1 partie cette saison
   *[other] { $n } parties cette saison
}
ranked-placements = { $n }/10 parties de placement
ranked-elo = Elo
ranked-loading = Chargement du classement …
ranked-empty = Aucun classement dans ce groupe pour l’instant.
ranked-empty-season = Personne n’a encore de classement en { $format } cette saison.
ranked-show-everyone = Tout afficher
ranked-show-top = Afficher la plus haute ligue classée
ranked-play = Télécharger Baylee
ranked-no-season = Aucune saison n’est en cours pour le moment.
ranked-no-season-lead = Les saisons passées conservent leurs classements : choisissez-en une sous « Saison ».
ranked-failed = Central n’a pas pu charger ce classement.
ranked-busy = Trop de requêtes pour le moment. Patientez un instant, puis réessayez.
ranked-again = Réessayer
