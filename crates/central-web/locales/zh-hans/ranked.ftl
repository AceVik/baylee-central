# 排位赛排行榜（/ranked）：页面、工具栏、榜单及各种状态的文字。

nav-ranked = 排行榜
title-ranked = 排位赛排行榜：各赛季 Elo
desc-ranked = 《Magic: The Gathering》爱好者游戏 Baylee 的公开排位榜：标准、European Highlander、指挥官，按赛季列出 Elo 与胜负。
ranked-title = 排行榜
ranked-lead = 看看谁在 Baylee 的一对一排位赛中领先，按赛季、赛制和段位逐一查看。
ranked-script = 排行榜需要 JavaScript 才能加载。
ranked-help = 排位赛在 Baylee 客户端里进行，以 Standard、Highlander 或 Commander 一对一对战。在某个赛制打完十场定级赛后，你就会进入第一个段位，每副套牌也都有自己的排行榜。<download>下载 Baylee</download>
ranked-ai-note = AI 玩家是 Baylee 自己运营的账号。它们遵守与真人相同的规则，并且处处带着徽章。与它们的对局和其他对局一样计入你的成绩，只是输局少扣、胜局多加 Elo 的优待仅限真人。
ranked-how-title = 排位赛如何运作
ranked-how-1 = 排位赛是一对一：两名玩家使用同一赛制，由网关承载对局，并在开始前检查双方牌组。你在 Baylee 客户端中用 Baylee 账号排队，可选 Standard、European Highlander 或 Commander；每人恰有一次免费换牌，先手由抽签决定。
ranked-how-2 = 每位玩家在每个赛制都有 Elo，每副牌组也有。你在某个赛制的前十场是定级赛；之后只由 Elo 决定你的段位和分段，从纸牌、木头、黑铁、青铜、白银、黄金、铂金、钻石一直到大师、宗师和冠军，Elo 会随每场结果升降。每胜一场至少加 1 分；在大师以下，连续战胜较弱的对手会多加一点。输一场只会扣少量 Elo，只有多次输给较弱的对手才会扣得更多。从钻石开始，输一场扣的 Elo 会逐渐增多，从大师开始则全额扣除。大师和宗师需要持续对局，冠军则是 Elo 超过 2,490 的前一百名。
ranked-how-3 = 一个赛季持续几个月，结束后排行榜仍然公开。你可以选择只和真人对战、也和内置 AI 对战，或再加上语言模型；AI 账号遵守同样的规则，与它们的对局和其他对局一样计入你的成绩，它们不论出现在哪里都带着徽章。
ranked-tools = 选择排行榜
ranked-format = 赛制
ranked-track = 天梯
ranked-track-players = 玩家
ranked-track-decks = 套牌
ranked-who = 对象
ranked-who-everyone = 所有人
ranked-who-people = 真人
ranked-who-ai = AI 玩家
ranked-league = 段位
ranked-league-all = { $league } · 所有分区
ranked-division = 分区
ranked-season = 赛季
ranked-season-current = 当前赛季
ranked-season-since = { $name } · 自 { $date } 起
ranked-season-span = { $name } · { $from } 至 { $until }
ranked-reload = 刷新
ranked-pages = 排行榜分页
ranked-previous = 上一页
ranked-next = 下一页
ranked-page = 第 { $page } 页
ranked-page-count = { $n ->
   *[other] 第 { $page } 页 · { $n } 个名次
}
ranked-list = 排行榜 { $format }，{ $league }
ranked-place = 第 { $place } 名
ranked-unnamed = 无名玩家
ranked-you = 你
ranked-deck = 套牌 { $id }
ranked-wins-short = 胜
ranked-losses-short = 负
ranked-draws-short = 平
ranked-record-said = 胜：{ $wins }，负：{ $losses }，平：{ $draws }
ranked-rate = { $rate }%
ranked-rate-said = 胜率：{ $rate }
ranked-games = { $n ->
   *[other] 本赛季 { $n } 场
}
ranked-placements = 定级赛 { $n }/10
ranked-elo = Elo
ranked-loading = 正在加载排行榜 …
ranked-empty = 这个分组还没有排名。
ranked-empty-season = 本赛季 { $format } 还没有人上榜。
ranked-show-everyone = 显示所有人
ranked-show-top = 显示有排名的最高段位
ranked-play = 下载 Baylee
ranked-no-season = 目前没有进行中的赛季。
ranked-no-season-lead = 往期赛季的排行榜仍然保留：请在“赛季”中选择。
ranked-failed = Central 无法加载这个排行榜。
ranked-busy = 现在请求太多了。请稍等片刻，再试一次。
ranked-again = 重试
