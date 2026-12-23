# One AI player's page and the list at a glance (docs/ai-players.md §11, §12):
# its decks, its ratings, its mind, a language model's prompt and own changes.

# The list, and how an AI stands
ai-one = Jogador de IA
ai-all = Todos os jogadores de IA
ai-open = Configurar
ai-gone = Este jogador de IA não existe mais.
ai-account = Conta
ai-on-waits = Ativado, mas não joga
ai-today-of = { $games } de { $most }
ai-read-at = Última leitura da configuração pelo runner
ai-runner-never = ainda não leu esta configuração
ai-runner-behind = ainda não leu a última alteração
ai-runner-current = conhece a última alteração
ai-why-runner-never = Nenhum runner leu ainda a configuração deste jogador de IA, então nenhum dos decks dele foi verificado. Inicie o runner dele com um token de runner que o inclua.
ai-why-wrong-mind = O runner dele joga com outra mente que não esta, então ele não joga. Corrija a configuração do runner.
ai-why-mind-not-ready = A mente dele não está pronta: o runner não consegue acessar o modelo nem carregá-lo.
ai-why-no-facts = Faltam ao runner dele os dados de cartas com que verifica os decks.
ai-why-no-deck = O runner dele não tem nenhum deck que possa jogar.
ai-why-stopping = O runner dele está parando.
ai-why-other = O runner dele relata um problema. O log do runner na máquina dele diz qual.

# The mind, and the copy
ai-mind = Mente
ai-mind-hint = As mentes que os runners dizem conseguir jogar. Nenhuma chave de API é digitada aqui: a de um modelo de linguagem fica com o runner dele.
ai-mind-typed = Outra, digitada
ai-mind-fixed = Ela fica para sempre: o Elo, o histórico e a etiqueta nasceram com esta mente. Para outra mente, copie todo o resto para um novo jogador de IA.
ai-copy = Copiar como nova IA
ai-copy-along = Ele leva os decks de { $name } ({ $decks }), com nome e Elo próprios.
ai-copy-rules = O prompt e as regras para as próprias alterações também vão junto.
ai-create-conflict = Nada foi criado. Outra conta tem esta tag, ou o jogador de IA a copiar mudou ou não existe mais. Deixe a tag vazia para sortear uma, ou recarregue a página.
ai-open-new = Abrir o novo jogador de IA

# Ratings
ai-ratings = Elo
ai-ratings-help = Um Elo por formato, como o de todo jogador. Cada deck também tem o próprio Elo, que uma partida move junto com este.
ai-rating = Elo
ai-rating-none = Ainda não jogado
ai-rating-record = { $games ->
    [one] { $games } partida: vitórias { $wins }, derrotas { $losses }, empates { $draws }
   *[other] { $games } partidas: vitórias { $wins }, derrotas { $losses }, empates { $draws }
}
ai-rating-by-hand = definido à mão em { $elo }, { $time }
ai-set-by-hand = Definido à mão
ai-place = { $rank }, lugar { $place } de { $players }
ai-start-elo = Elo inicial (opcional)
ai-start-elo-hint = De 500 a 2.239 em cada formato. Vazio: começa como um jogador novo e joga as partidas de classificação.
ai-invalid-elo = O Elo é um número de 500 a 2.239. Mestre só se conquista jogando.
ai-rating-form = Definir o Elo à mão
ai-rating-new = Novo Elo
ai-rating-set = Definir o Elo
ai-rating-title = Definir o Elo em { $format } como { $elo }?
ai-rating-text = As partidas, o retrospecto e o Elo dos decks dele ficam, e também o que pessoas ganharam ou perderam contra ele. Com menos de dez partidas neste formato, ele fica sem ranque até jogá-las. A alteração aparece aqui e no log de auditoria como feita à mão e não rende insígnia.
ai-rating-done = O Elo está definido.
ai-rating-conflict = O Elo não foi definido: o jogador de IA está ativado ou ainda em partida. Desative-o e espere as partidas dele terminarem.
ai-rating-off-first = O Elo só é definido à mão enquanto o jogador de IA está desativado.
ai-rating-at-start = Elo inicial
ai-rating-history = Elo definido à mão
ai-when = Quando
ai-who = Quem
ai-by-you = você
ai-by-model = o próprio modelo
ai-by-admin = um administrador

# Decks
ai-decks = Decks
ai-decks-help = Antes de cada partida, um dos decks do sorteio é sorteado, todos com a mesma chance e antes de se conhecer o oponente. Cada deck passa antes pela mesma verificação do deck de uma pessoa. Uma partida em andamento mantém o deck com que começou.
ai-decks-runner = Nenhum deck está definido aqui, então ele joga os decks da máquina do runner. A partir do primeiro deck que você adicionar, só os daqui contam.
ai-decks-on-runner = Na máquina do runner
ai-decks-checking = Os decks dele ainda estão em verificação, então ele ainda não joga. O runner os verifica assim que lê esta configuração.
ai-decks-none-passed = Nenhum dos decks dele pode ser jogado. Coloque no sorteio um deck que passou na verificação ou corrija um recusado.
ai-decks-drawn = no sorteio: { $decks }
ai-decks-waiting = em verificação: { $decks }
ai-decks-refused = recusados: { $decks }
ai-draw-none = Nenhum deck no sorteio: ele não joga partidas neste formato.
ai-draw-one = Um deck no sorteio: ele o joga em todas as partidas.
ai-draw-many = { $decks } decks no sorteio, todos com a mesma chance.
ai-check-passed = Verificado
ai-check-waiting = Em verificação
ai-check-refused = Recusado
ai-deck-in-draw = No sorteio
ai-deck-in-done = O deck está no sorteio.
ai-deck-out-done = O deck saiu do sorteio. Ele fica aqui com o Elo dele.
ai-deck-cards = { $cards ->
    [one] { $cards } carta
   *[other] { $cards } cartas
}
ai-deck-version = Versão { $version }
ai-deck-by-model = última alteração feita pelo próprio modelo
ai-deck-open = Cartas e versões
ai-deck-remove-title = Remover o deck “{ $name }”?
ai-deck-remove-text = Nenhuma partida o sorteia mais; uma em andamento é jogada com ele até o fim. As partidas em que ele foi jogado mantêm a lista e, se era o último deck daqui, o jogador de IA volta aos decks da máquina do runner.
ai-deck-removed = O deck foi removido.
ai-deck-conflict = Nada foi alterado: o deck mudou nesse meio-tempo ou não existe mais. Ele é mostrado como está agora.
ai-deck-gone-kept = Este deck foi removido nesse meio-tempo. O que você digitou está aqui como uma nova lista.
ai-deck-effect = Uma partida em andamento mantém o deck com que começou. Uma lista alterada sai do sorteio até o runner verificá-la.
ai-draw-effect = Vale a partir da próxima partida. Uma partida em andamento mantém o deck com que começou.
ai-problems = O que a verificação encontrou, em inglês:
ai-section-commander = Comandante
ai-section-main = Deck principal
ai-section-side = Sideboard
ai-add-open = Adicionar decks
ai-add-title = Adicionar decks
ai-format = Formato
ai-from = De onde
ai-from-ready = Decks prontos
ai-from-list = Uma lista colada
ai-from-other = O deck de outro jogador de IA
ai-find = Procurar decks
ai-find-none = Nenhum deck tem isso no nome.
ai-ready-house = Decks da casa
ai-ready-templates = Decks pré-construídos
ai-ready-none = Nenhum runner informou ainda um deck pronto para { $format }. Cole uma lista em vez disso.
ai-pick-none = Escolha pelo menos um deck.
ai-look = Ver as cartas de { $name }
ai-look-failed = Não foi possível ler as cartas. Tente de novo.
ai-other-none = Nenhum outro jogador de IA tem aqui um deck para { $format }.
ai-other-deck = O deck dele
ai-other-hint = Vira uma cópia própria: uma alteração posterior lá não muda nada aqui.
ai-deck-name = Nome do deck
ai-deck-name-hint = Até 60 caracteres, para distinguir os decks dele.
ai-deck-name-invalid = Dê ao deck um nome de até 60 caracteres, sem espaços nas pontas.
ai-list = Lista do deck
ai-list-hint = Uma carta por linha com a quantidade, como “4 Lightning Bolt”. “Commander”, “Deck” e “Sideboard” em uma linha própria começam uma seção.
ai-list-invalid = Esta lista não pode ser lida. A linha abaixo do campo diz onde.
ai-list-reads = Lido: deck principal { $main }, sideboard { $side }.
ai-list-line = A linha { $line } não pode ser lida como uma carta com quantidade.
ai-list-whole = Esta lista está vazia ou é longa demais.
ai-deck-full = Nem todos os decks foram adicionados. Um jogador de IA guarda até 16 decks por formato, e um deck a copiar pode ter sumido nesse meio-tempo.
ai-deck-add = Adicionar o deck
ai-add-effect = Um deck novo entra no sorteio assim que o runner o verifica. Uma partida em andamento mantém o deck com que começou.
ai-decks-add = Adicionar { $decks } decks
ai-deck-added = O deck foi adicionado. Ele entra no sorteio assim que o runner o verifica.
ai-decks-added = Os decks foram adicionados. Cada um entra no sorteio assim que o runner o verifica.
ai-deck-gone = Este deck não existe mais.
ai-deck-same = Não há nenhuma diferença da versão em vigor.
ai-deck-save = Salvar o deck
ai-deck-saved = O deck foi salvo. Uma lista alterada é jogada assim que o runner a verifica.
ai-deck-restored = A versão anterior voltou, como uma nova versão.
ai-in-force = Em vigor
ai-bring-back = Trazer de volta
ai-versions = Versões
ai-newer-title = Alguém mudou isso nesse meio-tempo
ai-newer-text = O que você digitou continua ali. Abaixo está o que vale agora. Mantenha o seu para salvá-lo sobre esta versão, ou use esta versão.
ai-newer-keep = Manter o meu
ai-newer-take = Usar esta versão
ai-close = Fechar

# A language model's prompt
ai-prompt = Prompt
ai-prompt-lead = O que se diz a este modelo além das regras de cada assento: como joga, o que pode jogar, como cuida do deck. Soma-se a essas regras e não substitui nenhuma: honestidade, cartas ocultas e legalidade valem sempre. Só administradores o veem.
ai-prompt-field = Texto para o modelo
ai-prompt-length = { $typed } de { $most } caracteres
ai-prompt-invalid = O prompt tem até 4.000 caracteres, incluindo quebras de linha, e nenhum outro caractere de controle.
ai-prompt-same = Este prompt já está em vigor.
ai-prompt-save = Salvar o prompt
ai-prompt-effect = Vale a partir da próxima partida. Uma partida em andamento mantém o prompt com que começou.
ai-prompt-saved = O prompt foi salvo. Vale a partir da próxima partida que o runner começar.
ai-prompt-conflict = Nada foi alterado: alguém mudou isso nesse meio-tempo. O que você digitou continua ali.
ai-prompt-none = Sem prompt
ai-prompt-take = Colocar no campo

# What a language model may change in its decks
ai-changes = As próprias alterações de deck
ai-changes-lead = Entre as partidas, o modelo pode alterar os próprios decks, dentro destas regras. Cada alteração é uma versão do deck com a nota dele, verificada como as outras, e você pode desfazê-la.
ai-changes-on = O modelo pode alterar os próprios decks
ai-changes-off = O modelo não pode alterar os próprios decks.
ai-changes-today = Cartas alteradas hoje: { $cards } de { $most }.
ai-changes-cards = Cartas por dia
ai-changes-cards-hint = De 1 a 20 somando todos os decks. Uma carta que sai e uma que entra são uma alteração.
ai-changes-cards-invalid = “Cartas por dia” é um número de 1 a 20.
ai-changes-colours = Cores que pode adicionar
ai-changes-colours-hint = Nenhuma escolhida: qualquer cor. Cartas incolores são sempre permitidas.
ai-changes-sets = Coleções de que pode adicionar
ai-changes-sets-hint = Códigos de coleção como “M11, DMU”. Vazio: qualquer coleção.
ai-changes-sets-invalid = Um código de coleção tem de 2 a 6 letras ou dígitos, e aqui cabem até 64.
ai-changes-forbidden = Cartas que nunca joga
ai-changes-forbidden-hint = Um nome de carta em inglês por linha, até 64.
ai-changes-cards-named = Escreva um nome de carta por linha, no máximo 64.
ai-changes-save = Salvar as regras
ai-changes-saved = As regras foram salvas.
ai-white = Branco
ai-blue = Azul
ai-black = Preto
ai-red = Vermelho
ai-green = Verde

# The audit log
admin-audit-ai-rating-set = Elo de um jogador de IA definido à mão
admin-audit-ai-deck-added = Deck de um jogador de IA adicionado
admin-audit-ai-deck-changed = Deck de um jogador de IA alterado
admin-audit-ai-deck-removed = Deck de um jogador de IA removido
admin-audit-ai-prompt-changed = Prompt de um jogador de IA alterado
admin-audit-ai-deck-rules-changed = Regras de alteração de deck de um jogador de IA alteradas
