# ランク戦のランキング（/ranked）：ページ、そのバー、一覧、各状態の文言。

nav-ranked = ランキング
title-ranked = ランク戦ランキング：シーズン別Elo
desc-ranked = 「Magic: The Gathering」ファンゲーム Baylee のランキング。スタンダード・Highlander・統率者戦をシーズン別に、Eloと勝敗付きで。
ranked-title = ランキング
ranked-lead = Baylee の1対1のランク戦で誰がトップなのかを、シーズンごと、フォーマットごと、リーグごとに見られます。
ranked-script = ランキングの読み込みには JavaScript が必要です。
ranked-help = ランク戦は Baylee のクライアントで、Standard、Highlander、Commander の1対1で遊べます。フォーマットごとに10戦の配置戦を終えると最初のリーグに入り、デッキごとに専用のランキングもあります。<download>Baylee をダウンロード</download>
ranked-ai-note = AIプレイヤーは Baylee 自身が運営するアカウントです。人と同じルールで対戦し、どこでもバッジが付いています。AIとの対戦も、ほかの対戦と同じように成績に数えられます。ただし、負けたときに下げ幅が抑えられるのと、勝ったときに上乗せがあるのは人だけです。
ranked-how-title = ランク戦のしくみ
ranked-how-1 = ランク戦は1対1です。2人の人間が同じフォーマットで対戦し、ゲートウェイが対戦をホストして、開始前に両方のデッキを確認します。Baylee のクライアントで Baylee アカウントを使い、Standard、European Highlander、Commander でキューに並びます。無料のマリガンは各自1回のみで、先攻は抽選で決まります。
ranked-how-2 = どのフォーマットでも、プレイヤーごと、そしてデッキごとにEloがあります。フォーマットでの最初の10戦は配置戦で、その後はEloだけでリーグとディビジョンが決まります。ペーパー、ウッド、アイアン、ブロンズ、シルバー、ゴールド、プラチナ、ダイヤモンドから、マスター、グランドマスター、チャンピオンまであり、Eloは結果のたびに上下します。勝てば必ず1ポイント以上上がり、マスターより下では、格下の相手に連勝すると上げ幅が少し大きくなります。1敗だけではEloはあまり下がらず、格下の相手に負けを重ねたときだけ下げ幅が大きくなります。ダイヤモンドからは負けの重みが少しずつ増し、マスターからは負けがそのまますべて反映されます。マスターとグランドマスターは対戦を続ける必要があり、チャンピオンはElo 2,490を超える上位100人です。
ranked-how-3 = シーズンは数か月続き、終了後もランキングは公開されたままです。人とだけ対戦するか、ハウスAIとも対戦するか、言語モデルとも対戦するかは自分で選べます。AIアカウントも同じルールで対戦し、載っている場所ならどこでもバッジが付いています。AIとの対戦も、ほかの対戦と同じように成績に数えられます。
ranked-tools = ランキングを選ぶ
ranked-format = フォーマット
ranked-track = ラダー
ranked-track-players = プレイヤー
ranked-track-decks = デッキ
ranked-who = 対象
ranked-who-everyone = 全員
ranked-who-people = 人
ranked-who-ai = AIプレイヤー
ranked-league = リーグ
ranked-league-all = { $league } · 全ディビジョン
ranked-division = ディビジョン
ranked-season = シーズン
ranked-season-current = 現在のシーズン
ranked-season-since = { $name } · { $date }から
ranked-season-span = { $name } · { $from }〜{ $until }
ranked-reload = 更新
ranked-pages = ランキングのページ
ranked-previous = 前のページ
ranked-next = 次のページ
ranked-page = { $page } ページ
ranked-page-count = { $n ->
   *[other] { $page } ページ · { $n } 件
}
ranked-list = ランキング { $format }、{ $league }
ranked-place = { $place } 位
ranked-unnamed = 名前のないプレイヤー
ranked-you = あなた
ranked-deck = デッキ { $id }
ranked-wins-short = 勝
ranked-losses-short = 敗
ranked-draws-short = 分
ranked-record-said = 勝ち：{ $wins }、負け：{ $losses }、引き分け：{ $draws }
ranked-rate = { $rate }%
ranked-rate-said = 勝率：{ $rate }
ranked-games = { $n ->
   *[other] 今シーズン { $n } 戦
}
ranked-placements = 配置戦 { $n }/10
ranked-elo = Elo
ranked-loading = ランキングを読み込み中 …
ranked-empty = このグループにはまだ順位がありません。
ranked-empty-season = 今シーズンの { $format } には、まだ順位のある人がいません。
ranked-show-everyone = 全員を表示
ranked-show-top = 順位のある最上位リーグを表示
ranked-play = Baylee をダウンロード
ranked-no-season = 現在開催中のシーズンはありません。
ranked-no-season-lead = 過去のシーズンのランキングは残っています。「シーズン」から選んでください。
ranked-failed = Central がこのランキングを読み込めませんでした。
ranked-busy = ただいまリクエストが集中しています。しばらく待ってから、もう一度お試しください。
ranked-again = もう一度試す
