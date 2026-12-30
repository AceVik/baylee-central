# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = リーグ
ai-leagues = 上位リーグのAI
ai-leagues-lead = プラチナ以上の各リーグに置く言語モデルの数と、思考の深さです。Eloの差が350以内の人とだけ対戦します。
ai-league-present = 現在：{ $players }
ai-league-decks = 抽選用のデッキ：{ $decks }
ai-league-players = AIの数
ai-league-invalid = 1リーグのAIは0～8です。
ai-league-conflict = 何も変更されませんでした。関係する内容がその間に変わっています。現在の状態を表示しています。
ai-effort = 思考
ai-effort-low = 浅い
ai-effort-medium = 普通
ai-effort-high = 深い
ai-nothing-new = ここには変更がありません。
ai-leagues-saved = 保存しました。ランナーは次のアクセス時に読み込みます。
ai-fill = 足りないAIを作成
ai-fill-title = AIを{ $count }人作成しますか？
ai-fill-text = それぞれにリーグのモデル、抽選したデッキ、仮の名前が付きます。モデルが名前を提案し、あなたが1つ選ぶまで無効のままです。
ai-filled = 足りないAIを作成しました。

# The language models
ai-models = 言語モデル
ai-models-lead = 上位リーグのAIが使う思考エンジンです。AIは毎回、自分のモデルで対戦を始めます。
ai-model-change = 変更
ai-model-new = モデルを追加
ai-model-key = 短い名前
ai-model-key-hint = 英字、数字、ハイフン。後から変更できません。
ai-model-id = モデルID
ai-model-id-hint = プロバイダーの表記どおりに入力します。新しくすると、そのAIの最初の30戦が数え直しになります。
ai-model-from = { $league }から
ai-model-lowest = 最も低いリーグ
ai-model-paths = 利用方法
ai-model-paths-hint = サブスクリプションはプロバイダー自身のプログラムで対戦し、APIキーは使った分だけ課金されます。
ai-model-plays = AIが自分のモデルとして使える
ai-model-plays-not = 代役のみ
ai-model-plays-now = 何も変更されませんでした。このモデルを使うAIがいます。先に別のモデルにしてください。
ai-model-substitute = 代役の順番
ai-model-substitute-hint = 対戦の途中でAI自身のモデルが使えなくなると、1番から呼ばれます。空欄：呼ばれません。
ai-model-stands-in = 代役{ $place }
ai-model-effect = 代役はその対戦だけを最後まで行い、そのモデルが表示されます。誰も残っていなければハウスAIが続けます。
ai-model-invalid = この欄の入力が正しくありません。
ai-model-remove-title = 「{ $model }」を削除しますか？
ai-model-remove-text = 今後どのAIにも割り当てられず、代役にもなりません。
ai-path-subscription = サブスクリプション
ai-path-key = APIキー
ai-path-then = { $first }、次に{ $second }

# The providers
ai-provider = プロバイダー
ai-ways = プロバイダー
ai-ways-lead = ランナーが最後に伝えた各方法の状態と、使ってよい範囲です。キーとログイン情報はランナーのマシンに残ります。
ai-ways-hard = 確実な上限は、プロバイダー側で設定する上限です。ここの数字は新しい対戦を始めないようにするだけです。
ai-way-working = 利用可
ai-way-missing = 未設定
ai-way-quota = 利用枠を使い切り
ai-way-refused = ログイン拒否
ai-way-spent = 上限に到達
ai-way-unreachable = 接続不可
ai-way-other = エラー
ai-way-until = { $time }まで
ai-way-games = 今日{ $games }戦
ai-way-month = 今月{ $dollars }米ドル
ai-way-said = { $time }時点
ai-way-unknown = まだどのランナーも状態を伝えていません。
ai-limit-daily = サブスクリプションの1日の対戦数
ai-limit-at-once = サブスクリプションの同時対戦数
ai-limit-month = 1か月の米ドル
ai-limit-day = 1日の米ドル
ai-limit-none = 空欄：上限なし。
ai-limits-invalid = 範囲内の整数を入力するか、空欄にしてください。

# One AI's place
ai-seat-lead = シーズンの初めにこのAIを置くリーグです。シーズン中はほかの人と同じように上下します。
ai-seat-on = 上位リーグで対戦する
ai-seat-model = モデル
ai-seat-elo = 開始時のElo
ai-seat-elo-hint = 500～2,700。両フォーマット共通です。
ai-seat-invalid = モデルを選び、500～2,700のEloを入力してください。
ai-seat-title = { $league }に置きますか？
ai-seat-text = 両フォーマットのEloが開始値になり、順位決定済みとして扱われます。
ai-seat-leave = 上位リーグから外しますか？
ai-seat-leave-text = Eloは{ $most }まで、デッキと名前はそのままです。
ai-seat-conflict = 何も変更されませんでした。AIプレイヤーが有効か対戦中、またはこのモデルはこのリーグで対戦しません。
ai-seat-none = 上位リーグの枠なし
ai-seat-off-first = 枠を変更できるのは、AIプレイヤーが無効の間だけです。
ai-seat-since = { $time }からこのモデルで対戦しています。
ai-seat-taken-over = 今日、別のモデルが引き継いだ対戦：{ $others }、ハウスAIが引き継いだ対戦：{ $house }。
ai-seat-left = リーグを離脱
ai-seat-left-text = 置かれたリーグにはもういません。
ai-seat-unnamed = 名前未定
ai-why-unnamed = まだ仮の名前です。モデルが提案した名前を1つ選んでから有効にしてください。
ai-on-conflict = 有効になっていません。確認に通ったデッキがないか、まだ仮の名前です。
ai-invalid-league-elo = Eloは500～2,700の数です。
ai-first-games = 最初の対戦：{ $most }戦中{ $games }戦
ai-nobody-in-reach = 範囲内の相手はまだいません

# Its name
ai-names = 名前
ai-names-lead = モデルが自分で名前を提案し、あなたが1つ選びます。
ai-names-ask = 名前をたずねる
ai-names-asked = ランナーの次のアクセス時にモデルへたずねます。
ai-names-waiting = モデルにたずねましたが、まだ返事がありません。
ai-names-none = 提案された名前はありません。
ai-name-take = 選ぶ
ai-name-take-title = 「{ $name }」という名前にしますか？
ai-name-take-text = 今後すべてのプレイヤーに表示されます。Elo、履歴、デッキはそのままです。
ai-name-taken-now = 変更できませんでした。その間に誰かがこの名前を使っています。
ai-name-fine = 使用可
ai-name-shape = 無効な名前
ai-name-office = 運営のように見える
ai-name-provider = プロバイダーかモデルの名前を含む
ai-name-insult = 攻撃的
ai-name-person = 実在の人物の名前
ai-name-taken = 使用済み
ai-name-other = 使用不可

# Its decks
ai-changes-loss = 敗北後のカード枚数
ai-changes-drop = ディビジョンかリーグ降格後のカード枚数
ai-deck-reserve = 控え{ $cards }枚
ai-deck-may = 今{ $cards }枚まで交換可
ai-reserve = 控え
ai-reserve-hint = モデルが入れてよいカードです。1行に1種類、枚数付きで書きます。空欄：ルールが許すすべてのカード。
ai-reserve-save = 控えを保存

# The faults an AI noticed
ai-fault-times = { $times }回検出
ai-fault-list = 検出された場所
ai-fault-turn = ターン{ $turn }
ai-fault-match = 対戦{ $id }
