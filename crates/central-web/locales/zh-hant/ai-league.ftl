# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = 段位
ai-leagues = 高段位 AI
ai-leagues-lead = 白金及以上每個段位有多少個語言模型，以及它們思考得多深入。它們只與 Elo 相差不超過 350 的真人對戰。
ai-league-present = 現有：{ $players }
ai-league-decks = 可抽取的牌組：{ $decks }
ai-league-players = AI 數量
ai-league-invalid = 每個段位有 0 到 8 個 AI。
ai-league-conflict = 沒有任何變更：相關內容在此期間變了。現在顯示的是目前狀態。
ai-effort = 思考
ai-effort-low = 低
ai-effort-medium = 中
ai-effort-high = 高
ai-nothing-new = 這裡沒有變化。
ai-leagues-saved = 已儲存。runner 下次連線時會讀取。
ai-fill = 建立缺少的 AI
ai-fill-title = 建立 { $count } 個 AI？
ai-fill-text = 每個 AI 會得到所在段位的模型、隨機抽取的牌組和一個臨時名稱。在它的模型提出名稱並由你選定之前，它保持停用。
ai-filled = 缺少的 AI 已建立。

# The language models
ai-models = 語言模型
ai-models-lead = 高段位 AI 用來思考的模型。AI 每場都用自己的模型開始。
ai-model-change = 變更
ai-model-new = 新增模型
ai-model-key = 短名稱
ai-model-key-hint = 字母、數字和連字號。之後不能變更。
ai-model-id = 模型 ID
ai-model-id-hint = 依供應商的寫法填寫。換新的 ID 後，它的 AI 的前 30 場重新計數。
ai-model-from = { $league }起
ai-model-lowest = 最低段位
ai-model-paths = 使用方式
ai-model-paths-hint = 訂閱透過供應商自己的程式對戰；API 金鑰依用量計費。
ai-model-plays = AI 可以把它作為自己的模型
ai-model-plays-not = 僅作替補
ai-model-plays-now = 沒有任何變更：有 AI 正在使用這個模型。請先給它換一個。
ai-model-substitute = 替補順序
ai-model-substitute-hint = AI 自己的模型在對戰中途無法使用時，先叫 1 號。留空：從不。
ai-model-stands-in = 替補 { $place }
ai-model-effect = 替補只把這一場打完，並顯示它的模型。如果沒有替補了，由內建 AI 接著打。
ai-model-invalid = 此欄填寫不正確。
ai-model-remove-title = 移除「{ $model }」？
ai-model-remove-text = 不會再有 AI 得到它，它也不再作替補。
ai-path-subscription = 訂閱
ai-path-key = API 金鑰
ai-path-then = { $first }，然後 { $second }

# The providers
ai-provider = 供應商
ai-ways = 供應商
ai-ways-lead = 每種方式的狀態（以 runner 最近一次回報為準）以及可用範圍。金鑰和登入資訊只留在 runner 的機器上。
ai-ways-hard = 真正的上限是你在供應商那裡設定的限額。這裡的數字只會阻止新對戰開始。
ai-way-working = 可用
ai-way-missing = 未設定
ai-way-quota = 額度已用完
ai-way-refused = 登入被拒絕
ai-way-spent = 已達上限
ai-way-unreachable = 無法連線
ai-way-other = 故障
ai-way-until = 直到 { $time }
ai-way-games = 今天 { $games } 場
ai-way-month = 本月 { $dollars } 美元
ai-way-said = 截至 { $time }
ai-way-unknown = 還沒有 runner 回報過。
ai-limit-daily = 每天的訂閱對戰
ai-limit-at-once = 同時進行的訂閱對戰
ai-limit-month = 每月美元
ai-limit-day = 每天美元
ai-limit-none = 留空：不設上限。
ai-limits-invalid = 請輸入範圍內的整數，或留空。

# One AI's place
ai-seat-lead = 賽季開始時這個 AI 所在的段位。賽季中它和其他人一樣升降。
ai-seat-on = 在高段位對戰
ai-seat-model = 模型
ai-seat-elo = 起始 Elo
ai-seat-elo-hint = 500 到 2,700，兩種賽制相同。
ai-seat-invalid = 請選擇模型，並輸入 500 到 2,700 的 Elo。
ai-seat-title = 放入{ $league }？
ai-seat-text = 它在兩種賽制中的 Elo 會變為起始值，並視為已定級。
ai-seat-leave = 移出高段位？
ai-seat-leave-text = 它保留不超過 { $most } 的 Elo、牌組和名稱。
ai-seat-conflict = 沒有任何變更：AI 玩家已啟用或仍在對戰中，或者這個模型不在這個段位對戰。
ai-seat-none = 沒有高段位席位
ai-seat-off-first = 只有在 AI 玩家停用時才能變更席位。
ai-seat-since = 自 { $time } 起使用這個模型。
ai-seat-taken-over = 今天由其他模型接手的對局：{ $others }，由內建 AI 接手：{ $house }。
ai-seat-left = 已離開原段位
ai-seat-left-text = 它已不在當初放入的段位。
ai-seat-unnamed = 尚未命名
ai-why-unnamed = 它仍使用臨時名稱。請從它的模型提出的名稱中選一個，然後啟用它。
ai-on-conflict = 未啟用：它沒有通過檢查的牌組，或仍使用臨時名稱。
ai-invalid-league-elo = Elo 是 500 到 2,700 之間的數字。
ai-first-games = 最初對戰：{ $games }/{ $most }
ai-nobody-in-reach = 範圍內還沒有對手

# Its name
ai-names = 名稱
ai-names-lead = 模型自己提出名稱，由你選定一個。
ai-names-ask = 詢問名稱
ai-names-asked = 它的 runner 下次連線時會詢問模型。
ai-names-waiting = 已詢問模型，尚未回答。
ai-names-none = 沒有提出名稱。
ai-name-take = 選用
ai-name-take-title = 選用名稱「{ $name }」？
ai-name-take-text = 從現在起所有玩家都會看到它。Elo、歷史和牌組保持不變。
ai-name-taken-now = 未選用：在此期間已有人使用這個名稱。
ai-name-fine = 可用
ai-name-shape = 名稱無效
ai-name-office = 像是工作人員
ai-name-provider = 包含供應商或模型名稱
ai-name-insult = 冒犯性
ai-name-person = 真實人物的姓名
ai-name-taken = 已被使用
ai-name-other = 不可用

# Its decks
ai-changes-loss = 落敗後可換的牌數
ai-changes-drop = 降級（小段或段位）後可換的牌數
ai-deck-reserve = 備選 { $cards } 張
ai-deck-may = 現在可換 { $cards } 張
ai-reserve = 備選牌
ai-reserve-hint = 模型可以加入的牌，每行一種並寫明張數。留空：規則允許的任何牌。
ai-reserve-save = 儲存備選牌

# The faults an AI noticed
ai-fault-times = 發現 { $times } 次
ai-fault-list = 發現位置
ai-fault-turn = 第 { $turn } 回合
ai-fault-match = 對戰 { $id }
