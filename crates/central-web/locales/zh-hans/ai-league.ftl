# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = 段位
ai-leagues = 高段位 AI
ai-leagues-lead = 铂金及以上每个段位有多少个语言模型，以及它们思考得多深入。它们只与 Elo 相差不超过 350 的真人对局。
ai-league-present = 现有：{ $players }
ai-league-decks = 可抽取的套牌：{ $decks }
ai-league-players = AI 数量
ai-league-invalid = 每个段位有 0 到 8 个 AI。
ai-league-conflict = 没有任何更改：相关内容在此期间变了。现在显示的是当前状态。
ai-effort = 思考
ai-effort-low = 低
ai-effort-medium = 中
ai-effort-high = 高
ai-nothing-new = 这里没有变化。
ai-leagues-saved = 已保存。runner 下次连接时会读取。
ai-fill = 创建缺少的 AI
ai-fill-title = 创建 { $count } 个 AI？
ai-fill-text = 每个 AI 会得到所在段位的模型、随机抽取的套牌和一个临时名称。在它的模型提出名称并由你选定之前，它保持停用。
ai-filled = 缺少的 AI 已创建。

# The language models
ai-models = 语言模型
ai-models-lead = 高段位 AI 用来思考的模型。AI 每局都用自己的模型开始。
ai-model-change = 更改
ai-model-new = 添加模型
ai-model-key = 短名称
ai-model-key-hint = 字母、数字和连字符。之后不能更改。
ai-model-id = 模型 ID
ai-model-id-hint = 按提供商的写法填写。换新的 ID 后，它的 AI 的前 30 局重新计数。
ai-model-from = { $league }起
ai-model-lowest = 最低段位
ai-model-paths = 使用方式
ai-model-paths-hint = 订阅通过提供商自己的程序对局；API 密钥按用量计费。
ai-model-plays = AI 可以把它作为自己的模型
ai-model-plays-not = 仅作替补
ai-model-plays-now = 没有任何更改：有 AI 正在使用这个模型。请先给它换一个。
ai-model-substitute = 替补顺序
ai-model-substitute-hint = AI 自己的模型在对局中途不可用时，先叫 1 号。留空：从不。
ai-model-stands-in = 替补 { $place }
ai-model-effect = 替补只把这一局打完，并显示它的模型。如果没有替补了，由内置 AI 接着打。
ai-model-invalid = 此栏填写不正确。
ai-model-remove-title = 移除“{ $model }”？
ai-model-remove-text = 不会再有 AI 得到它，它也不再作替补。
ai-path-subscription = 订阅
ai-path-key = API 密钥
ai-path-then = { $first }，然后 { $second }

# The providers
ai-provider = 提供商
ai-ways = 提供商
ai-ways-lead = 每种方式的状态（以 runner 最近一次报告为准）以及可用范围。密钥和登录信息只留在 runner 的机器上。
ai-ways-hard = 真正的上限是你在提供商那里设置的限额。这里的数字只会阻止新对局开始。
ai-way-working = 可用
ai-way-missing = 未设置
ai-way-quota = 额度已用完
ai-way-refused = 登录被拒绝
ai-way-spent = 已达上限
ai-way-unreachable = 无法连接
ai-way-other = 故障
ai-way-until = 直到 { $time }
ai-way-games = 今天 { $games } 局
ai-way-month = 本月 { $dollars } 美元
ai-way-said = 截至 { $time }
ai-way-unknown = 还没有 runner 报告过。
ai-limit-daily = 每天的订阅对局
ai-limit-at-once = 同时进行的订阅对局
ai-limit-month = 每月美元
ai-limit-day = 每天美元
ai-limit-none = 留空：不设上限。
ai-limits-invalid = 请输入范围内的整数，或留空。

# One AI's place
ai-seat-lead = 赛季开始时这个 AI 所在的段位。赛季中它和其他人一样升降。
ai-seat-on = 在高段位对局
ai-seat-model = 模型
ai-seat-elo = 起始 Elo
ai-seat-elo-hint = 500 到 2,700，两种赛制相同。
ai-seat-invalid = 请选择模型，并输入 500 到 2,700 的 Elo。
ai-seat-title = 放入{ $league }？
ai-seat-text = 它在两种赛制中的 Elo 会变为起始值，并视为已定级。
ai-seat-leave = 移出高段位？
ai-seat-leave-text = 它保留不超过 { $most } 的 Elo、套牌和名称。
ai-seat-conflict = 没有任何更改：AI 玩家已启用或仍在对局中，或者这个模型不在这个段位对局。
ai-seat-none = 没有高段位席位
ai-seat-off-first = 只有在 AI 玩家停用时才能更改席位。
ai-seat-since = 自 { $time } 起使用这个模型。
ai-seat-taken-over = 今天由其他模型接手的对局：{ $others }，由内置 AI 接手：{ $house }。
ai-seat-left = 已离开原段位
ai-seat-left-text = 它已不在当初放入的段位。
ai-seat-unnamed = 尚未命名
ai-why-unnamed = 它仍使用临时名称。请从它的模型提出的名称中选一个，然后启用它。
ai-on-conflict = 未启用：它没有通过检查的套牌，或仍使用临时名称。
ai-invalid-league-elo = Elo 是 500 到 2,700 之间的数字。
ai-first-games = 最初对局：{ $games }/{ $most }
ai-nobody-in-reach = 范围内还没有对手

# Its name
ai-names = 名称
ai-names-lead = 模型自己提出名称，由你选定一个。
ai-names-ask = 询问名称
ai-names-asked = 它的 runner 下次连接时会询问模型。
ai-names-waiting = 已询问模型，尚未回答。
ai-names-none = 没有提出名称。
ai-name-take = 选用
ai-name-take-title = 选用名称“{ $name }”？
ai-name-take-text = 从现在起所有玩家都会看到它。Elo、历史和套牌保持不变。
ai-name-taken-now = 未选用：在此期间已有人使用这个名称。
ai-name-fine = 可用
ai-name-shape = 名称无效
ai-name-office = 像是工作人员
ai-name-provider = 包含提供商或模型名称
ai-name-insult = 冒犯性
ai-name-person = 真实人物的姓名
ai-name-taken = 已被使用
ai-name-other = 不可用

# Its decks
ai-changes-loss = 失败后可换的牌数
ai-changes-drop = 降级（小段或段位）后可换的牌数
ai-deck-reserve = 备选 { $cards } 张
ai-deck-may = 现在可换 { $cards } 张
ai-reserve = 备选牌
ai-reserve-hint = 模型可以加入的牌，每行一种并写明张数。留空：规则允许的任何牌。
ai-reserve-save = 保存备选牌

# The faults an AI noticed
ai-fault-times = 发现 { $times } 次
ai-fault-list = 发现位置
ai-fault-turn = 第 { $turn } 回合
ai-fault-match = 对局 { $id }
