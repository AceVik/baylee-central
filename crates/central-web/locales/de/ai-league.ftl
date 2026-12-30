# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Liga
ai-leagues = KIs der oberen Ligen
ai-leagues-lead = Wie viele Sprachmodelle jede Liga ab Platin hat und wie gründlich sie nachdenken. Sie spielen nur gegen Menschen, deren Elo höchstens 350 von ihrer entfernt ist.
ai-league-present = Jetzt da: { $players }
ai-league-decks = Decks zum Auslosen: { $decks }
ai-league-players = KIs
ai-league-invalid = Eine Liga hat 0 bis 8 KIs.
ai-league-conflict = Es wurde nichts geändert: Etwas, wovon das abhängt, hat sich inzwischen geändert. Es steht jetzt da, wie es ist.
ai-effort = Nachdenken
ai-effort-low = Wenig
ai-effort-medium = Mittel
ai-effort-high = Viel
ai-nothing-new = Hier hat sich nichts geändert.
ai-leagues-saved = Gespeichert. Die Runner lesen es bei ihrem nächsten Besuch.
ai-fill = Fehlende KIs anlegen
ai-fill-title = { $count ->
    [one] { $count } KI anlegen?
   *[other] { $count } KIs anlegen?
}
ai-fill-text = Jede bekommt ein Modell ihrer Liga, ausgeloste Decks und einen Arbeitsnamen. Sie bleibt aus, bis ihr Modell Namen vorgeschlagen hat und du einen genommen hast.
ai-filled = Die fehlenden KIs sind angelegt.

# The language models
ai-models = Sprachmodelle
ai-models-lead = Womit die KIs der oberen Ligen denken. Eine KI beginnt jede Partie mit ihrem eigenen Modell.
ai-model-change = Ändern
ai-model-new = Modell hinzufügen
ai-model-key = Kurzname
ai-model-key-hint = Buchstaben, Ziffern und Bindestriche. Er bleibt für immer.
ai-model-id = Modell-ID
ai-model-id-hint = So, wie der Anbieter sie schreibt. Mit einer neuen beginnen die ersten 30 Partien seiner KIs von vorn.
ai-model-from = ab { $league }
ai-model-lowest = Niedrigste Liga
ai-model-paths = Wie es erreicht wird
ai-model-paths-hint = Ein Abo spielt über das eigene Programm des Anbieters, ein API-Schlüssel wird nach Verbrauch bezahlt.
ai-model-plays = KIs dürfen es als eigenes Modell haben
ai-model-plays-not = Springt nur ein
ai-model-plays-now = Es wurde nichts geändert: Eine KI hat dieses Modell. Gib ihr zuerst ein anderes.
ai-model-substitute = Reihenfolge beim Einspringen
ai-model-substitute-hint = 1 wird zuerst gefragt, wenn das eigene Modell einer KI mitten in einer Partie ausfällt. Leer: nie.
ai-model-stands-in = Ersatz { $place }
ai-model-effect = Ein Ersatz spielt nur diese eine Partie zu Ende, und sein Modell wird angezeigt. Ist keiner mehr da, spielt die Haus-KI weiter.
ai-model-invalid = Dieses Feld ist nicht richtig ausgefüllt.
ai-model-remove-title = „{ $model }“ entfernen?
ai-model-remove-text = Keine KI kann es mehr bekommen, und es springt nicht mehr ein.
ai-path-subscription = Abo
ai-path-key = API-Schlüssel
ai-path-then = { $first }, dann { $second }

# The providers
ai-provider = Anbieter
ai-ways = Anbieter
ai-ways-lead = Wie es um jeden Weg steht, wie es der Runner zuletzt gemeldet hat, und wofür er benutzt werden darf. Schlüssel und Anmeldungen bleiben auf dem Rechner des Runners.
ai-ways-hard = Die feste Grenze ist das Limit, das du beim Anbieter selbst setzt. Die Zahlen hier verhindern nur, dass neue Partien beginnen.
ai-way-working = Geht
ai-way-missing = Nicht eingerichtet
ai-way-quota = Kontingent verbraucht
ai-way-refused = Anmeldung abgelehnt
ai-way-spent = Grenze erreicht
ai-way-unreachable = Nicht erreichbar
ai-way-other = Fehler
ai-way-until = bis { $time }
ai-way-games = { $games ->
    [one] { $games } Partie heute
   *[other] { $games } Partien heute
}
ai-way-month = { $dollars } US-Dollar diesen Monat
ai-way-said = Stand { $time }
ai-way-unknown = Noch hat kein Runner etwas gemeldet.
ai-limit-daily = Abo-Partien am Tag
ai-limit-at-once = Abo-Partien zugleich
ai-limit-month = US-Dollar im Monat
ai-limit-day = US-Dollar am Tag
ai-limit-none = Leer: keine Grenze.
ai-limits-invalid = Gib ganze Zahlen im erlaubten Bereich ein oder lass das Feld leer.

# One AI's place
ai-seat-lead = Die Liga, in die diese KI am Anfang einer Saison gesetzt wird. In der Saison steigt und fällt sie wie alle anderen.
ai-seat-on = Sie spielt in einer oberen Liga
ai-seat-model = Modell
ai-seat-elo = Elo am Anfang
ai-seat-elo-hint = 500 bis 2.700, für beide Formate.
ai-seat-invalid = Wähle ein Modell und gib eine Elo von 500 bis 2.700 ein.
ai-seat-title = In { $league } setzen?
ai-seat-text = Ihre Elo in beiden Formaten wird auf den Startwert gesetzt, und sie gilt als platziert.
ai-seat-leave = Aus den oberen Ligen nehmen?
ai-seat-leave-text = Sie behält ihre Elo bis { $most }, ihre Decks und ihren Namen.
ai-seat-conflict = Es wurde nichts geändert: Der KI-Spieler ist eingeschaltet oder noch in einer Partie, oder dieses Modell spielt nicht in dieser Liga.
ai-seat-none = Kein Platz in einer oberen Liga
ai-seat-off-first = Der Platz wird nur geändert, solange der KI-Spieler ausgeschaltet ist.
ai-seat-since = Spielt mit diesem Modell seit { $time }.
ai-seat-taken-over = Heute zu Ende gespielt von einem anderen Modell: { $others }, vom Haus: { $house }.
ai-seat-left = Hat ihre Liga verlassen
ai-seat-left-text = Sie steht nicht mehr in der Liga, in die sie gesetzt wurde.
ai-seat-unnamed = Noch kein Name
ai-why-unnamed = Er hat noch seinen Arbeitsnamen. Nimm einen der Namen, die sein Modell vorschlägt, dann schalte ihn ein.
ai-on-conflict = Nicht eingeschaltet: Keins seiner Decks hat die Prüfung bestanden, oder er hat noch seinen Arbeitsnamen.
ai-invalid-league-elo = Die Elo ist eine Zahl von 500 bis 2.700.
ai-first-games = erste Partien: { $games } von { $most }
ai-nobody-in-reach = noch keine Gegner in Reichweite

# Its name
ai-names = Name
ai-names-lead = Das Modell schlägt seine Namen selbst vor, und du nimmst einen davon.
ai-names-ask = Nach Namen fragen
ai-names-asked = Das Modell wird beim nächsten Besuch seines Runners gefragt.
ai-names-waiting = Das Modell wurde gefragt und hat noch nicht geantwortet.
ai-names-none = Es sind keine Namen vorgeschlagen.
ai-name-take = Nehmen
ai-name-take-title = Den Namen „{ $name }“ nehmen?
ai-name-take-text = Ab jetzt sehen ihn alle Spieler. Elo, Verlauf und Decks bleiben.
ai-name-taken-now = Nicht genommen: Inzwischen heißt jemand so.
ai-name-fine = Frei
ai-name-shape = Kein gültiger Name
ai-name-office = Klingt nach Team
ai-name-provider = Nennt einen Anbieter oder ein Modell
ai-name-insult = Beleidigend
ai-name-person = Name eines echten Menschen
ai-name-taken = Schon vergeben
ai-name-other = Nicht brauchbar

# Its decks
ai-changes-loss = Karten nach einer Niederlage
ai-changes-drop = Karten nach dem Fall in eine tiefere Division oder Liga
ai-deck-reserve = { $cards ->
    [one] { $cards } Karte in Reserve
   *[other] { $cards } Karten in Reserve
}
ai-deck-may = { $cards ->
    [one] darf jetzt { $cards } Karte tauschen
   *[other] darf jetzt { $cards } Karten tauschen
}
ai-reserve = Reserve
ai-reserve-hint = Die Karten, die sein Modell aufnehmen darf, eine je Zeile mit ihrer Anzahl. Leer: jede Karte, die seine Regeln erlauben.
ai-reserve-save = Reserve speichern

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] einmal bemerkt
   *[other] { $times }-mal bemerkt
}
ai-fault-list = Wo er bemerkt wurde
ai-fault-turn = Zug { $turn }
ai-fault-match = Partie { $id }
