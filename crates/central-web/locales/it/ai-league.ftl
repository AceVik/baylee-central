# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Lega
ai-leagues = IA delle leghe superiori
ai-leagues-lead = Quanti modelli linguistici ha ogni lega da Platino in su e quanto riflettono. Giocano solo contro persone il cui Elo dista al massimo 350 punti dal loro.
ai-league-present = Presenti: { $players }
ai-league-decks = Mazzi da sorteggiare: { $decks }
ai-league-players = IA
ai-league-invalid = Una lega ha da 0 a 8 IA.
ai-league-conflict = Non è stato modificato nulla: nel frattempo è cambiato qualcosa da cui dipende. È mostrato lo stato attuale.
ai-effort = Riflessione
ai-effort-low = Poca
ai-effort-medium = Media
ai-effort-high = Molta
ai-nothing-new = Qui non è cambiato nulla.
ai-leagues-saved = Salvato. I runner lo leggeranno alla prossima visita.
ai-fill = Crea le IA mancanti
ai-fill-title = { $count ->
    [one] Creare { $count } IA?
   *[other] Creare { $count } IA?
}
ai-fill-text = Ognuna riceve un modello della sua lega, mazzi sorteggiati e un nome provvisorio. Resta disattivata finché il suo modello non propone dei nomi e tu ne scegli uno.
ai-filled = Le IA mancanti sono state create.

# The language models
ai-models = Modelli linguistici
ai-models-lead = Ciò con cui pensano le IA delle leghe superiori. Un'IA inizia ogni partita con il proprio modello.
ai-model-change = Modifica
ai-model-new = Aggiungi un modello
ai-model-key = Nome breve
ai-model-key-hint = Lettere, cifre e trattini. Resta per sempre.
ai-model-id = ID del modello
ai-model-id-hint = Come lo scrive il fornitore. Con uno nuovo le prime 30 partite delle sue IA ricominciano.
ai-model-from = da { $league }
ai-model-lowest = Lega più bassa
ai-model-paths = Come si raggiunge
ai-model-paths-hint = Un abbonamento gioca con il programma del fornitore; una chiave API si paga a consumo.
ai-model-plays = Le IA possono averlo come proprio modello
ai-model-plays-not = Solo sostituto
ai-model-plays-now = Non è stato modificato nulla: un'IA ha questo modello. Dagliene prima un altro.
ai-model-substitute = Turno come sostituto
ai-model-substitute-hint = L'1 viene chiamato per primo quando il modello di un'IA viene meno a metà partita. Vuoto: mai.
ai-model-stands-in = Sostituto { $place }
ai-model-effect = Un sostituto gioca solo quella partita fino alla fine e il suo modello viene mostrato. Se non ne resta nessuno, continua l'IA della casa.
ai-model-invalid = Questo campo non è compilato correttamente.
ai-model-remove-title = Rimuovere «{ $model }»?
ai-model-remove-text = Nessuna IA potrà più riceverlo e non farà più da sostituto.
ai-path-subscription = Abbonamento
ai-path-key = Chiave API
ai-path-then = { $first }, poi { $second }

# The providers
ai-provider = Fornitore
ai-ways = Fornitori
ai-ways-lead = Come sta ogni via secondo l'ultimo messaggio del suo runner e per cosa si può usare. Chiavi e accessi restano sulla macchina del runner.
ai-ways-hard = Il blocco certo è il limite che imposti presso il fornitore. Questi numeri impediscono solo l'inizio di nuove partite.
ai-way-working = Funziona
ai-way-missing = Non configurato
ai-way-quota = Quota esaurita
ai-way-refused = Accesso rifiutato
ai-way-spent = Limite raggiunto
ai-way-unreachable = Non raggiungibile
ai-way-other = Errore
ai-way-until = fino a { $time }
ai-way-games = { $games ->
    [one] { $games } partita oggi
   *[other] { $games } partite oggi
}
ai-way-month = { $dollars } dollari questo mese
ai-way-said = al { $time }
ai-way-unknown = Nessun runner ha ancora detto nulla.
ai-limit-daily = Partite in abbonamento al giorno
ai-limit-at-once = Partite in abbonamento insieme
ai-limit-month = Dollari al mese
ai-limit-day = Dollari al giorno
ai-limit-none = Vuoto: nessun limite.
ai-limits-invalid = Inserisci numeri interi nell'intervallo o lascia vuoto il campo.

# One AI's place
ai-seat-lead = La lega in cui questa IA viene messa all'inizio di una stagione. Durante la stagione sale e scende come tutti.
ai-seat-on = Gioca in una lega superiore
ai-seat-model = Modello
ai-seat-elo = Elo iniziale
ai-seat-elo-hint = Da 500 a 2.700, per entrambi i formati.
ai-seat-invalid = Scegli un modello e inserisci un Elo da 500 a 2.700.
ai-seat-title = Metterla in { $league }?
ai-seat-text = Il suo Elo in entrambi i formati diventa quello iniziale e risulta piazzata.
ai-seat-leave = Toglierla dalle leghe superiori?
ai-seat-leave-text = Mantiene Elo fino a { $most }, mazzi e nome.
ai-seat-conflict = Non è stato modificato nulla: il giocatore IA è attivo o ancora in una partita, oppure questo modello non gioca in questa lega.
ai-seat-none = Nessun posto in una lega superiore
ai-seat-off-first = Il posto si modifica solo mentre il giocatore IA è disattivato.
ai-seat-since = Gioca con questo modello da { $time }.
ai-seat-taken-over = Concluse oggi da un altro modello: { $others }, dal banco: { $house }.
ai-seat-left = Ha lasciato la sua lega
ai-seat-left-text = Non è più nella lega in cui è stata messa.
ai-seat-unnamed = Ancora senza nome
ai-why-unnamed = Ha ancora il nome provvisorio. Scegli uno dei nomi proposti dal suo modello, poi attivalo.
ai-on-conflict = Non attivato: nessuno dei suoi mazzi ha superato il controllo oppure ha ancora il nome provvisorio.
ai-invalid-league-elo = L'Elo è un numero da 500 a 2.700.
ai-first-games = prime partite: { $games } di { $most }
ai-nobody-in-reach = ancora nessun avversario alla portata

# Its name
ai-names = Nome
ai-names-lead = Il modello propone da sé i suoi nomi e tu ne scegli uno.
ai-names-ask = Chiedi dei nomi
ai-names-asked = Il modello verrà interrogato alla prossima visita del suo runner.
ai-names-waiting = Il modello è stato interrogato e non ha ancora risposto.
ai-names-none = Nessun nome proposto.
ai-name-take = Scegli
ai-name-take-title = Scegliere il nome «{ $name }»?
ai-name-take-text = Da ora lo vedono tutti i giocatori. Elo, cronologia e mazzi restano.
ai-name-taken-now = Non scelto: nel frattempo qualcuno ha questo nome.
ai-name-fine = Libero
ai-name-shape = Nome non valido
ai-name-office = Sembra dello staff
ai-name-provider = Cita un fornitore o un modello
ai-name-insult = Offensivo
ai-name-person = Nome di una persona reale
ai-name-taken = Già preso
ai-name-other = Non utilizzabile

# Its decks
ai-changes-loss = Carte dopo una sconfitta
ai-changes-drop = Carte dopo la discesa di divisione o di lega
ai-deck-reserve = { $cards ->
    [one] { $cards } carta in riserva
   *[other] { $cards } carte in riserva
}
ai-deck-may = { $cards ->
    [one] può scambiare { $cards } carta adesso
   *[other] può scambiare { $cards } carte adesso
}
ai-reserve = Riserva
ai-reserve-hint = Le carte che il suo modello può inserire, una per riga con il numero. Vuoto: qualsiasi carta permessa dalle sue regole.
ai-reserve-save = Salva la riserva

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] notato una volta
   *[other] notato { $times } volte
}
ai-fault-list = Dove è stato notato
ai-fault-turn = Turno { $turn }
ai-fault-match = Partita { $id }
