# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = Joueur IA
ai-all = Tous les joueurs IA
ai-open = Configurer
ai-gone = Ce joueur IA n’existe plus.
ai-account = Compte
ai-on-waits = Activé, mais ne joue pas
ai-today-of = { $games } sur { $most }
ai-read-at = Dernière lecture de la configuration par le runner
ai-runner-never = n’a pas encore lu cette configuration
ai-runner-behind = n’a pas encore lu la dernière modification
ai-runner-current = connaît la dernière modification
ai-why-runner-never = Aucun runner n’a encore lu la configuration de ce joueur IA, donc aucun de ses decks n’est vérifié. Démarrez son runner avec un jeton de runner qui le mentionne.
ai-why-wrong-mind = Son runner joue un autre cerveau que celui-ci, il ne joue donc pas. Corrigez la configuration du runner.
ai-why-mind-not-ready = Son cerveau n’est pas prêt : le runner n’arrive pas à joindre le modèle ou à le charger.
ai-why-no-facts = Il manque à son runner les données de cartes qui servent à vérifier les decks.
ai-why-no-deck = Son runner n’a aucun deck qu’il puisse jouer.
ai-why-stopping = Son runner est en train de s’arrêter.
ai-why-other = Son runner signale un problème. Le journal du runner sur sa machine dit lequel.

# The mind, and the copy
ai-mind = Cerveau
ai-mind-hint = Les cerveaux que les runners disent pouvoir jouer. Aucune clé d’API n’est saisie ici : celle d’un modèle de langage reste chez son runner.
ai-mind-typed = Un autre, à saisir
ai-mind-fixed = Il ne change jamais : son Elo, son historique et son étiquette sont nés avec ce cerveau. Pour un autre cerveau, copiez tout le reste dans un nouveau joueur IA.
ai-copy = Copier comme nouvelle IA
ai-copy-along = Il reprend les decks de { $name } ({ $decks }), avec son propre nom et son propre Elo.
ai-copy-rules = Le prompt et les règles pour ses propres modifications suivent aussi.
ai-create-conflict = Rien n’a été créé. Un autre compte porte ce tag, ou le joueur IA à copier a changé ou n’existe plus. Laissez le tag vide pour qu’il soit tiré, ou rechargez la page.
ai-open-new = Ouvrir le nouveau joueur IA

# Ratings
ai-ratings = Elo
ai-ratings-help = Un Elo par format, comme pour chaque joueur. Chaque deck a aussi son propre Elo, qu’une partie fait évoluer avec celui-ci.
ai-rating = Elo
ai-rating-none = Pas encore joué
ai-rating-record = { $games ->
    [one] { $games } partie : gagnées { $wins }, perdues { $losses }, nulles { $draws }
   *[other] { $games } parties : gagnées { $wins }, perdues { $losses }, nulles { $draws }
}
ai-rating-by-hand = fixé à la main à { $elo }, { $time }
ai-set-by-hand = Fixé à la main
ai-place = { $rank }, place { $place } sur { $players }
ai-start-elo = Elo de départ (facultatif)
ai-start-elo-hint = De 500 à 2 239 dans chaque format. Vide : il commence comme un nouveau joueur et joue ses parties de placement.
ai-invalid-elo = L’Elo est un nombre de 500 à 2 239. La ligue Maître ne s’obtient qu’en jouant.
ai-rating-form = Fixer l’Elo à la main
ai-rating-new = Nouvel Elo
ai-rating-set = Fixer l’Elo
ai-rating-title = Fixer l’Elo en { $format } à { $elo } ?
ai-rating-text = Ses parties, son bilan et l’Elo de ses decks restent, tout comme ce que des personnes ont gagné ou perdu contre lui. Avec moins de dix parties dans ce format, il reste sans rang jusqu’à ce qu’il les ait jouées. La modification apparaît ici et dans le journal d’audit comme faite à la main, et ne rapporte aucun badge.
ai-rating-done = L’Elo est fixé.
ai-rating-conflict = L’Elo n’a pas été fixé : le joueur IA est activé ou encore en partie. Désactivez-le et attendez la fin de ses parties.
ai-rating-off-first = L’Elo ne se fixe à la main que lorsque le joueur IA est désactivé.
ai-rating-at-start = Elo de départ
ai-rating-history = Elo fixé à la main
ai-when = Quand
ai-who = Qui
ai-by-you = vous
ai-by-model = le modèle lui-même
ai-by-admin = un administrateur

# Decks
ai-decks = Decks
ai-decks-help = Avant chaque partie, un des decks du tirage est tiré au hasard, tous avec la même chance, avant que l’adversaire soit connu. Chaque deck passe d’abord le même contrôle que celui d’une personne. Une partie en cours garde le deck avec lequel elle a commencé.
ai-decks-runner = Aucun deck n’est défini ici : il joue donc ceux qui se trouvent sur la machine de son runner. Dès le premier deck ajouté, seuls les decks d’ici comptent.
ai-decks-on-runner = Sur la machine de son runner
ai-decks-checking = Ses decks sont encore en cours de vérification, il ne joue donc pas encore. Le runner les vérifie dès qu’il lit cette configuration.
ai-decks-none-passed = Aucun de ses decks ne peut être joué. Mettez au tirage un deck qui a passé le contrôle, ou corrigez un deck refusé.
ai-decks-drawn = au tirage : { $decks }
ai-decks-waiting = en vérification : { $decks }
ai-decks-refused = refusés : { $decks }
ai-draw-none = Aucun deck au tirage : il ne joue aucune partie dans ce format.
ai-draw-one = Un deck au tirage : il le joue à chaque partie.
ai-draw-many = { $decks } decks au tirage, tous avec la même chance.
ai-check-passed = Vérifié
ai-check-waiting = En vérification
ai-check-refused = Refusé
ai-deck-in-draw = Au tirage
ai-deck-in-done = Le deck est au tirage.
ai-deck-out-done = Le deck n’est plus au tirage. Il reste ici avec son Elo.
ai-deck-cards = { $cards ->
    [one] { $cards } carte
   *[other] { $cards } cartes
}
ai-deck-version = Version { $version }
ai-deck-by-model = modifié en dernier par le modèle lui-même
ai-deck-open = Cartes et versions
ai-deck-remove-title = Retirer le deck « { $name } » ?
ai-deck-remove-text = Aucune partie ne le tire plus ; une partie en cours se termine avec lui. Les parties où il a été joué gardent sa liste, et si c’était le dernier deck ici, le joueur IA reprend les decks de la machine de son runner.
ai-deck-removed = Le deck est retiré.
ai-deck-conflict = Rien n’a été modifié : le deck a changé entre-temps ou n’existe plus. Il est affiché dans son état actuel.
ai-deck-gone-kept = Ce deck a été retiré entre-temps. Ce que vous avez saisi se trouve ici comme nouvelle liste.
ai-deck-effect = Une partie en cours garde le deck avec lequel elle a commencé. Une liste modifiée quitte le tirage jusqu’à ce que le runner l’ait vérifiée.
ai-draw-effect = Cela vaut dès la prochaine partie. Une partie en cours garde le deck avec lequel elle a commencé.
ai-problems = Ce que le contrôle a trouvé, en anglais :
ai-section-commander = Commandant
ai-section-main = Deck principal
ai-section-side = Réserve
ai-add-open = Ajouter des decks
ai-add-title = Ajouter des decks
ai-format = Format
ai-from = Origine
ai-from-ready = Decks prêts à jouer
ai-from-list = Une liste collée
ai-from-other = Le deck d’un autre joueur IA
ai-find = Rechercher des decks
ai-find-none = Aucun deck ne porte ce nom.
ai-ready-house = Decks de la maison
ai-ready-templates = Decks préconstruits
ai-ready-none = Aucun runner n’a encore signalé de deck prêt à jouer pour { $format }. Collez plutôt une liste.
ai-pick-none = Choisissez au moins un deck.
ai-look = Voir les cartes de { $name }
ai-look-failed = Les cartes n’ont pas pu être lues. Réessayez.
ai-other-none = Aucun autre joueur IA n’a ici de deck pour { $format }.
ai-other-deck = Son deck
ai-other-hint = C’est une copie à part : une modification ultérieure là-bas ne change rien ici.
ai-deck-name = Nom du deck
ai-deck-name-hint = 60 caractères au plus, pour distinguer ses decks.
ai-deck-name-invalid = Donnez au deck un nom de 60 caractères au plus, sans espaces aux extrémités.
ai-list = Liste du deck
ai-list-hint = Une carte par ligne avec son nombre, comme « 4 Lightning Bolt ». « Commander », « Deck » et « Sideboard » seuls sur une ligne commencent une section.
ai-list-invalid = Cette liste est illisible. La ligne sous le champ dit où.
ai-list-reads = Lu : deck principal { $main }, réserve { $side }.
ai-list-line = La ligne { $line } ne se lit pas comme une carte avec son nombre.
ai-list-whole = Cette liste est vide ou trop longue.
ai-deck-full = Tous les decks n’ont pas été ajoutés. Un joueur IA garde jusqu’à 16 decks par format, et un deck à copier a pu disparaître entre-temps.
ai-deck-add = Ajouter le deck
ai-add-effect = Un nouveau deck rejoint le tirage dès que le runner l’a vérifié. Une partie en cours garde le deck avec lequel elle a commencé.
ai-decks-add = Ajouter { $decks } decks
ai-deck-added = Le deck est ajouté. Il rejoint le tirage dès que le runner l’a vérifié.
ai-decks-added = Les decks sont ajoutés. Chacun rejoint le tirage dès que le runner l’a vérifié.
ai-deck-gone = Ce deck n’existe plus.
ai-deck-same = Rien ne diffère de la version en vigueur.
ai-deck-save = Enregistrer le deck
ai-deck-saved = Le deck est enregistré. Une liste modifiée se joue dès que le runner l’a vérifiée.
ai-deck-restored = La version antérieure est rétablie, comme nouvelle version.
ai-in-force = En vigueur
ai-bring-back = Rétablir
ai-versions = Versions
ai-newer-title = Quelqu’un l’a modifié entre-temps
ai-newer-text = Ce que vous avez saisi est toujours là. Ci-dessous, ce qui vaut maintenant. Gardez votre texte pour l’enregistrer par-dessus cette version, ou prenez cette version.
ai-newer-keep = Garder ma saisie
ai-newer-take = Prendre cette version
ai-close = Fermer

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = Ce qui est dit à ce modèle en plus des règles de chaque siège : comment il joue, ce qu’il peut jouer, comment il gère son deck. Cela complète ces règles sans en remplacer aucune : honnêteté, cartes cachées et légalité s’appliquent toujours. Seuls les administrateurs le voient.
ai-prompt-field = Texte pour le modèle
ai-prompt-length = { $typed } caractères sur { $most }
ai-prompt-invalid = Le prompt compte 4 000 caractères au plus, sauts de ligne compris, sans autres caractères de contrôle.
ai-prompt-same = Ce prompt est déjà en vigueur.
ai-prompt-save = Enregistrer le prompt
ai-prompt-effect = Il vaut dès la prochaine partie. Une partie en cours garde le prompt avec lequel elle a commencé.
ai-prompt-saved = Le prompt est enregistré. Il vaut dès la prochaine partie que son runner commence.
ai-prompt-conflict = Rien n’a été modifié : quelqu’un l’a changé entre-temps. Ce que vous avez saisi est toujours là.
ai-prompt-none = Aucun prompt
ai-prompt-take = Mettre dans le champ

# What a language model may change in its decks
ai-changes = Ses propres modifications de deck
ai-changes-lead = Entre les parties, le modèle peut modifier lui-même ses decks, dans ces règles. Chaque modification est une version du deck avec sa note, vérifiée comme les autres, et vous pouvez l’annuler.
ai-changes-on = Le modèle peut modifier ses decks
ai-changes-off = Le modèle ne peut pas modifier ses decks.
ai-changes-today = Cartes modifiées aujourd’hui : { $cards } sur { $most }.
ai-changes-cards = Cartes par jour
ai-changes-cards-hint = De 1 à 20 pour tous ses decks ensemble. Une carte retirée et une ajoutée comptent pour une modification.
ai-changes-cards-invalid = « Cartes par jour » est un nombre de 1 à 20.
ai-changes-colours = Couleurs qu’il peut ajouter
ai-changes-colours-hint = Aucune choisie : toutes les couleurs. Les cartes incolores sont toujours permises.
ai-changes-sets = Éditions dont il peut ajouter des cartes
ai-changes-sets-hint = Codes d’édition comme « M11, DMU ». Vide : toutes les éditions.
ai-changes-sets-invalid = Un code d’édition a de 2 à 6 lettres ou chiffres, et 64 au plus tiennent ici.
ai-changes-forbidden = Cartes qu’il ne joue jamais
ai-changes-forbidden-hint = Un nom de carte anglais par ligne, 64 au plus.
ai-changes-cards-named = Écrivez un nom de carte par ligne, 64 au plus.
ai-changes-save = Enregistrer les règles
ai-changes-saved = Les règles sont enregistrées.
ai-white = Blanc
ai-blue = Bleu
ai-black = Noir
ai-red = Rouge
ai-green = Vert

# The audit log
admin-audit-ai-rating-set = Elo d’un joueur IA fixé à la main
admin-audit-ai-deck-added = Deck d’un joueur IA ajouté
admin-audit-ai-deck-changed = Deck d’un joueur IA modifié
admin-audit-ai-deck-removed = Deck d’un joueur IA retiré
admin-audit-ai-prompt-changed = Prompt d’un joueur IA modifié
admin-audit-ai-deck-rules-changed = Règles de modification de deck d’un joueur IA modifiées
