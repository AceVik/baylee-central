# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = Giocatore IA
ai-all = Tutti i giocatori IA
ai-open = Configura
ai-gone = Questo giocatore IA non esiste più.
ai-account = Account
ai-on-waits = Attivo, ma non gioca
ai-today-of = { $games } di { $most }
ai-read-at = Ultima lettura della configurazione dal runner
ai-runner-never = non ha ancora letto questa configurazione
ai-runner-behind = non ha ancora letto l'ultima modifica
ai-runner-current = conosce l'ultima modifica
ai-why-runner-never = Nessun runner ha ancora letto la configurazione di questo giocatore IA, quindi nessuno dei suoi mazzi è controllato. Avvia il suo runner con un token del runner che lo elenca.
ai-why-wrong-mind = Il suo runner gioca con una mente diversa da questa, quindi non gioca. Correggi la configurazione del runner.
ai-why-mind-not-ready = La sua mente non è pronta: il runner non riesce a raggiungere il modello o a caricarlo.
ai-why-no-facts = Al suo runner mancano i dati delle carte con cui controlla i mazzi.
ai-why-no-deck = Il suo runner non ha nessun mazzo che possa giocare.
ai-why-stopping = Il suo runner si sta fermando.
ai-why-other = Il suo runner segnala un problema. Il registro del runner sulla sua macchina dice quale.

# The mind, and the copy
ai-mind = Mente
ai-mind-hint = Le menti che i runner dicono di poter giocare. Qui non si inserisce nessuna chiave API: quella di un modello linguistico resta nel suo runner.
ai-mind-typed = Un'altra, da scrivere
ai-mind-fixed = Resta per sempre: il suo Elo, il suo storico e la sua etichetta sono nati con questa mente. Per un'altra mente, copia tutto il resto in un nuovo giocatore IA.
ai-copy = Copia come nuova IA
ai-copy-along = Prende con sé i mazzi di { $name } ({ $decks }), con nome ed Elo propri.
ai-copy-rules = Porta con sé anche il prompt e le regole per le sue modifiche.
ai-create-conflict = Non è stato creato nulla. Un altro account ha questo tag, oppure il giocatore IA da copiare è cambiato o non c'è più. Lascia vuoto il tag per sorteggiarne uno, o ricarica la pagina.
ai-open-new = Apri il nuovo giocatore IA

# Ratings
ai-ratings = Elo
ai-ratings-help = Un Elo per formato, come per ogni giocatore. Anche ogni mazzo ha un proprio Elo, che una partita muove insieme a questo.
ai-rating = Elo
ai-rating-none = Non ancora giocato
ai-rating-record = { $games ->
    [one] { $games } partita: vinte { $wins }, perse { $losses }, pari { $draws }
   *[other] { $games } partite: vinte { $wins }, perse { $losses }, pari { $draws }
}
ai-rating-by-hand = impostato a mano a { $elo }, { $time }
ai-set-by-hand = Impostato a mano
ai-place = { $rank }, posto { $place } di { $players }
ai-start-elo = Elo iniziale (facoltativo)
ai-start-elo-hint = Da 500 a 2.239 in ogni formato. Vuoto: comincia come un nuovo giocatore e gioca le sue partite di piazzamento.
ai-invalid-elo = L'Elo è un numero da 500 a 2.239. Master si raggiunge solo giocando.
ai-rating-form = Impostare l'Elo a mano
ai-rating-new = Nuovo Elo
ai-rating-set = Imposta l'Elo
ai-rating-title = Impostare l'Elo in { $format } a { $elo }?
ai-rating-text = Le sue partite, il suo bilancio e l'Elo dei suoi mazzi restano, e così ciò che le persone hanno vinto o perso contro di lui. Con meno di dieci partite in questo formato resta senza rango finché non le ha giocate. La modifica appare qui e nel registro di audit come fatta a mano e non dà distintivi.
ai-rating-done = L'Elo è impostato.
ai-rating-conflict = L'Elo non è stato impostato: il giocatore IA è attivo o ancora in partita. Disattivalo e aspetta che le sue partite finiscano.
ai-rating-off-first = L'Elo si imposta a mano solo mentre il giocatore IA è disattivato.
ai-rating-at-start = Elo iniziale
ai-rating-history = Elo impostato a mano
ai-when = Quando
ai-who = Chi
ai-by-you = tu
ai-by-model = il modello stesso
ai-by-admin = un amministratore

# Decks
ai-decks = Mazzi
ai-decks-help = Prima di ogni partita viene estratto a caso uno dei mazzi in sorteggio, tutti con la stessa probabilità e prima di conoscere l'avversario. Ogni mazzo supera prima lo stesso controllo del mazzo di una persona. Una partita in corso tiene il mazzo con cui è cominciata.
ai-decks-runner = Qui non è impostato nessun mazzo, quindi gioca quelli sulla macchina del suo runner. Dal primo mazzo che aggiungi contano solo i mazzi qui.
ai-decks-on-runner = Sulla macchina del suo runner
ai-decks-checking = I suoi mazzi sono ancora in controllo, quindi non gioca ancora. Il runner li controlla appena legge questa configurazione.
ai-decks-none-passed = Nessuno dei suoi mazzi può essere giocato. Metti in sorteggio un mazzo che ha superato il controllo, o correggine uno rifiutato.
ai-decks-drawn = in sorteggio: { $decks }
ai-decks-waiting = in controllo: { $decks }
ai-decks-refused = rifiutati: { $decks }
ai-draw-none = Nessun mazzo in sorteggio: in questo formato non gioca partite.
ai-draw-one = Un mazzo in sorteggio: lo gioca in ogni partita.
ai-draw-many = { $decks } mazzi in sorteggio, tutti con la stessa probabilità.
ai-check-passed = Controllato
ai-check-waiting = In controllo
ai-check-refused = Rifiutato
ai-deck-in-draw = In sorteggio
ai-deck-in-done = Il mazzo è in sorteggio.
ai-deck-out-done = Il mazzo non è più in sorteggio. Resta qui con il suo Elo.
ai-deck-cards = { $cards ->
    [one] { $cards } carta
   *[other] { $cards } carte
}
ai-deck-version = Versione { $version }
ai-deck-by-model = modificato per ultimo dal modello stesso
ai-deck-open = Carte e versioni
ai-deck-remove-title = Rimuovere il mazzo «{ $name }»?
ai-deck-remove-text = Nessuna partita lo estrae più; una in corso si gioca fino alla fine con esso. Le partite in cui è stato giocato conservano la sua lista e, se era l'ultimo mazzo qui, il giocatore IA torna ai mazzi sulla macchina del suo runner.
ai-deck-removed = Il mazzo è rimosso.
ai-deck-conflict = Non è stato modificato nulla: il mazzo è cambiato nel frattempo o non c'è più. È mostrato com'è ora.
ai-deck-gone-kept = Questo mazzo è stato rimosso nel frattempo. Ciò che hai scritto è qui come nuova lista.
ai-deck-effect = Una partita in corso tiene il mazzo con cui è cominciata. Una lista modificata esce dal sorteggio finché il runner non l'ha controllata.
ai-draw-effect = Vale dalla prossima partita. Una partita in corso tiene il mazzo con cui è cominciata.
ai-problems = Che cosa ha trovato il controllo, in inglese:
ai-section-commander = Comandante
ai-section-main = Mazzo principale
ai-section-side = Sideboard
ai-add-open = Aggiungi mazzi
ai-add-title = Aggiungere mazzi
ai-format = Formato
ai-from = Da dove
ai-from-ready = Mazzi pronti
ai-from-list = Una lista incollata
ai-from-other = Il mazzo di un altro giocatore IA
ai-find = Cerca mazzi
ai-find-none = Nessun mazzo ha questo nel nome.
ai-ready-house = Mazzi della casa
ai-ready-templates = Mazzi precostruiti
ai-ready-none = Nessun runner ha ancora segnalato un mazzo pronto per { $format }. Incolla invece una lista.
ai-pick-none = Scegli almeno un mazzo.
ai-look = Guarda le carte di { $name }
ai-look-failed = Non è stato possibile leggere le carte. Riprova.
ai-other-none = Nessun altro giocatore IA ha qui un mazzo per { $format }.
ai-other-deck = Il suo mazzo
ai-other-hint = Diventa una copia a sé: una modifica successiva là non cambia nulla qui.
ai-deck-name = Nome del mazzo
ai-deck-name-hint = Fino a 60 caratteri, per distinguere i suoi mazzi.
ai-deck-name-invalid = Dai al mazzo un nome di massimo 60 caratteri, senza spazi alle estremità.
ai-list = Lista del mazzo
ai-list-hint = Una carta per riga con il numero di copie, per esempio «4 Lightning Bolt». «Commander», «Deck» e «Sideboard» su una riga propria iniziano una sezione.
ai-list-invalid = Questa lista non si può leggere. La riga sotto il campo dice dove.
ai-list-reads = Letto: mazzo principale { $main }, sideboard { $side }.
ai-list-line = La riga { $line } non si legge come una carta con il numero di copie.
ai-list-whole = Questa lista è vuota o troppo lunga.
ai-deck-full = Non tutti i mazzi sono stati aggiunti. Un giocatore IA tiene fino a 16 mazzi per formato, e un mazzo da copiare può essere sparito nel frattempo.
ai-deck-add = Aggiungi il mazzo
ai-add-effect = Un nuovo mazzo entra in sorteggio appena il runner lo ha controllato. Una partita in corso tiene il mazzo con cui è cominciata.
ai-decks-add = Aggiungi { $decks } mazzi
ai-deck-added = Il mazzo è aggiunto. Entra in sorteggio appena il runner lo ha controllato.
ai-decks-added = I mazzi sono aggiunti. Ognuno entra in sorteggio appena il runner lo ha controllato.
ai-deck-gone = Questo mazzo non esiste più.
ai-deck-same = Non c'è nessuna differenza dalla versione in vigore.
ai-deck-save = Salva il mazzo
ai-deck-saved = Il mazzo è salvato. Una lista modificata si gioca appena il runner l'ha controllata.
ai-deck-restored = La versione precedente è tornata, come nuova versione.
ai-in-force = In vigore
ai-bring-back = Ripristina
ai-versions = Versioni
ai-newer-title = Qualcuno l'ha cambiato nel frattempo
ai-newer-text = Ciò che hai scritto è ancora lì. Sotto c'è ciò che vale ora. Tieni il tuo per salvarlo sopra questa versione, oppure prendi questa versione.
ai-newer-keep = Tieni il mio
ai-newer-take = Prendi questa versione
ai-close = Chiudi

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = Ciò che si dice a questo modello oltre alle regole di ogni posto: come gioca, cosa può giocare, come tratta il suo mazzo. Si aggiunge a quelle regole e non ne sostituisce nessuna: onestà, carte nascoste e legalità valgono sempre. Lo vedono solo gli amministratori.
ai-prompt-field = Testo per il modello
ai-prompt-length = { $typed } caratteri su { $most }
ai-prompt-invalid = Il prompt ha fino a 4.000 caratteri, a capo compresi, e nessun altro carattere di controllo.
ai-prompt-same = Questo prompt è già in vigore.
ai-prompt-save = Salva il prompt
ai-prompt-effect = Vale dalla prossima partita. Una partita in corso tiene il prompt con cui è cominciata.
ai-prompt-saved = Il prompt è salvato. Vale dalla prossima partita che il suo runner inizia.
ai-prompt-conflict = Non è stato modificato nulla: qualcuno l'ha cambiato nel frattempo. Ciò che hai scritto è ancora lì.
ai-prompt-none = Nessun prompt
ai-prompt-take = Metti nel campo

# What a language model may change in its decks
ai-changes = Le sue modifiche ai mazzi
ai-changes-lead = Tra una partita e l'altra il modello può modificare da sé i suoi mazzi, entro queste regole. Ogni modifica è una versione del mazzo con la sua nota, controllata come le altre, e puoi annullarla.
ai-changes-on = Il modello può modificare i suoi mazzi
ai-changes-off = Il modello non può modificare i suoi mazzi.
ai-changes-today = Carte modificate oggi: { $cards } su { $most }.
ai-changes-cards = Carte al giorno
ai-changes-cards-hint = Da 1 a 20 per tutti i suoi mazzi insieme. Una carta tolta e una messa sono una modifica.
ai-changes-cards-invalid = «Carte al giorno» è un numero da 1 a 20.
ai-changes-colours = Colori che può aggiungere
ai-changes-colours-hint = Nessuno scelto: qualsiasi colore. Le carte incolori sono sempre permesse.
ai-changes-sets = Set da cui può aggiungere
ai-changes-sets-hint = Codici dei set come «M11, DMU». Vuoto: qualsiasi set.
ai-changes-sets-invalid = Un codice di set ha da 2 a 6 lettere o cifre, e qui ne stanno fino a 64.
ai-changes-forbidden = Carte che non gioca mai
ai-changes-forbidden-hint = Un nome di carta inglese per riga, fino a 64.
ai-changes-cards-named = Scrivi un nome di carta per riga, al massimo 64.
ai-changes-save = Salva le regole
ai-changes-saved = Le regole sono salvate.
ai-white = Bianco
ai-blue = Blu
ai-black = Nero
ai-red = Rosso
ai-green = Verde

# The audit log
admin-audit-ai-rating-set = Elo di un giocatore IA impostato a mano
admin-audit-ai-deck-added = Mazzo di un giocatore IA aggiunto
admin-audit-ai-deck-changed = Mazzo di un giocatore IA modificato
admin-audit-ai-deck-removed = Mazzo di un giocatore IA rimosso
admin-audit-ai-prompt-changed = Prompt di un giocatore IA modificato
admin-audit-ai-deck-rules-changed = Regole per le modifiche ai mazzi di un giocatore IA modificate
