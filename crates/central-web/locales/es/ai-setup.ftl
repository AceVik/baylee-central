# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = Jugador de IA
ai-all = Todos los jugadores de IA
ai-open = Configurar
ai-gone = Este jugador de IA ya no existe.
ai-account = Cuenta
ai-on-waits = Activado, pero no juega
ai-today-of = { $games } de { $most }
ai-read-at = Última lectura de la configuración por el runner
ai-runner-never = aún no ha leído esta configuración
ai-runner-behind = aún no ha leído el último cambio
ai-runner-current = conoce el último cambio
ai-why-runner-never = Ningún runner ha leído aún la configuración de este jugador de IA, así que ninguno de sus mazos está comprobado. Inicia su runner con un token de runner que lo incluya.
ai-why-wrong-mind = Su runner juega con otra mente distinta de esta, así que no juega. Corrige la configuración del runner.
ai-why-mind-not-ready = Su mente no está lista: el runner no puede acceder al modelo ni cargarlo.
ai-why-no-facts = A su runner le faltan los datos de cartas con los que comprueba los mazos.
ai-why-no-deck = Su runner no tiene ningún mazo que pueda jugar.
ai-why-stopping = Su runner se está deteniendo.
ai-why-other = Su runner informa de un problema. El registro del runner en su máquina dice cuál.

# The mind, and the copy
ai-mind = Mente
ai-mind-hint = Las mentes que los runners dicen poder jugar. Aquí no se introduce ninguna clave de API: la de un modelo de lenguaje se queda en su runner.
ai-mind-typed = Otra, escrita a mano
ai-mind-fixed = Se queda para siempre: su Elo, su historial y su etiqueta nacieron con esta mente. Para otra mente, copia todo lo demás en un nuevo jugador de IA.
ai-copy = Copiar como nueva IA
ai-copy-along = Se lleva los mazos de { $name } ({ $decks }), con nombre y Elo propios.
ai-copy-rules = También se lleva el prompt y las reglas para sus propios cambios.
ai-create-conflict = No se ha creado nada. Otra cuenta ya tiene este tag, o el jugador de IA que se copia ha cambiado o ya no existe. Deja el tag vacío para que se asigne uno al azar, o recarga la página.
ai-open-new = Abrir el nuevo jugador de IA

# Ratings
ai-ratings = Elo
ai-ratings-help = Un Elo por formato, como el de cualquier jugador. Cada mazo tiene además su propio Elo, que una partida mueve junto con este.
ai-rating = Elo
ai-rating-none = Aún sin jugar
ai-rating-record = { $games ->
    [one] { $games } partida: ganadas { $wins }, perdidas { $losses }, empatadas { $draws }
   *[other] { $games } partidas: ganadas { $wins }, perdidas { $losses }, empatadas { $draws }
}
ai-rating-by-hand = fijado a mano en { $elo }, { $time }
ai-set-by-hand = Fijado a mano
ai-place = { $rank }, puesto { $place } de { $players }
ai-start-elo = Elo inicial (opcional)
ai-start-elo-hint = De 500 a 2239 en cada formato. Vacío: empieza como un jugador nuevo y juega sus partidas de colocación.
ai-invalid-elo = El Elo es un número de 500 a 2239. A Maestro solo se llega jugando.
ai-rating-form = Fijar el Elo a mano
ai-rating-new = Nuevo Elo
ai-rating-set = Fijar el Elo
ai-rating-title = ¿Fijar el Elo en { $format } en { $elo }?
ai-rating-text = Sus partidas, su balance y el Elo de sus mazos se quedan, igual que lo que las personas ganaron o perdieron contra él. Con menos de diez partidas en este formato, sigue sin rango hasta que las haya jugado. El cambio aparece aquí y en el registro de auditoría como hecho a mano y no da ninguna insignia.
ai-rating-done = El Elo está fijado.
ai-rating-conflict = El Elo no se fijó: el jugador de IA está activado o sigue en una partida. Desactívalo y espera a que terminen sus partidas.
ai-rating-off-first = El Elo solo se fija a mano mientras el jugador de IA está desactivado.
ai-rating-at-start = Elo inicial
ai-rating-history = Elo fijado a mano
ai-when = Cuándo
ai-who = Quién
ai-by-you = tú
ai-by-model = el propio modelo
ai-by-admin = un administrador

# Decks
ai-decks = Mazos
ai-decks-help = Antes de cada partida se sortea uno de los mazos del sorteo, todos con la misma probabilidad y antes de conocer al rival. Cada mazo pasa primero la misma comprobación que el de una persona. Una partida en curso conserva el mazo con el que empezó.
ai-decks-runner = Aquí no hay ningún mazo, así que juega los que hay en la máquina de su runner. Desde el primer mazo que añadas solo cuentan los de aquí.
ai-decks-on-runner = En la máquina de su runner
ai-decks-checking = Sus mazos aún se están comprobando, así que todavía no juega. El runner los comprueba en cuanto lee esta configuración.
ai-decks-none-passed = Ninguno de sus mazos se puede jugar. Pon en el sorteo un mazo que haya pasado la comprobación o corrige uno rechazado.
ai-decks-drawn = en el sorteo: { $decks }
ai-decks-waiting = en comprobación: { $decks }
ai-decks-refused = rechazados: { $decks }
ai-draw-none = Ningún mazo en el sorteo: no juega partidas en este formato.
ai-draw-one = Un mazo en el sorteo: lo juega en todas las partidas.
ai-draw-many = { $decks } mazos en el sorteo, todos con la misma probabilidad.
ai-check-passed = Comprobado
ai-check-waiting = En comprobación
ai-check-refused = Rechazado
ai-deck-in-draw = En el sorteo
ai-deck-in-done = El mazo está en el sorteo.
ai-deck-out-done = El mazo ya no está en el sorteo. Se queda aquí con su Elo.
ai-deck-cards = { $cards ->
    [one] { $cards } carta
   *[other] { $cards } cartas
}
ai-deck-version = Versión { $version }
ai-deck-by-model = último cambio hecho por el propio modelo
ai-deck-open = Cartas y versiones
ai-deck-remove-title = ¿Quitar el mazo «{ $name }»?
ai-deck-remove-text = Ninguna partida lo sortea ya; una en curso se juega con él hasta el final. Las partidas en las que se jugó conservan su lista y, si era el último mazo de aquí, el jugador de IA vuelve a los mazos de la máquina de su runner.
ai-deck-removed = El mazo se ha quitado.
ai-deck-conflict = No se ha cambiado nada: el mazo cambió entretanto o ya no existe. Se muestra como está ahora.
ai-deck-gone-kept = Este mazo se quitó entretanto. Lo que escribiste está aquí como lista nueva.
ai-deck-effect = Una partida en curso conserva el mazo con el que empezó. Una lista cambiada sale del sorteo hasta que el runner la comprueba.
ai-draw-effect = Vale desde la próxima partida. Una partida en curso conserva el mazo con el que empezó.
ai-problems = Lo que encontró la comprobación, en inglés:
ai-section-commander = Comandante
ai-section-main = Mazo principal
ai-section-side = Banquillo
ai-add-open = Añadir mazos
ai-add-title = Añadir mazos
ai-format = Formato
ai-from = De dónde
ai-from-ready = Mazos preparados
ai-from-list = Una lista pegada
ai-from-other = El mazo de otro jugador de IA
ai-find = Buscar mazos
ai-find-none = Ningún mazo lleva eso en el nombre.
ai-ready-house = Mazos de la casa
ai-ready-templates = Mazos preconstruidos
ai-ready-none = Ningún runner ha comunicado aún un mazo preparado para { $format }. Pega una lista en su lugar.
ai-pick-none = Elige al menos un mazo.
ai-look = Ver las cartas de { $name }
ai-look-failed = No se han podido leer las cartas. Inténtalo de nuevo.
ai-other-none = Ningún otro jugador de IA tiene aquí un mazo para { $format }.
ai-other-deck = Su mazo
ai-other-hint = Pasa a ser una copia propia: un cambio posterior allí no cambia nada aquí.
ai-deck-name = Nombre del mazo
ai-deck-name-hint = Hasta 60 caracteres, para distinguir sus mazos.
ai-deck-name-invalid = Da al mazo un nombre de hasta 60 caracteres sin espacios en los extremos.
ai-list = Lista del mazo
ai-list-hint = Una carta por línea con su cantidad, como «4 Lightning Bolt». «Commander», «Deck» y «Sideboard» en una línea propia empiezan una sección.
ai-list-invalid = Esta lista no se puede leer. La línea bajo el campo dice dónde.
ai-list-reads = Leído: mazo principal { $main }, banquillo { $side }.
ai-list-line = La línea { $line } no se lee como una carta con su cantidad.
ai-list-whole = Esta lista está vacía o es demasiado larga.
ai-deck-full = No se añadieron todos los mazos. Un jugador de IA guarda hasta 16 mazos por formato, y un mazo que se iba a copiar puede haber desaparecido entretanto.
ai-deck-add = Añadir el mazo
ai-add-effect = Un mazo nuevo entra en el sorteo en cuanto el runner lo comprueba. Una partida en curso conserva el mazo con el que empezó.
ai-decks-add = Añadir { $decks } mazos
ai-deck-added = El mazo está añadido. Entra en el sorteo en cuanto el runner lo comprueba.
ai-decks-added = Los mazos están añadidos. Cada uno entra en el sorteo en cuanto el runner lo comprueba.
ai-deck-gone = Este mazo ya no existe.
ai-deck-same = No hay ninguna diferencia con la versión vigente.
ai-deck-save = Guardar el mazo
ai-deck-saved = El mazo está guardado. Una lista cambiada se juega en cuanto el runner la comprueba.
ai-deck-restored = La versión anterior vuelve a valer, como versión nueva.
ai-in-force = Vigente
ai-bring-back = Recuperar
ai-versions = Versiones
ai-newer-title = Alguien lo cambió entretanto
ai-newer-text = Lo que escribiste sigue ahí. Abajo está lo que vale ahora. Conserva lo tuyo para guardarlo sobre esta versión, o toma esta versión.
ai-newer-keep = Conservar lo mío
ai-newer-take = Tomar esta versión
ai-close = Cerrar

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = Lo que se le dice a este modelo además de las reglas de cada asiento: cómo juega, qué puede jugar, cómo trata su mazo. Se suma a esas reglas y no sustituye ninguna: la honestidad, las cartas ocultas y la legalidad valen siempre. Solo lo ven los administradores.
ai-prompt-field = Texto para el modelo
ai-prompt-length = { $typed } de { $most } caracteres
ai-prompt-invalid = El prompt tiene hasta 4000 caracteres, saltos de línea incluidos, y ningún otro carácter de control.
ai-prompt-same = Este prompt ya está vigente.
ai-prompt-save = Guardar el prompt
ai-prompt-effect = Vale desde la próxima partida. Una partida en curso conserva el prompt con el que empezó.
ai-prompt-saved = El prompt está guardado. Vale desde la próxima partida que empiece su runner.
ai-prompt-conflict = No se ha cambiado nada: alguien lo cambió entretanto. Lo que escribiste sigue ahí.
ai-prompt-none = Sin prompt
ai-prompt-take = Poner en el campo

# What a language model may change in its decks
ai-changes = Sus propios cambios de mazo
ai-changes-lead = Entre partidas, el modelo puede cambiar sus mazos por sí mismo dentro de estas reglas. Cada cambio es una versión del mazo con su nota, se comprueba como las demás y puedes deshacerlo.
ai-changes-on = El modelo puede cambiar sus mazos
ai-changes-off = El modelo no puede cambiar sus mazos.
ai-changes-today = Cartas cambiadas hoy: { $cards } de { $most }.
ai-changes-cards = Cartas al día
ai-changes-cards-hint = De 1 a 20 entre todos sus mazos. Una carta que sale y otra que entra son un cambio.
ai-changes-cards-invalid = «Cartas al día» es un número de 1 a 20.
ai-changes-colours = Colores que puede añadir
ai-changes-colours-hint = Ninguno elegido: cualquier color. Las cartas incoloras siempre se permiten.
ai-changes-sets = Colecciones de las que puede añadir
ai-changes-sets-hint = Códigos de colección como «M11, DMU». Vacío: cualquier colección.
ai-changes-sets-invalid = Un código de colección tiene de 2 a 6 letras o cifras, y aquí caben hasta 64.
ai-changes-forbidden = Cartas que nunca juega
ai-changes-forbidden-hint = Un nombre de carta en inglés por línea, hasta 64.
ai-changes-cards-named = Escribe un nombre de carta por línea, como máximo 64.
ai-changes-save = Guardar las reglas
ai-changes-saved = Las reglas están guardadas.
ai-white = Blanco
ai-blue = Azul
ai-black = Negro
ai-red = Rojo
ai-green = Verde

# The audit log
admin-audit-ai-rating-set = Elo de un jugador de IA fijado a mano
admin-audit-ai-deck-added = Mazo de un jugador de IA añadido
admin-audit-ai-deck-changed = Mazo de un jugador de IA cambiado
admin-audit-ai-deck-removed = Mazo de un jugador de IA quitado
admin-audit-ai-prompt-changed = Prompt de un jugador de IA cambiado
admin-audit-ai-deck-rules-changed = Reglas de cambios de mazo de un jugador de IA cambiadas
