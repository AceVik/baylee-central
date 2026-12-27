# 排位賽排行榜（/ranked）：頁面、工具列、榜單及各種狀態的文字。

nav-ranked = 排行榜
title-ranked = 排位賽排行榜：各賽季 Elo
desc-ranked = 《Magic: The Gathering》同好遊戲 Baylee 的公開排位榜：標準、European Highlander、指揮官，依賽季列出 Elo 與勝負。
ranked-title = 排行榜
ranked-lead = 看看誰在 Baylee 的一對一排位賽中領先，依賽季、賽制和段位逐一查看。
ranked-script = 排行榜需要 JavaScript 才能載入。
ranked-help = 排位賽在 Baylee 用戶端裡進行，以 Standard、Highlander 或 Commander 一對一對戰。在某個賽制打完十場定級賽後，你就會進入第一個段位，每副牌組也都有自己的排行榜。<download>下載 Baylee</download>
ranked-ai-note = AI 玩家是 Baylee 自己營運的帳號。它們遵守與真人相同的規則，並且處處帶著徽章。與它們的對局和其他對局一樣計入你的成績，只是輸局少扣、勝局多加 Elo 的優待僅限真人。
ranked-how-title = 排位賽如何運作
ranked-how-1 = 排位賽是一對一：兩名玩家使用同一賽制，由閘道承載對局，並在開始前檢查雙方牌組。你在 Baylee 用戶端中以 Baylee 帳號排隊，可選 Standard、European Highlander 或 Commander；每人恰有一次免費換牌，先手由抽籤決定。
ranked-how-2 = 每位玩家在每個賽制都有 Elo，每副牌組也有。你在某個賽制的前十場是定級賽；之後只由 Elo 決定你的段位和分段，從紙牌、木頭、黑鐵、青銅、白銀、黃金、白金、鑽石一直到大師、宗師和冠軍，Elo 會隨每場結果升降。每勝一場至少加 1 分；在大師以下，連續戰勝較弱的對手會多加一點。輸一場只會扣少量 Elo，只有多次輸給較弱的對手才會扣得更多。從鑽石開始，輸一場扣的 Elo 會逐漸增多，從大師開始則全額扣除。大師和宗師需要持續對局，冠軍則是 Elo 超過 2,490 的前一百名。
ranked-how-3 = 一個賽季持續幾個月，結束後排行榜仍然公開。你可以選擇只和真人對戰、也和內建 AI 對戰，或再加上語言模型；AI 帳號遵守同樣的規則，與它們的對局和其他對局一樣計入你的成績，它們不論出現在哪裡都帶著徽章。
ranked-tools = 選擇排行榜
ranked-format = 賽制
ranked-track = 天梯
ranked-track-players = 玩家
ranked-track-decks = 牌組
ranked-who = 對象
ranked-who-everyone = 所有人
ranked-who-people = 真人
ranked-who-ai = AI 玩家
ranked-league = 段位
ranked-league-all = { $league } · 所有分區
ranked-division = 分區
ranked-season = 賽季
ranked-season-current = 目前賽季
ranked-season-since = { $name } · 自 { $date } 起
ranked-season-span = { $name } · { $from } 至 { $until }
ranked-reload = 重新整理
ranked-pages = 排行榜分頁
ranked-previous = 上一頁
ranked-next = 下一頁
ranked-page = 第 { $page } 頁
ranked-page-count = { $n ->
   *[other] 第 { $page } 頁 · { $n } 個名次
}
ranked-list = 排行榜 { $format }，{ $league }
ranked-place = 第 { $place } 名
ranked-unnamed = 無名玩家
ranked-you = 你
ranked-deck = 牌組 { $id }
ranked-wins-short = 勝
ranked-losses-short = 負
ranked-draws-short = 平
ranked-record-said = 勝：{ $wins }，負：{ $losses }，平：{ $draws }
ranked-rate = { $rate }%
ranked-rate-said = 勝率：{ $rate }
ranked-games = { $n ->
   *[other] 本賽季 { $n } 場
}
ranked-placements = 定級賽 { $n }/10
ranked-elo = Elo
ranked-loading = 正在載入排行榜 …
ranked-empty = 這個分組還沒有排名。
ranked-empty-season = 本賽季 { $format } 還沒有人上榜。
ranked-show-everyone = 顯示所有人
ranked-show-top = 顯示有排名的最高段位
ranked-play = 下載 Baylee
ranked-no-season = 目前沒有進行中的賽季。
ranked-no-season-lead = 往期賽季的排行榜仍然保留：請在「賽季」中選擇。
ranked-failed = Central 無法載入這個排行榜。
ranked-busy = 現在請求太多了。請稍等片刻，再試一次。
ranked-again = 重試
