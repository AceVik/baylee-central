# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Ligue
ai-leagues = IA des ligues supérieures
ai-leagues-lead = Combien de modèles de langage compte chaque ligue à partir de Platine, et à quel point ils réfléchissent. Ils ne jouent que contre des personnes dont l’Elo est à 350 points au plus du leur.
ai-league-present = Présentes : { $players }
ai-league-decks = Decks à tirer au sort : { $decks }
ai-league-players = IA
ai-league-invalid = Une ligue a de 0 à 8 IA.
ai-league-conflict = Rien n’a été modifié : un élément dont cela dépend a changé entre-temps. L’état actuel est affiché.
ai-effort = Réflexion
ai-effort-low = Faible
ai-effort-medium = Moyenne
ai-effort-high = Forte
ai-nothing-new = Rien n’a changé ici.
ai-leagues-saved = Enregistré. Les runners le liront à leur prochain passage.
ai-fill = Créer les IA manquantes
ai-fill-title = { $count ->
    [one] Créer { $count } IA ?
   *[other] Créer { $count } IA ?
}
ai-fill-text = Chacune reçoit un modèle de sa ligue, des decks tirés au sort et un nom provisoire. Elle reste désactivée jusqu’à ce que son modèle propose des noms et que vous en choisissiez un.
ai-filled = Les IA manquantes sont créées.

# The language models
ai-models = Modèles de langage
ai-models-lead = Ce avec quoi pensent les IA des ligues supérieures. Une IA commence chaque partie avec son propre modèle.
ai-model-change = Modifier
ai-model-new = Ajouter un modèle
ai-model-key = Nom court
ai-model-key-hint = Lettres, chiffres et traits d’union. Il est définitif.
ai-model-id = ID du modèle
ai-model-id-hint = Tel que le fournisseur l’écrit. Avec un nouveau, les 30 premières parties de ses IA recommencent.
ai-model-from = dès { $league }
ai-model-lowest = Ligue la plus basse
ai-model-paths = Comment on y accède
ai-model-paths-hint = Un abonnement joue avec le programme du fournisseur ; une clé d’API est facturée à l’usage.
ai-model-plays = Des IA peuvent l’avoir comme modèle propre
ai-model-plays-not = Remplace seulement
ai-model-plays-now = Rien n’a été modifié : une IA a ce modèle. Donnez-lui d’abord un autre modèle.
ai-model-substitute = Rang comme remplaçant
ai-model-substitute-hint = Le 1 est appelé en premier quand le modèle d’une IA fait défaut en pleine partie. Vide : jamais.
ai-model-stands-in = Remplaçant { $place }
ai-model-effect = Un remplaçant ne joue que cette partie jusqu’à la fin, et son modèle est affiché. S’il n’en reste aucun, l’IA maison continue.
ai-model-invalid = Ce champ n’est pas rempli correctement.
ai-model-remove-title = Retirer « { $model } » ?
ai-model-remove-text = Aucune IA ne pourra plus le recevoir et il ne remplacera plus.
ai-path-subscription = Abonnement
ai-path-key = Clé d’API
ai-path-then = { $first }, puis { $second }

# The providers
ai-provider = Fournisseur
ai-ways = Fournisseurs
ai-ways-lead = L’état de chaque accès selon le dernier message de son runner, et ce à quoi il peut servir. Les clés et les connexions restent sur la machine du runner.
ai-ways-hard = La vraie limite est celle que vous fixez chez le fournisseur. Ces nombres empêchent seulement de nouvelles parties de commencer.
ai-way-working = Fonctionne
ai-way-missing = Non configuré
ai-way-quota = Quota épuisé
ai-way-refused = Connexion refusée
ai-way-spent = Limite atteinte
ai-way-unreachable = Injoignable
ai-way-other = Défaut
ai-way-until = jusqu’à { $time }
ai-way-games = { $games ->
    [one] { $games } partie aujourd’hui
   *[other] { $games } parties aujourd’hui
}
ai-way-month = { $dollars } dollars ce mois-ci
ai-way-said = état du { $time }
ai-way-unknown = Aucun runner n’a encore rien signalé.
ai-limit-daily = Parties par abonnement et par jour
ai-limit-at-once = Parties par abonnement à la fois
ai-limit-month = Dollars par mois
ai-limit-day = Dollars par jour
ai-limit-none = Vide : aucune limite.
ai-limits-invalid = Saisissez des nombres entiers dans l’intervalle ou laissez le champ vide.

# One AI's place
ai-seat-lead = La ligue où cette IA est placée au début d’une saison. Pendant la saison, elle monte et descend comme tout le monde.
ai-seat-on = Elle joue dans une ligue supérieure
ai-seat-model = Modèle
ai-seat-elo = Elo de départ
ai-seat-elo-hint = De 500 à 2 700, pour les deux formats.
ai-seat-invalid = Choisissez un modèle et saisissez un Elo de 500 à 2 700.
ai-seat-title = La placer en { $league } ?
ai-seat-text = Son Elo dans les deux formats prend la valeur de départ, et elle compte comme classée.
ai-seat-leave = La retirer des ligues supérieures ?
ai-seat-leave-text = Elle garde son Elo jusqu’à { $most }, ses decks et son nom.
ai-seat-conflict = Rien n’a été modifié : le joueur IA est activé ou encore en partie, ou ce modèle ne joue pas dans cette ligue.
ai-seat-none = Aucune place dans une ligue supérieure
ai-seat-off-first = La place ne se modifie que lorsque le joueur IA est désactivé.
ai-seat-since = Joue avec ce modèle depuis { $time }.
ai-seat-taken-over = Reprises aujourd’hui par un autre modèle : { $others }, par la maison : { $house }.
ai-seat-left = A quitté sa ligue
ai-seat-left-text = Elle n’est plus dans la ligue où elle a été placée.
ai-seat-unnamed = Pas encore de nom
ai-why-unnamed = Il porte encore son nom provisoire. Choisissez l’un des noms que propose son modèle, puis activez-le.
ai-on-conflict = Non activé : aucun de ses decks n’a passé la vérification, ou il porte encore son nom provisoire.
ai-invalid-league-elo = L’Elo est un nombre de 500 à 2 700.
ai-first-games = premières parties : { $games } sur { $most }
ai-nobody-in-reach = pas encore d’adversaire à portée

# Its name
ai-names = Nom
ai-names-lead = Le modèle propose lui-même ses noms, et vous en choisissez un.
ai-names-ask = Demander des noms
ai-names-asked = Le modèle sera interrogé au prochain passage de son runner.
ai-names-waiting = Le modèle a été interrogé et n’a pas encore répondu.
ai-names-none = Aucun nom n’est proposé.
ai-name-take = Choisir
ai-name-take-title = Choisir le nom « { $name } » ?
ai-name-take-text = Tous les joueurs le voient désormais. L’Elo, l’historique et les decks restent.
ai-name-taken-now = Non retenu : quelqu’un porte ce nom entre-temps.
ai-name-fine = Libre
ai-name-shape = Nom non valide
ai-name-office = Évoque l’équipe
ai-name-provider = Cite un fournisseur ou un modèle
ai-name-insult = Offensant
ai-name-person = Nom d’une personne réelle
ai-name-taken = Déjà pris
ai-name-other = Inutilisable

# Its decks
ai-changes-loss = Cartes après une défaite
ai-changes-drop = Cartes après une chute de division ou de ligue
ai-deck-reserve = { $cards ->
    [one] { $cards } carte en réserve
   *[other] { $cards } cartes en réserve
}
ai-deck-may = { $cards ->
    [one] peut échanger { $cards } carte maintenant
   *[other] peut échanger { $cards } cartes maintenant
}
ai-reserve = Réserve
ai-reserve-hint = Les cartes que son modèle peut ajouter, une par ligne avec leur nombre. Vide : toute carte permise par ses règles.
ai-reserve-save = Enregistrer la réserve

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] remarqué une fois
   *[other] remarqué { $times } fois
}
ai-fault-list = Où il a été remarqué
ai-fault-turn = Tour { $turn }
ai-fault-match = Partie { $id }
