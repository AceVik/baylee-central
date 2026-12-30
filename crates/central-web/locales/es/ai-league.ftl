# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Liga
ai-leagues = IA de las ligas altas
ai-leagues-lead = Cuántos modelos de lenguaje tiene cada liga desde Platino y cuánto piensan. Solo juegan contra personas cuyo Elo está a 350 puntos o menos del suyo.
ai-league-present = Ahora hay: { $players }
ai-league-decks = Mazos para sortear: { $decks }
ai-league-players = IA
ai-league-invalid = Una liga tiene de 0 a 8 IA.
ai-league-conflict = No se ha cambiado nada: algo de lo que depende cambió entretanto. Se muestra como está ahora.
ai-effort = Reflexión
ai-effort-low = Poca
ai-effort-medium = Media
ai-effort-high = Mucha
ai-nothing-new = Aquí no ha cambiado nada.
ai-leagues-saved = Guardado. Los runners lo leerán en su próxima visita.
ai-fill = Crear las IA que faltan
ai-fill-title = { $count ->
    [one] ¿Crear { $count } IA?
   *[other] ¿Crear { $count } IA?
}
ai-fill-text = Cada una recibe un modelo de su liga, mazos sorteados y un nombre provisional. Sigue desactivada hasta que su modelo proponga nombres y tú elijas uno.
ai-filled = Las IA que faltaban están creadas.

# The language models
ai-models = Modelos de lenguaje
ai-models-lead = Con lo que piensan las IA de las ligas altas. Una IA empieza cada partida con su propio modelo.
ai-model-change = Cambiar
ai-model-new = Añadir un modelo
ai-model-key = Nombre corto
ai-model-key-hint = Letras, cifras y guiones. Es para siempre.
ai-model-id = ID del modelo
ai-model-id-hint = Como lo escribe el proveedor. Con uno nuevo, las primeras 30 partidas de sus IA empiezan de nuevo.
ai-model-from = desde { $league }
ai-model-lowest = Liga más baja
ai-model-paths = Cómo se accede
ai-model-paths-hint = Una suscripción juega con el programa del propio proveedor; una clave de API se paga por uso.
ai-model-plays = Las IA pueden tenerlo como modelo propio
ai-model-plays-not = Solo sustituye
ai-model-plays-now = No se ha cambiado nada: una IA tiene este modelo. Dale otro primero.
ai-model-substitute = Turno como sustituto
ai-model-substitute-hint = Se pregunta primero al 1 cuando el modelo de una IA falla en mitad de una partida. Vacío: nunca.
ai-model-stands-in = Sustituto { $place }
ai-model-effect = Un sustituto juega solo esa partida hasta el final y se muestra su modelo. Si no queda ninguno, sigue la IA de la casa.
ai-model-invalid = Este campo no está bien rellenado.
ai-model-remove-title = ¿Quitar «{ $model }»?
ai-model-remove-text = Ninguna IA podrá recibirlo y ya no sustituirá.
ai-path-subscription = Suscripción
ai-path-key = Clave de API
ai-path-then = { $first }, luego { $second }

# The providers
ai-provider = Proveedor
ai-ways = Proveedores
ai-ways-lead = Cómo está cada vía según lo último que dijo su runner, y para qué se puede usar. Las claves y los inicios de sesión se quedan en el equipo del runner.
ai-ways-hard = El tope firme es el límite que fijas con el propio proveedor. Estos números solo evitan que empiecen partidas nuevas.
ai-way-working = Funciona
ai-way-missing = Sin configurar
ai-way-quota = Cuota agotada
ai-way-refused = Inicio de sesión rechazado
ai-way-spent = Límite alcanzado
ai-way-unreachable = Inaccesible
ai-way-other = Fallo
ai-way-until = hasta { $time }
ai-way-games = { $games ->
    [one] { $games } partida hoy
   *[other] { $games } partidas hoy
}
ai-way-month = { $dollars } dólares este mes
ai-way-said = a fecha de { $time }
ai-way-unknown = Ningún runner ha dicho nada aún.
ai-limit-daily = Partidas por suscripción al día
ai-limit-at-once = Partidas por suscripción a la vez
ai-limit-month = Dólares al mes
ai-limit-day = Dólares al día
ai-limit-none = Vacío: sin límite.
ai-limits-invalid = Escribe números enteros dentro del rango o deja el campo vacío.

# One AI's place
ai-seat-lead = La liga en la que se coloca esta IA al empezar una temporada. Durante la temporada sube y baja como todos.
ai-seat-on = Juega en una liga alta
ai-seat-model = Modelo
ai-seat-elo = Elo inicial
ai-seat-elo-hint = De 500 a 2700, para ambos formatos.
ai-seat-invalid = Elige un modelo y escribe un Elo de 500 a 2700.
ai-seat-title = ¿Colocarla en { $league }?
ai-seat-text = Su Elo en ambos formatos pasa a ser el inicial y cuenta como clasificada.
ai-seat-leave = ¿Sacarla de las ligas altas?
ai-seat-leave-text = Conserva su Elo hasta { $most }, sus mazos y su nombre.
ai-seat-conflict = No se ha cambiado nada: el jugador de IA está activado o sigue en una partida, o este modelo no juega en esta liga.
ai-seat-none = Sin plaza en una liga alta
ai-seat-off-first = La plaza solo se cambia mientras el jugador de IA está desactivado.
ai-seat-since = Juega con este modelo desde { $time }.
ai-seat-taken-over = Hoy terminadas por otro modelo: { $others }, por la casa: { $house }.
ai-seat-left = Salió de su liga
ai-seat-left-text = Ya no está en la liga en la que se colocó.
ai-seat-unnamed = Aún sin nombre
ai-why-unnamed = Todavía tiene su nombre provisional. Elige uno de los nombres que propone su modelo y luego actívalo.
ai-on-conflict = No se ha activado: ninguno de sus mazos superó la comprobación o aún tiene su nombre provisional.
ai-invalid-league-elo = El Elo es un número de 500 a 2700.
ai-first-games = primeras partidas: { $games } de { $most }
ai-nobody-in-reach = aún sin rivales a su alcance

# Its name
ai-names = Nombre
ai-names-lead = El modelo propone sus nombres y tú eliges uno.
ai-names-ask = Pedir nombres
ai-names-asked = Se preguntará al modelo en la próxima visita de su runner.
ai-names-waiting = Se ha preguntado al modelo y aún no ha respondido.
ai-names-none = No hay nombres propuestos.
ai-name-take = Elegir
ai-name-take-title = ¿Elegir el nombre «{ $name }»?
ai-name-take-text = Desde ahora lo ven todos los jugadores. El Elo, el historial y los mazos se conservan.
ai-name-taken-now = No se ha elegido: alguien tiene ya este nombre.
ai-name-fine = Libre
ai-name-shape = Nombre no válido
ai-name-office = Suena a personal del equipo
ai-name-provider = Nombra a un proveedor o un modelo
ai-name-insult = Ofensivo
ai-name-person = Nombre de una persona real
ai-name-taken = Ya ocupado
ai-name-other = No utilizable

# Its decks
ai-changes-loss = Cartas tras una derrota
ai-changes-drop = Cartas tras bajar de división o de liga
ai-deck-reserve = { $cards ->
    [one] { $cards } carta en reserva
   *[other] { $cards } cartas en reserva
}
ai-deck-may = { $cards ->
    [one] puede cambiar { $cards } carta ahora
   *[other] puede cambiar { $cards } cartas ahora
}
ai-reserve = Reserva
ai-reserve-hint = Las cartas que su modelo puede incluir, una por línea con su cantidad. Vacío: cualquier carta que permitan sus reglas.
ai-reserve-save = Guardar la reserva

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] observado una vez
   *[other] observado { $times } veces
}
ai-fault-list = Dónde se observó
ai-fault-turn = Turno { $turn }
ai-fault-match = Partida { $id }
