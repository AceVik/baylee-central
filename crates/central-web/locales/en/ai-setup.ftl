# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = AI player
ai-all = All AI players
ai-open = Set up
ai-gone = This AI player does not exist any more.
ai-account = Account
ai-on-waits = On, but plays nothing
ai-today-of = { $games } of { $most }
ai-read-at = Runner last read its setup
ai-runner-never = has not read this setup yet
ai-runner-behind = has not read the last change yet
ai-runner-current = knows the last change
ai-why-runner-never = No runner has read this AI player's setup yet, so none of its decks is checked. Start its runner with a runner token that lists it.
ai-why-wrong-mind = Its runner plays another mind than this one, so it does not play. Correct the runner's configuration.
ai-why-mind-not-ready = Its mind is not ready: the runner cannot reach the model or load it.
ai-why-no-facts = Its runner lacks the card data it checks decks with.
ai-why-no-deck = Its runner has no deck it may play.
ai-why-stopping = Its runner is stopping.
ai-why-other = Its runner reports a problem. The runner's log on its machine says which.

# The mind, and the copy
ai-mind = Mind
ai-mind-hint = The minds the runners say they can play. No API key is entered here: a language model's key stays with its runner.
ai-mind-typed = Another one, typed
ai-mind-fixed = It stays for good: its Elo, its history and its label were made with this mind. For another mind, copy everything else into a new AI player.
ai-copy = Copy as new AI
ai-copy-along = It takes the decks of { $name } along ({ $decks }), with a name of its own and its own Elo.
ai-copy-rules = The prompt and the rules for its own changes come along too.
ai-create-conflict = Nothing was created. Another account holds this tag, or the AI player to copy from has changed or is gone. Leave the tag empty to draw one, or reload the page.
ai-open-new = Open the new AI player

# Ratings
ai-ratings = Elo
ai-ratings-help = An Elo in each format, as every player has. Each deck also keeps an Elo of its own, which a match moves together with this one.
ai-rating = Elo
ai-rating-none = Not played yet
ai-rating-record = { $games ->
    [one] { $games } game: { $wins } won, { $losses } lost, { $draws } drawn
   *[other] { $games } games: { $wins } won, { $losses } lost, { $draws } drawn
}
ai-rating-by-hand = set by hand to { $elo }, { $time }
ai-set-by-hand = Set by hand
ai-place = { $rank }, place { $place } of { $players }
ai-start-elo = Starting Elo (optional)
ai-start-elo-hint = From 500 to 2,239 in each format. Empty: it starts like a new player and plays its placement matches.
ai-invalid-elo = The Elo is a number from 500 to 2,239. Master is only played for.
ai-rating-form = Set the Elo by hand
ai-rating-new = New Elo
ai-rating-set = Set the Elo
ai-rating-title = Set the Elo in { $format } to { $elo }?
ai-rating-text = Its games, its record and its decks' own Elo stay, and so does what people won or lost against it. With fewer than ten games in this format it stays without a rank until it has played them. The change shows here and in the audit log as set by hand, and it earns no badge.
ai-rating-done = The Elo is set.
ai-rating-conflict = The Elo was not set: the AI player is switched on or still in a match. Switch it off and wait until its matches have ended.
ai-rating-off-first = The Elo is set by hand only while the AI player is switched off.
ai-rating-at-start = Starting Elo
ai-rating-history = Elo set by hand
ai-when = When
ai-who = Who
ai-by-you = you
ai-by-model = the model itself
ai-by-admin = an administrator

# Decks
ai-decks = Decks
ai-decks-help = Before each match one of the decks in the draw is drawn at random, each as likely as the others, before the opponent is known. Every deck passes the same check as a person's deck first. A match under way keeps the deck it began with.
ai-decks-runner = No deck is set here, so it plays the decks on its runner's machine. With the first deck you add, only the decks here count.
ai-decks-on-runner = On its runner's machine
ai-decks-checking = Its decks are still being checked, so it plays nothing yet. The runner checks them as soon as it reads this setup.
ai-decks-none-passed = None of its decks may be played. Put a deck into the draw that passed the check, or correct one that was refused.
ai-decks-drawn = in the draw: { $decks }
ai-decks-waiting = being checked: { $decks }
ai-decks-refused = refused: { $decks }
ai-draw-none = No deck in the draw: it plays no match in this format.
ai-draw-one = One deck in the draw: it plays this one in every match.
ai-draw-many = { $decks } decks in the draw, each equally likely.
ai-check-passed = Checked
ai-check-waiting = Being checked
ai-check-refused = Refused
ai-deck-in-draw = In the draw
ai-deck-in-done = The deck is in the draw.
ai-deck-out-done = The deck is out of the draw. It stays here with its Elo.
ai-deck-cards = { $cards ->
    [one] { $cards } card
   *[other] { $cards } cards
}
ai-deck-version = Version { $version }
ai-deck-by-model = last changed by the model itself
ai-deck-open = Cards and versions
ai-deck-remove-title = Remove the deck “{ $name }”?
ai-deck-remove-text = No match draws it any more; one under way is played to its end with it. The matches it was played in keep its list, and if this was the last deck here, the AI player goes back to the decks on its runner's machine.
ai-deck-removed = The deck is removed.
ai-deck-conflict = Nothing was changed: the deck changed meanwhile or is gone. It is shown as it is now.
ai-deck-gone-kept = This deck was removed meanwhile. What you typed stands here as a new list.
ai-deck-effect = A match under way keeps the deck it began with. A changed list leaves the draw until the runner has checked it.
ai-draw-effect = It counts from the next match. A match under way keeps the deck it began with.
ai-problems = What the check found, in English:
ai-section-commander = Commander
ai-section-main = Main deck
ai-section-side = Sideboard
ai-add-open = Add decks
ai-add-title = Add decks
ai-format = Format
ai-from = From
ai-from-ready = Ready-made decks
ai-from-list = A pasted list
ai-from-other = Another AI player's deck
ai-find = Search decks
ai-find-none = No deck has this in its name.
ai-ready-house = House decks
ai-ready-templates = Preconstructed decks
ai-ready-none = No runner has reported a ready-made deck for { $format } yet. Paste a list instead.
ai-pick-none = Choose at least one deck.
ai-look = Look at the cards of { $name }
ai-look-failed = The cards could not be read. Try again.
ai-other-none = No other AI player has a deck here for { $format }.
ai-other-deck = Its deck
ai-other-hint = It becomes a copy of its own: a later change there changes nothing here.
ai-deck-name = Name of the deck
ai-deck-name-hint = Up to 60 characters, to tell its decks apart.
ai-deck-name-invalid = Give the deck a name of up to 60 characters, without spaces at its ends.
ai-list = Deck list
ai-list-hint = One card per line with its count, such as “4 Lightning Bolt”. “Commander”, “Deck” and “Sideboard” on a line of their own begin a section.
ai-list-invalid = This list cannot be read. The line below the field says where.
ai-list-reads = Reads as: main deck { $main }, sideboard { $side }.
ai-list-line = Line { $line } cannot be read as a card with its count.
ai-list-whole = This list is empty or too long.
ai-deck-full = Not every deck was added. An AI player keeps up to 16 decks in a format, and a deck to copy may be gone meanwhile.
ai-deck-add = Add the deck
ai-add-effect = A new deck joins the draw once the runner has checked it. A match under way keeps the deck it began with.
ai-decks-add = Add { $decks } decks
ai-deck-added = The deck is added. It joins the draw once the runner has checked it.
ai-decks-added = The decks are added. Each joins the draw once the runner has checked it.
ai-deck-gone = This deck does not exist any more.
ai-deck-same = Nothing is different from the version in force.
ai-deck-save = Save the deck
ai-deck-saved = The deck is saved. A changed list plays once the runner has checked it.
ai-deck-restored = The earlier version is back, as a new version.
ai-in-force = In force
ai-bring-back = Bring back
ai-versions = Versions
ai-newer-title = Someone changed this meanwhile
ai-newer-text = What you typed is still there. Below is what holds now. Keep yours to save it over this version, or take this version.
ai-newer-keep = Keep what I typed
ai-newer-take = Take this version
ai-close = Close

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = What this model is told beside the rules every seat has: how it plays, what it may play, how it goes about its deck. It adds to those rules and replaces none: honesty, hidden cards and legality hold in any case. Only administrators see it.
ai-prompt-field = Text for the model
ai-prompt-length = { $typed } of { $most } characters
ai-prompt-invalid = The prompt has up to 4,000 characters, line breaks among them, and no other control characters.
ai-prompt-same = This prompt is in force already.
ai-prompt-save = Save the prompt
ai-prompt-effect = It holds from the next match. A match under way keeps the prompt it began with.
ai-prompt-saved = The prompt is saved. It holds from the next match its runner starts.
ai-prompt-conflict = Nothing was changed: someone changed this meanwhile. What you typed is still there.
ai-prompt-none = No prompt
ai-prompt-take = Put into the field

# What a language model may change in its decks
ai-changes = Its own deck changes
ai-changes-lead = Between matches the model may change its decks itself, within these rules. Each change is a version of the deck with its note, checked like any other, and you can take it back.
ai-changes-on = The model may change its decks
ai-changes-off = The model may not change its decks.
ai-changes-today = Cards changed today: { $cards } of { $most }.
ai-changes-cards = Cards a day
ai-changes-cards-hint = 1 to 20 over all its decks together. A card taken out and one put in are one change.
ai-changes-cards-invalid = Cards a day is a number from 1 to 20.
ai-changes-colours = Colours it may add
ai-changes-colours-hint = None chosen: any colour. Colourless cards are always allowed.
ai-changes-sets = Sets it may add from
ai-changes-sets-hint = Set codes such as “M11, DMU”. Empty: any set.
ai-changes-sets-invalid = A set code has 2 to 6 letters or digits, and up to 64 fit here.
ai-changes-forbidden = Cards it never plays
ai-changes-forbidden-hint = One English card name per line, up to 64.
ai-changes-cards-named = Write one card name per line, up to 64 of them.
ai-changes-save = Save the rules
ai-changes-saved = The rules are saved.
ai-white = White
ai-blue = Blue
ai-black = Black
ai-red = Red
ai-green = Green

# The audit log
admin-audit-ai-rating-set = AI player's Elo set by hand
admin-audit-ai-deck-added = AI player's deck added
admin-audit-ai-deck-changed = AI player's deck changed
admin-audit-ai-deck-removed = AI player's deck removed
admin-audit-ai-prompt-changed = AI player's prompt changed
admin-audit-ai-deck-rules-changed = Rules for an AI player's deck changes changed
