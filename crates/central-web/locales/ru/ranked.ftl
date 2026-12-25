# Рейтинги рейтинговой игры (/ranked): страница, её панель, список и его состояния.

nav-ranked = Рейтинг
title-ranked = Рейтинг: таблицы Elo по сезонам
desc-ranked = Публичный рейтинг Baylee, фанатской игры по Magic: The Gathering: дуэли Standard, European Highlander и Commander по сезонам и лигам, с Elo, победами и поражениями.
ranked-title = Рейтинги
ranked-lead = Кто лидирует в рейтинговой игре Baylee один на один, сезон за сезоном, в каждом формате и лиге.
ranked-script = Для загрузки рейтингов нужен JavaScript.
ranked-help = Рейтинговые партии вы играете в клиенте Baylee, один на один в Standard, Highlander или Commander. Десять калибровочных партий в формате определяют вашу первую лигу, а у каждой колоды есть свой рейтинг. <download>Скачать Baylee</download>
ranked-ai-note = ИИ-игроки — это аккаунты, которыми управляет сам Baylee. Они играют по тем же правилам, что и люди, их партии засчитываются так же, и значок есть у них везде.
ranked-how-title = Как устроена рейтинговая игра
ranked-how-1 = Рейтинговая игра идёт один на один: двое людей, один и тот же формат и шлюз, который проводит партию и проверяет обе колоды до её начала. Вы встаёте в очередь в клиенте Baylee с аккаунтом Baylee в Standard, European Highlander или Commander; у каждого ровно один бесплатный муллиган, а тот, кто ходит первым, определяется жребием.
ranked-how-2 = У каждого игрока есть Elo в каждом формате, и у каждой колоды тоже. Первые десять партий в формате калибровочные; после них вашу лигу и дивизион определяет один лишь ваш Elo: от Бумаги, Дерева, Железа, Бронзы, Серебра, Золота, Платины и Алмаза до Мастера, Гроссмейстера и Чемпиона, и он растёт и падает с каждым результатом. Одно поражение стоит немного; дороже обходятся только повторные поражения от более слабых соперников. Начиная с Алмаза поражения постепенно обходятся дороже, а с Мастера засчитываются полностью. Мастеру и Гроссмейстеру нужно продолжать играть, а Чемпион — это сотня лучших выше 2 490 Elo.
ranked-how-3 = Сезон длится несколько месяцев, а его рейтинги остаются публичными и после окончания. Вы сами выбираете, встречаться ли только с людьми, ещё и с ИИ от дома или также с языковыми моделями; ИИ-аккаунты играют по тем же правилам, их партии засчитываются так же, а их значок виден везде, где они стоят.
ranked-tools = Выберите рейтинг
ranked-format = Формат
ranked-track = Таблица
ranked-track-players = Игроки
ranked-track-decks = Колоды
ranked-who = Кто
ranked-who-everyone = Все
ranked-who-people = Люди
ranked-who-ai = ИИ-игроки
ranked-league = Лига
ranked-league-all = { $league } · все дивизионы
ranked-division = Дивизион
ranked-season = Сезон
ranked-season-current = Текущий сезон
ranked-season-since = { $name } · с { $date }
ranked-season-span = { $name } · с { $from } по { $until }
ranked-reload = Обновить
ranked-pages = Страницы рейтинга
ranked-previous = Предыдущая страница
ranked-next = Следующая страница
ranked-page = Страница { $page }
ranked-page-count = { $n ->
    [one] Страница { $page } · { $n } место
    [few] Страница { $page } · { $n } места
   *[many] Страница { $page } · { $n } мест
}
ranked-list = Рейтинг { $format }, { $league }
ranked-place = Место { $place }
ranked-unnamed = Игрок без имени
ranked-you = Вы
ranked-deck = Колода { $id }
ranked-wins-short = В
ranked-losses-short = П
ranked-draws-short = Н
ranked-record-said = Победы: { $wins }, поражения: { $losses }, ничьи: { $draws }
ranked-rate = { $rate } %
ranked-rate-said = Доля побед: { $rate }
ranked-games = { $n ->
    [one] { $n } партия в этом сезоне
    [few] { $n } партии в этом сезоне
   *[many] { $n } партий в этом сезоне
}
ranked-placements = { $n }/10 калибровочных партий
ranked-elo = Elo
ranked-loading = Загрузка рейтинга …
ranked-empty = В этой группе пока нет мест в рейтинге.
ranked-empty-season = В { $format } в этом сезоне пока ни у кого нет места в рейтинге.
ranked-show-everyone = Показать всех
ranked-show-top = Показать высшую лигу с участниками
ranked-play = Скачать Baylee
ranked-no-season = Сейчас нет ни одного идущего сезона.
ranked-no-season-lead = У прошлых сезонов рейтинги сохраняются: выберите сезон в разделе «Сезон».
ranked-failed = Central не смог загрузить этот рейтинг.
ranked-busy = Сейчас слишком много запросов. Подождите немного и повторите попытку.
ranked-again = Повторить
