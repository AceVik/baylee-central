# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = Лига
ai-leagues = ИИ высших лиг
ai-leagues-lead = Сколько языковых моделей в каждой лиге начиная с Платины и насколько тщательно они думают. Они играют только с людьми, чьё Elo отличается не более чем на 350.
ai-league-present = Сейчас есть: { $players }
ai-league-decks = Колод для жеребьёвки: { $decks }
ai-league-players = ИИ
ai-league-invalid = В лиге от 0 до 8 ИИ.
ai-league-conflict = Ничего не изменено: за это время изменилось то, от чего это зависит. Показано текущее состояние.
ai-effort = Обдумывание
ai-effort-low = Слабое
ai-effort-medium = Среднее
ai-effort-high = Сильное
ai-nothing-new = Здесь ничего не изменилось.
ai-leagues-saved = Сохранено. Раннеры прочитают это при следующем обращении.
ai-fill = Создать недостающих ИИ
ai-fill-title = Создать ИИ ({ $count })?
ai-fill-text = Каждый получает модель своей лиги, колоды по жребию и временное имя. Он отключён, пока его модель не предложит имена и вы не выберете одно.
ai-filled = Недостающие ИИ созданы.

# The language models
ai-models = Языковые модели
ai-models-lead = Чем думают ИИ высших лиг. Каждый матч ИИ начинает со своей моделью.
ai-model-change = Изменить
ai-model-new = Добавить модель
ai-model-key = Короткое имя
ai-model-key-hint = Буквы, цифры и дефисы. Остаётся навсегда.
ai-model-id = ID модели
ai-model-id-hint = Как его пишет провайдер. С новым первые 30 матчей её ИИ начинаются заново.
ai-model-from = от лиги «{ $league }»
ai-model-lowest = Низшая лига
ai-model-paths = Как к ней обращаются
ai-model-paths-hint = Подписка играет через программу самого провайдера, ключ API оплачивается по расходу.
ai-model-plays = ИИ могут иметь её как свою модель
ai-model-plays-not = Только подменяет
ai-model-plays-now = Ничего не изменено: эта модель есть у ИИ. Сначала дайте ему другую.
ai-model-substitute = Очередь на подмену
ai-model-substitute-hint = 1 — первая, когда своя модель ИИ отказывает посреди матча. Пусто: никогда.
ai-model-stands-in = Подмена { $place }
ai-model-effect = Подмена доигрывает только этот матч, и её модель показана. Если не осталось ни одной, играет встроенный ИИ.
ai-model-invalid = Это поле заполнено неверно.
ai-model-remove-title = Убрать «{ $model }»?
ai-model-remove-text = Её больше не получит ни один ИИ, и она больше не подменяет.
ai-path-subscription = Подписка
ai-path-key = Ключ API
ai-path-then = { $first }, затем { $second }

# The providers
ai-provider = Провайдер
ai-ways = Провайдеры
ai-ways-lead = Состояние каждого доступа по последнему сообщению раннера и для чего его можно использовать. Ключи и входы остаются на машине раннера.
ai-ways-hard = Твёрдый предел — тот, что вы задаёте у самого провайдера. Эти числа лишь не дают начаться новым матчам.
ai-way-working = Работает
ai-way-missing = Не настроено
ai-way-quota = Квота исчерпана
ai-way-refused = Вход отклонён
ai-way-spent = Предел достигнут
ai-way-unreachable = Недоступно
ai-way-other = Ошибка
ai-way-until = до { $time }
ai-way-games = Матчей сегодня: { $games }
ai-way-month = Долларов США за месяц: { $dollars }
ai-way-said = по состоянию на { $time }
ai-way-unknown = Раннеры ещё ничего не сообщили.
ai-limit-daily = Матчей по подписке в день
ai-limit-at-once = Матчей по подписке одновременно
ai-limit-month = Долларов США в месяц
ai-limit-day = Долларов США в день
ai-limit-none = Пусто: без предела.
ai-limits-invalid = Введите целые числа в допустимых границах или оставьте поле пустым.

# One AI's place
ai-seat-lead = Лига, в которую этот ИИ ставится в начале сезона. В течение сезона он поднимается и опускается, как все.
ai-seat-on = Играет в высшей лиге
ai-seat-model = Модель
ai-seat-elo = Начальное Elo
ai-seat-elo-hint = От 500 до 2700, для обоих форматов.
ai-seat-invalid = Выберите модель и введите Elo от 500 до 2700.
ai-seat-title = Поставить в лигу «{ $league }»?
ai-seat-text = Его Elo в обоих форматах станет начальным, и он считается размещённым.
ai-seat-leave = Убрать из высших лиг?
ai-seat-leave-text = Он сохраняет Elo до { $most }, колоды и имя.
ai-seat-conflict = Ничего не изменено: ИИ-игрок включён или ещё в матче, либо эта модель не играет в этой лиге.
ai-seat-none = Нет места в высшей лиге
ai-seat-off-first = Место меняется, только пока ИИ-игрок отключён.
ai-seat-since = Играет с этой моделью с { $time }.
ai-seat-taken-over = Сегодня доиграно другой моделью: { $others }, встроенным ИИ: { $house }.
ai-seat-left = Покинул свою лигу
ai-seat-left-text = Он больше не в той лиге, в которую его поставили.
ai-seat-unnamed = Пока без имени
ai-why-unnamed = У него ещё временное имя. Выберите одно из имён, предложенных его моделью, затем включите его.
ai-on-conflict = Не включён: ни одна его колода не прошла проверку или у него ещё временное имя.
ai-invalid-league-elo = Elo — число от 500 до 2700.
ai-first-games = первые матчи: { $games } из { $most }
ai-nobody-in-reach = пока нет соперников в пределах досягаемости

# Its name
ai-names = Имя
ai-names-lead = Модель сама предлагает имена, а вы выбираете одно.
ai-names-ask = Спросить имена
ai-names-asked = Модель спросят при следующем обращении её раннера.
ai-names-waiting = Модель спросили, она ещё не ответила.
ai-names-none = Имена не предложены.
ai-name-take = Выбрать
ai-name-take-title = Выбрать имя «{ $name }»?
ai-name-take-text = С этого момента его видят все игроки. Elo, история и колоды остаются.
ai-name-taken-now = Не выбрано: это имя уже кто-то занял.
ai-name-fine = Свободно
ai-name-shape = Недопустимое имя
ai-name-office = Похоже на имя команды проекта
ai-name-provider = Называет провайдера или модель
ai-name-insult = Оскорбительно
ai-name-person = Имя реального человека
ai-name-taken = Уже занято
ai-name-other = Непригодно

# Its decks
ai-changes-loss = Карт после поражения
ai-changes-drop = Карт после падения в дивизионе или лиге
ai-deck-reserve = Карт в резерве: { $cards }
ai-deck-may = Может сейчас заменить карт: { $cards }
ai-reserve = Резерв
ai-reserve-hint = Карты, которые модель может добавить, по одной на строку с количеством. Пусто: любая карта, разрешённая правилами.
ai-reserve-save = Сохранить резерв

# The faults an AI noticed
ai-fault-times = Замечено раз: { $times }
ai-fault-list = Где это замечено
ai-fault-turn = Ход { $turn }
ai-fault-match = Матч { $id }
