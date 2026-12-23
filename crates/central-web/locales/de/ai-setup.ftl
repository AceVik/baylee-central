# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = KI-Spieler
ai-all = Alle KI-Spieler
ai-open = Einrichten
ai-gone = Diesen KI-Spieler gibt es nicht mehr.
ai-account = Account
ai-on-waits = Ein, spielt aber nicht
ai-today-of = { $games } von { $most }
ai-read-at = Runner las die Einrichtung zuletzt
ai-runner-never = hat diese Einrichtung noch nicht gelesen
ai-runner-behind = hat die letzte Änderung noch nicht gelesen
ai-runner-current = kennt die letzte Änderung
ai-why-runner-never = Noch kein Runner hat die Einrichtung dieses KI-Spielers gelesen, darum ist keins seiner Decks geprüft. Starte seinen Runner mit einem Runner-Token, in dem er steht.
ai-why-wrong-mind = Sein Runner spielt einen anderen Verstand als diesen, darum spielt er nicht. Berichtige die Konfiguration des Runners.
ai-why-mind-not-ready = Sein Verstand ist nicht bereit: Der Runner erreicht das Modell nicht oder kann es nicht laden.
ai-why-no-facts = Seinem Runner fehlen die Kartendaten, mit denen er Decks prüft.
ai-why-no-deck = Sein Runner hat kein Deck, das er spielen darf.
ai-why-stopping = Sein Runner hält gerade an.
ai-why-other = Sein Runner meldet ein Problem. Welches, steht im Protokoll des Runners auf seinem Rechner.

# The mind, and the copy
ai-mind = Verstand
ai-mind-hint = Was die Runner nach eigener Angabe spielen können. Hier wird kein API-Schlüssel eingegeben: Der Schlüssel eines Sprachmodells bleibt bei seinem Runner.
ai-mind-typed = Ein anderer, eingetippt
ai-mind-fixed = Er bleibt für immer: Elo, Verlauf und Label sind mit diesem Verstand entstanden. Für einen anderen Verstand kopierst du alles Übrige in einen neuen KI-Spieler.
ai-copy = Als neue KI kopieren
ai-copy-along = Er nimmt die Decks von { $name } mit ({ $decks }), mit eigenem Namen und eigener Elo.
ai-copy-rules = Der Prompt und die Regeln für eigene Änderungen kommen auch mit.
ai-create-conflict = Es wurde nichts angelegt. Diesen Tag hat schon ein anderer Account, oder der KI-Spieler, von dem kopiert wird, hat sich geändert oder ist weg. Lass den Tag leer, damit einer gezogen wird, oder lade die Seite neu.
ai-open-new = Den neuen KI-Spieler öffnen

# Ratings
ai-ratings = Elo
ai-ratings-help = Eine Elo je Format, wie jeder Spieler sie hat. Auch jedes Deck hat eine eigene Elo, die eine Partie zusammen mit dieser bewegt.
ai-rating = Elo
ai-rating-none = Noch nicht gespielt
ai-rating-record = { $games ->
    [one] { $games } Partie: { $wins } gewonnen, { $losses } verloren, { $draws } unentschieden
   *[other] { $games } Partien: { $wins } gewonnen, { $losses } verloren, { $draws } unentschieden
}
ai-rating-by-hand = von Hand auf { $elo } gesetzt, { $time }
ai-set-by-hand = Von Hand gesetzt
ai-place = { $rank }, Platz { $place } von { $players }
ai-start-elo = Start-Elo (optional)
ai-start-elo-hint = Von 500 bis 2.239 in jedem Format. Leer: Er beginnt wie ein neuer Spieler und spielt seine Platzierungspartien.
ai-invalid-elo = Die Elo ist eine Zahl von 500 bis 2.239. Master wird nur erspielt.
ai-rating-form = Elo von Hand setzen
ai-rating-new = Neue Elo
ai-rating-set = Elo setzen
ai-rating-title = Die Elo in { $format } auf { $elo } setzen?
ai-rating-text = Seine Partien, seine Bilanz und die Elo seiner Decks bleiben, ebenso, was Menschen gegen ihn gewonnen oder verloren haben. Mit weniger als zehn Partien in diesem Format bleibt er ohne Rang, bis er sie gespielt hat. Die Änderung erscheint hier und im Protokoll als von Hand gesetzt und bringt kein Abzeichen.
ai-rating-done = Die Elo ist gesetzt.
ai-rating-conflict = Die Elo wurde nicht gesetzt: Der KI-Spieler ist eingeschaltet oder noch in einer Partie. Schalte ihn aus und warte, bis seine Partien zu Ende sind.
ai-rating-off-first = Von Hand wird die Elo nur gesetzt, solange der KI-Spieler ausgeschaltet ist.
ai-rating-at-start = Start-Elo
ai-rating-history = Von Hand gesetzte Elo
ai-when = Wann
ai-who = Wer
ai-by-you = du
ai-by-model = das Modell selbst
ai-by-admin = ein Administrator

# Decks
ai-decks = Decks
ai-decks-help = Vor jeder Partie wird eins der Decks in der Auswahl zufällig gezogen, jedes gleich wahrscheinlich und bevor der Gegner feststeht. Vorher besteht jedes Deck dieselbe Prüfung wie das Deck eines Menschen. Eine laufende Partie behält das Deck, mit dem sie begann.
ai-decks-runner = Hier ist kein Deck eingerichtet, darum spielt er die Decks auf dem Rechner seines Runners. Ab dem ersten Deck, das du hinzufügst, zählen nur noch die Decks hier.
ai-decks-on-runner = Auf dem Rechner seines Runners
ai-decks-checking = Seine Decks werden noch geprüft, darum spielt er noch nicht. Der Runner prüft sie, sobald er diese Einrichtung liest.
ai-decks-none-passed = Keins seiner Decks darf gespielt werden. Nimm ein Deck in die Auswahl, das die Prüfung bestanden hat, oder berichtige ein abgelehntes.
ai-decks-drawn = in der Auswahl: { $decks }
ai-decks-waiting = in Prüfung: { $decks }
ai-decks-refused = abgelehnt: { $decks }
ai-draw-none = Kein Deck in der Auswahl: In diesem Format spielt er keine Partie.
ai-draw-one = Ein Deck in der Auswahl: Er spielt es in jeder Partie.
ai-draw-many = { $decks } Decks in der Auswahl, jedes gleich wahrscheinlich.
ai-check-passed = Geprüft
ai-check-waiting = Wird geprüft
ai-check-refused = Abgelehnt
ai-deck-in-draw = In der Auswahl
ai-deck-in-done = Das Deck ist in der Auswahl.
ai-deck-out-done = Das Deck ist nicht mehr in der Auswahl. Es bleibt hier, mit seiner Elo.
ai-deck-cards = { $cards ->
    [one] { $cards } Karte
   *[other] { $cards } Karten
}
ai-deck-version = Version { $version }
ai-deck-by-model = zuletzt vom Modell selbst geändert
ai-deck-open = Karten und Versionen
ai-deck-remove-title = Das Deck „{ $name }“ entfernen?
ai-deck-remove-text = Keine Partie zieht es mehr; eine laufende wird mit ihm zu Ende gespielt. Die Partien, in denen es gespielt wurde, behalten seine Liste, und war es das letzte Deck hier, spielt der KI-Spieler wieder die Decks auf dem Rechner seines Runners.
ai-deck-removed = Das Deck ist entfernt.
ai-deck-conflict = Es wurde nichts geändert: Das Deck hat sich inzwischen geändert oder ist weg. Es wird jetzt so gezeigt, wie es ist.
ai-deck-gone-kept = Dieses Deck wurde inzwischen entfernt. Was du getippt hast, steht hier als neue Liste.
ai-deck-effect = Eine laufende Partie behält das Deck, mit dem sie begann. Eine geänderte Liste ist nicht in der Auswahl, bis der Runner sie geprüft hat.
ai-draw-effect = Das gilt ab der nächsten Partie. Eine laufende Partie behält das Deck, mit dem sie begann.
ai-problems = Das hat die Prüfung gefunden, auf Englisch:
ai-section-commander = Commander
ai-section-main = Hauptdeck
ai-section-side = Sideboard
ai-add-open = Decks hinzufügen
ai-add-title = Decks hinzufügen
ai-format = Format
ai-from = Woher
ai-from-ready = Fertige Decks
ai-from-list = Eingefügte Liste
ai-from-other = Deck eines anderen KI-Spielers
ai-find = Decks suchen
ai-find-none = Kein Deck trägt das im Namen.
ai-ready-house = Hausdecks
ai-ready-templates = Vorgefertigte Decks
ai-ready-none = Noch hat kein Runner ein fertiges Deck für { $format } gemeldet. Füge stattdessen eine Liste ein.
ai-pick-none = Wähle mindestens ein Deck.
ai-look = Karten von { $name } ansehen
ai-look-failed = Die Karten ließen sich nicht lesen. Versuch es noch einmal.
ai-other-none = Kein anderer KI-Spieler hat hier ein Deck für { $format }.
ai-other-deck = Dessen Deck
ai-other-hint = Es wird eine eigene Kopie: Eine spätere Änderung dort ändert hier nichts.
ai-deck-name = Name des Decks
ai-deck-name-hint = Bis zu 60 Zeichen, um seine Decks zu unterscheiden.
ai-deck-name-invalid = Gib dem Deck einen Namen mit bis zu 60 Zeichen, ohne Leerzeichen am Rand.
ai-list = Deckliste
ai-list-hint = Eine Karte je Zeile mit ihrer Anzahl, zum Beispiel „4 Lightning Bolt“. „Commander“, „Deck“ und „Sideboard“ in einer eigenen Zeile beginnen einen Abschnitt.
ai-list-invalid = Diese Liste lässt sich nicht lesen. Die Zeile unter dem Feld sagt, wo.
ai-list-reads = Gelesen: Hauptdeck { $main }, Sideboard { $side }.
ai-list-line = Zeile { $line } lässt sich nicht als Karte mit Anzahl lesen.
ai-list-whole = Diese Liste ist leer oder zu lang.
ai-deck-full = Nicht jedes Deck wurde hinzugefügt. Ein KI-Spieler hat je Format bis zu 16 Decks, und ein Deck, das kopiert werden sollte, kann inzwischen weg sein.
ai-deck-add = Deck hinzufügen
ai-add-effect = Ein neues Deck kommt in die Auswahl, sobald der Runner es geprüft hat. Eine laufende Partie behält das Deck, mit dem sie begann.
ai-decks-add = { $decks } Decks hinzufügen
ai-deck-added = Das Deck ist hinzugefügt. Es kommt in die Auswahl, sobald der Runner es geprüft hat.
ai-decks-added = Die Decks sind hinzugefügt. Jedes kommt in die Auswahl, sobald der Runner es geprüft hat.
ai-deck-gone = Dieses Deck gibt es nicht mehr.
ai-deck-same = Nichts unterscheidet sich von der gültigen Version.
ai-deck-save = Deck speichern
ai-deck-saved = Das Deck ist gespeichert. Eine geänderte Liste wird gespielt, sobald der Runner sie geprüft hat.
ai-deck-restored = Die frühere Version gilt wieder, als neue Version.
ai-in-force = Gültig
ai-bring-back = Zurückholen
ai-versions = Versionen
ai-newer-title = Jemand hat das inzwischen geändert
ai-newer-text = Was du getippt hast, steht noch da. Darunter steht, was jetzt gilt. Behalte deins, um es über diese Fassung zu speichern, oder nimm diese Fassung.
ai-newer-keep = Meins behalten
ai-newer-take = Diese Fassung nehmen
ai-close = Schließen

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = Was diesem Modell zusätzlich zu den Regeln jedes Platzes gesagt wird: wie es spielt, was es spielen darf, wie es mit seinem Deck umgeht. Es ergänzt diese Regeln und ersetzt keine: Ehrlichkeit, verdeckte Karten und Regeltreue gelten immer. Nur Administratoren sehen es.
ai-prompt-field = Text für das Modell
ai-prompt-length = { $typed } von { $most } Zeichen
ai-prompt-invalid = Der Prompt hat bis zu 4.000 Zeichen, Zeilenumbrüche mitgezählt, und keine anderen Steuerzeichen.
ai-prompt-same = Dieser Prompt gilt schon.
ai-prompt-save = Prompt speichern
ai-prompt-effect = Er gilt ab der nächsten Partie. Eine laufende Partie behält den Prompt, mit dem sie begann.
ai-prompt-saved = Der Prompt ist gespeichert. Er gilt ab der nächsten Partie, die sein Runner beginnt.
ai-prompt-conflict = Es wurde nichts geändert: Jemand hat das inzwischen geändert. Was du getippt hast, steht noch da.
ai-prompt-none = Kein Prompt
ai-prompt-take = Ins Feld übernehmen

# What a language model may change in its decks
ai-changes = Eigene Deckänderungen
ai-changes-lead = Zwischen den Partien darf das Modell seine Decks selbst ändern, innerhalb dieser Regeln. Jede Änderung ist eine Version des Decks mit seiner Notiz, wird geprüft wie jede andere, und du kannst sie zurücknehmen.
ai-changes-on = Das Modell darf seine Decks ändern
ai-changes-off = Das Modell darf seine Decks nicht ändern.
ai-changes-today = Heute geänderte Karten: { $cards } von { $most }.
ai-changes-cards = Karten pro Tag
ai-changes-cards-hint = 1 bis 20 über alle seine Decks zusammen. Eine Karte heraus und eine hinein ist eine Änderung.
ai-changes-cards-invalid = „Karten pro Tag“ ist eine Zahl von 1 bis 20.
ai-changes-colours = Farben, die es aufnehmen darf
ai-changes-colours-hint = Keine gewählt: jede Farbe. Farblose Karten sind immer erlaubt.
ai-changes-sets = Sets, aus denen es aufnehmen darf
ai-changes-sets-hint = Setkürzel wie „M11, DMU“. Leer: jedes Set.
ai-changes-sets-invalid = Ein Setkürzel hat 2 bis 6 Buchstaben oder Ziffern, und bis zu 64 passen hierher.
ai-changes-forbidden = Karten, die es nie spielt
ai-changes-forbidden-hint = Ein englischer Kartenname je Zeile, bis zu 64.
ai-changes-cards-named = Schreibe einen Kartennamen je Zeile, höchstens 64.
ai-changes-save = Regeln speichern
ai-changes-saved = Die Regeln sind gespeichert.
ai-white = Weiß
ai-blue = Blau
ai-black = Schwarz
ai-red = Rot
ai-green = Grün

# The audit log
admin-audit-ai-rating-set = Elo eines KI-Spielers von Hand gesetzt
admin-audit-ai-deck-added = Deck eines KI-Spielers hinzugefügt
admin-audit-ai-deck-changed = Deck eines KI-Spielers geändert
admin-audit-ai-deck-removed = Deck eines KI-Spielers entfernt
admin-audit-ai-prompt-changed = Prompt eines KI-Spielers geändert
admin-audit-ai-deck-rules-changed = Regeln für Deckänderungen eines KI-Spielers geändert
