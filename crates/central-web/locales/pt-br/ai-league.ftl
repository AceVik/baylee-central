# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Liga
ai-leagues = IAs das ligas altas
ai-leagues-lead = Quantos modelos de linguagem cada liga a partir de Platina tem e quanto eles pensam. Eles só jogam contra pessoas cujo Elo esteja a no máximo 350 do deles.
ai-league-present = Presentes: { $players }
ai-league-decks = Decks para sortear: { $decks }
ai-league-players = IAs
ai-league-invalid = Uma liga tem de 0 a 8 IAs.
ai-league-conflict = Nada foi alterado: algo de que isso depende mudou nesse meio-tempo. O estado atual é mostrado.
ai-effort = Raciocínio
ai-effort-low = Pouco
ai-effort-medium = Médio
ai-effort-high = Muito
ai-nothing-new = Nada mudou aqui.
ai-leagues-saved = Salvo. Os runners vão ler na próxima visita.
ai-fill = Criar as IAs que faltam
ai-fill-title = { $count ->
    [one] Criar { $count } IA?
   *[other] Criar { $count } IAs?
}
ai-fill-text = Cada uma recebe um modelo da liga dela, decks sorteados e um nome provisório. Fica desativada até o modelo propor nomes e você escolher um.
ai-filled = As IAs que faltavam foram criadas.

# The language models
ai-models = Modelos de linguagem
ai-models-lead = Com o que as IAs das ligas altas pensam. Uma IA começa cada partida com o próprio modelo.
ai-model-change = Alterar
ai-model-new = Adicionar um modelo
ai-model-key = Nome curto
ai-model-key-hint = Letras, dígitos e hifens. É definitivo.
ai-model-id = ID do modelo
ai-model-id-hint = Como o provedor escreve. Com um novo, as primeiras 30 partidas das IAs dele recomeçam.
ai-model-from = a partir de { $league }
ai-model-lowest = Liga mais baixa
ai-model-paths = Como é acessado
ai-model-paths-hint = Uma assinatura joga pelo programa do próprio provedor; uma chave de API é cobrada pelo uso.
ai-model-plays = IAs podem tê-lo como modelo próprio
ai-model-plays-not = Só substitui
ai-model-plays-now = Nada foi alterado: uma IA tem este modelo. Dê outro a ela primeiro.
ai-model-substitute = Ordem como substituto
ai-model-substitute-hint = O 1 é chamado primeiro quando o modelo de uma IA falha no meio de uma partida. Vazio: nunca.
ai-model-stands-in = Substituto { $place }
ai-model-effect = Um substituto joga só aquela partida até o fim, e o modelo dele é mostrado. Se não restar nenhum, a IA da casa continua.
ai-model-invalid = Este campo não está preenchido corretamente.
ai-model-remove-title = Remover “{ $model }”?
ai-model-remove-text = Nenhuma IA poderá mais recebê-lo, e ele não substitui mais.
ai-path-subscription = Assinatura
ai-path-key = Chave de API
ai-path-then = { $first }, depois { $second }

# The providers
ai-provider = Provedor
ai-ways = Provedores
ai-ways-lead = Como está cada acesso segundo o último aviso do runner e para que pode ser usado. Chaves e logins ficam na máquina do runner.
ai-ways-hard = O limite firme é o que você define no próprio provedor. Estes números só impedem que novas partidas comecem.
ai-way-working = Funciona
ai-way-missing = Não configurado
ai-way-quota = Cota esgotada
ai-way-refused = Login recusado
ai-way-spent = Limite atingido
ai-way-unreachable = Inacessível
ai-way-other = Falha
ai-way-until = até { $time }
ai-way-games = { $games ->
    [one] { $games } partida hoje
   *[other] { $games } partidas hoje
}
ai-way-month = { $dollars } dólares neste mês
ai-way-said = em { $time }
ai-way-unknown = Nenhum runner informou nada ainda.
ai-limit-daily = Partidas por assinatura ao dia
ai-limit-at-once = Partidas por assinatura ao mesmo tempo
ai-limit-month = Dólares por mês
ai-limit-day = Dólares por dia
ai-limit-none = Vazio: sem limite.
ai-limits-invalid = Digite números inteiros dentro do intervalo ou deixe o campo vazio.

# One AI's place
ai-seat-lead = A liga em que esta IA é colocada no início de uma temporada. Durante a temporada ela sobe e desce como todos.
ai-seat-on = Ela joga em uma liga alta
ai-seat-model = Modelo
ai-seat-elo = Elo inicial
ai-seat-elo-hint = De 500 a 2.700, para os dois formatos.
ai-seat-invalid = Escolha um modelo e digite um Elo de 500 a 2.700.
ai-seat-title = Colocar em { $league }?
ai-seat-text = O Elo dela nos dois formatos passa a ser o inicial, e ela conta como classificada.
ai-seat-leave = Tirar das ligas altas?
ai-seat-leave-text = Ela mantém o Elo até { $most }, os decks e o nome.
ai-seat-conflict = Nada foi alterado: o jogador de IA está ativado ou ainda em uma partida, ou este modelo não joga nesta liga.
ai-seat-none = Sem lugar em uma liga alta
ai-seat-off-first = O lugar só é alterado enquanto o jogador de IA está desativado.
ai-seat-since = Joga com este modelo desde { $time }.
ai-seat-taken-over = Assumidas hoje por outro modelo: { $others }, pela casa: { $house }.
ai-seat-left = Saiu da liga
ai-seat-left-text = Não está mais na liga em que foi colocada.
ai-seat-unnamed = Ainda sem nome
ai-why-unnamed = Ele ainda tem o nome provisório. Escolha um dos nomes que o modelo propõe e depois ative.
ai-on-conflict = Não ativado: nenhum dos decks passou na verificação ou ele ainda tem o nome provisório.
ai-invalid-league-elo = O Elo é um número de 500 a 2.700.
ai-first-games = primeiras partidas: { $games } de { $most }
ai-nobody-in-reach = ainda sem oponentes ao alcance

# Its name
ai-names = Nome
ai-names-lead = O próprio modelo propõe os nomes, e você escolhe um.
ai-names-ask = Pedir nomes
ai-names-asked = O modelo será consultado na próxima visita do runner.
ai-names-waiting = O modelo foi consultado e ainda não respondeu.
ai-names-none = Nenhum nome proposto.
ai-name-take = Escolher
ai-name-take-title = Escolher o nome “{ $name }”?
ai-name-take-text = Todos os jogadores passam a vê-lo. Elo, histórico e decks continuam.
ai-name-taken-now = Não escolhido: alguém já tem este nome.
ai-name-fine = Livre
ai-name-shape = Nome inválido
ai-name-office = Parece da equipe
ai-name-provider = Cita um provedor ou um modelo
ai-name-insult = Ofensivo
ai-name-person = Nome de uma pessoa real
ai-name-taken = Já em uso
ai-name-other = Não utilizável

# Its decks
ai-changes-loss = Cartas após uma derrota
ai-changes-drop = Cartas após cair de divisão ou de liga
ai-deck-reserve = { $cards ->
    [one] { $cards } carta na reserva
   *[other] { $cards } cartas na reserva
}
ai-deck-may = { $cards ->
    [one] pode trocar { $cards } carta agora
   *[other] pode trocar { $cards } cartas agora
}
ai-reserve = Reserva
ai-reserve-hint = As cartas que o modelo pode incluir, uma por linha com a quantidade. Vazio: qualquer carta que as regras permitam.
ai-reserve-save = Salvar a reserva

# The faults an AI noticed
ai-fault-times = { $times ->
    [one] notado uma vez
   *[other] notado { $times } vezes
}
ai-fault-list = Onde foi notado
ai-fault-turn = Turno { $turn }
ai-fault-match = Partida { $id }
