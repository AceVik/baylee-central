# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = League
ai-leagues = AIs of the upper leagues
ai-leagues-lead = How many language models each league from Platinum up has, and how hard they think. They play only people whose Elo is within 350 of theirs.
ai-league-present = There now: { $players }
ai-league-decks = Decks to draw from: { $decks }
ai-league-players = AIs
ai-league-invalid = A league has 0 to 8 AIs.
ai-league-conflict = Nothing was changed: what this depends on changed meanwhile. It is shown as it is now.
ai-effort = Thinking
ai-effort-low = Low
ai-effort-medium = Medium
ai-effort-high = High
ai-nothing-new = Nothing has changed here.
ai-leagues-saved = Saved. The runners read it with their next visit.
ai-fill = Create the missing AIs
ai-fill-title = { $count ->
    [one] Create { $count } AI?
   *[other] Create { $count } AIs?
}
ai-fill-text = Each gets a model of its league, decks drawn at random and a working name. It stays off until its model has proposed names and you have taken one.
ai-filled = The missing AIs are created.

# The language models
ai-models = Language models
ai-models-lead = What the AIs of the upper leagues think with. An AI starts each game with its own model.
ai-model-change = Change
ai-model-new = Add a model
ai-model-key = Short name
ai-model-key-hint = Letters, digits and hyphens. It stays for good.
ai-model-id = Model ID
ai-model-id-hint = As the provider writes it. A new one starts the first 30 games of its AIs anew.
ai-model-from = from { $league }
ai-model-lowest = Lowest league
ai-model-paths = How it is reached
ai-model-paths-hint = A subscription plays through the provider's own program; an API key is billed by use.
ai-model-plays = AIs may have it as their own model
ai-model-plays-not = Stands in only
ai-model-plays-now = Nothing was changed: an AI has this model. Give it another one first.
ai-model-substitute = Turn as a substitute
ai-model-substitute-hint = 1 is asked first when an AI's own model gives out in the middle of a game. Empty: never.
ai-model-stands-in = Substitute { $place }
ai-model-effect = A substitute plays that one game to its end, and its model is shown. If none is left, the house plays on.
ai-model-invalid = This field is not filled in correctly.
ai-model-remove-title = Remove “{ $model }”?
ai-model-remove-text = No AI can get it any more, and it no longer stands in.
ai-path-subscription = Subscription
ai-path-key = API key
ai-path-then = { $first }, then { $second }

# The providers
ai-provider = Provider
ai-ways = Providers
ai-ways-lead = How each way stands, as its runner last said, and what it may be used for. Keys and sign-ins stay on the runner's machine.
ai-ways-hard = The hard stop is the limit you set with the provider itself. The numbers here only keep new games from starting.
ai-way-working = Works
ai-way-missing = Not set up
ai-way-quota = Quota used up
ai-way-refused = Sign-in refused
ai-way-spent = Limit reached
ai-way-unreachable = Not reachable
ai-way-other = Fault
ai-way-until = until { $time }
ai-way-games = { $games ->
    [one] { $games } game today
   *[other] { $games } games today
}
ai-way-month = { $dollars } US dollars this month
ai-way-said = as of { $time }
ai-way-unknown = No runner has said anything yet.
ai-limit-daily = Subscription games a day
ai-limit-at-once = Subscription games at once
ai-limit-month = US dollars a month
ai-limit-day = US dollars a day
ai-limit-none = Empty: no limit.
ai-limits-invalid = Enter whole numbers within the range, or leave the field empty.

# One AI's place
ai-seat-lead = The league this AI is put into at the start of a season. During the season it rises and falls like everyone else.
ai-seat-on = It plays in an upper league
ai-seat-model = Model
ai-seat-elo = Elo at the start
ai-seat-elo-hint = 500 to 2,700, for both formats.
ai-seat-invalid = Choose a model and enter an Elo from 500 to 2,700.
ai-seat-title = Put it into { $league }?
ai-seat-text = Its Elo in both formats becomes the start value, and it counts as placed.
ai-seat-leave = Take it out of the upper leagues?
ai-seat-leave-text = It keeps its Elo up to { $most }, its decks and its name.
ai-seat-conflict = Nothing was changed: the AI player is on or still in a match, or this model does not play in this league.
ai-seat-none = No place in an upper league
ai-seat-off-first = The place is changed only while the AI player is switched off.
ai-seat-since = Plays with this model since { $time }.
ai-seat-taken-over = Taken over today by another model: { $others }, by the house: { $house }.
ai-seat-left = Left its league
ai-seat-left-text = It is no longer in the league it was put into.
ai-seat-unnamed = No name yet
ai-why-unnamed = It still has its working name. Take one of the names its model proposes, then switch it on.
ai-on-conflict = Not switched on: none of its decks passed the check, or it still has its working name.
ai-invalid-league-elo = The Elo is a number from 500 to 2,700.
ai-first-games = first games: { $games } of { $most }
ai-nobody-in-reach = no opponents in range yet

# Its name
ai-names = Name
ai-names-lead = The model proposes its names itself, and you take one of them.
ai-names-ask = Ask for names
ai-names-asked = The model is asked at its runner's next visit.
ai-names-waiting = The model was asked and has not answered yet.
ai-names-none = No names are proposed.
ai-name-take = Take
ai-name-take-title = Take the name “{ $name }”?
ai-name-take-text = Every player sees it from now on. Elo, history and decks stay.
ai-name-taken-now = Not taken: somebody has this name meanwhile.
ai-name-fine = Free
ai-name-shape = Not a valid name
ai-name-office = Sounds like staff
ai-name-provider = Names a provider or a model
ai-name-insult = Offensive
ai-name-person = Name of a real person
ai-name-taken = Already taken
ai-name-other = Not usable

# Its decks
ai-changes-loss = Cards after a loss
ai-changes-drop = Cards after falling a division or league
ai-deck-reserve = { $cards ->
    [one] { $cards } card in reserve
   *[other] { $cards } cards in reserve
}
ai-deck-may = { $cards ->
    [one] may swap { $cards } card now
   *[other] may swap { $cards } cards now
}
ai-reserve = Reserve
ai-reserve-hint = The cards its model may put in, one per line with their number. Empty: any card its rules allow.
ai-reserve-save = Save the reserve

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] noticed once
   *[other] noticed { $times } times
}
ai-fault-list = Where it was noticed
ai-fault-turn = Turn { $turn }
ai-fault-match = Match { $id }
