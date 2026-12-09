# Guides: pages that answer what players search for (docs/proposals/frontend-rewrite.md §29).
# The game is named only as what Baylee is a fan game for; Baylee is the subject.

foot-guides = 指南
guide-questions = 常见问题
guide-more = 更多指南
guide-cta = 免费下载 Baylee
guide-cta-note = 支持 Windows、macOS 和 Linux · 免费开源 · 离线游玩无需账号

## /commander
title-commander = 在电脑上免费玩指挥官（EDH），含 AI 对手
desc-commander = 在 Windows、macOS 或 Linux 上玩指挥官：2 至 8 人牌桌，空位由内置 AI 补上，每条规则都有检查。免费、开源，也可离线。
commander-crumb = Commander
commander-eyebrow = 指挥官 · Commander / EDH
commander-title = 在电脑上玩指挥官（Commander / EDH）
commander-lead = Baylee 是一款免费的《万智牌》（Magic: The Gathering）爱好者游戏，内置指挥官赛制：2 至 8 人的牌桌，任何空位都可以交给内置 AI，规则引擎会管理指挥区、指挥官税和指挥官伤害，让牌桌上谈论的是对局，而不是规则。
commander-table-title = 2 至 8 人的指挥官牌桌
commander-table-body =
    创建牌桌并选择<b>Commander</b>模板：每位玩家从 40 点生命开始，其余由房主设定。座位数从两个到八个，可以混战，也可以组队，甚至可以是三对二这样人数不等的队伍；还可以设定每个人有几次免费调度，如果你们的牌友圈喜欢，也可以给某一个座位设置不同的起始生命。

    每位玩家在自己的座位上选择自己的套牌，AI 玩家的套牌由房主选择。<b>Mixed</b>模板让不同赛制的套牌在同一张牌桌上相遇；在 Gateway 上，房主还可以决定是否允许观战。
commander-ai-title = 内置 AI 补上每一个空位
commander-ai-body =
    今晚凑不齐一桌人？把空椅子交给内置 AI，一个人也能玩一局四人对战，离线、无需账号。每个 AI 座位都有自己的等级：从会保留每一手起手牌的<i>Novice</i>，到会针对多名对手筹划进攻，并考虑每个对手能反击什么的<i>Expert</i>。<ai>与电脑对战</ai>详细介绍了每个等级。

    在 Gateway 上，座位还可以交给用你自己的密钥接入的语言模型，所以一桌四人可以是你、一位朋友、内置 AI 和一个模型。
commander-rules-title = 指挥区、指挥官税与指挥官伤害
commander-rules-body =
    Baylee 的规则引擎遵循 Magic 的完整规则，指挥官的规则也包含在内。你的指挥官一开始在指挥区，每从那里施放一次，费用就多两点。当它将要进入你的手牌或牌库，或者刚刚进入坟场或放逐区时，游戏会询问你是否让它改为回到指挥区。引擎会统计每位指挥官对每位玩家造成的战斗伤害，同一位指挥官造成 21 点，该玩家的对局就此结束。

    在牌面写明的情况下，两位指挥官可以一同领军：Partner、Background、Friends forever 和 Doctor's companion。在每一个时刻，牌桌都会准确地向你提供你能做的事，所以没有人需要去查现在轮到谁有优先权，或者哪个触发式异能先放上堆叠。
commander-deck-title = 构筑并检查你的指挥官套牌
commander-deck-body =
    套牌构筑器会在你输入时搜索 Baylee 能玩的每一张牌，使用玩家们熟悉的搜索语法：<code>is:commander</code> 找出可以领军套牌的生物，<code>id:</code> 按标识色缩小牌池。它会实时检查指挥官套牌：连同指挥官共 100 张牌，除基本地外每张牌只有一张，并且每张牌都在指挥官的标识色之内，双面牌的背面也包括在内。尚不合法的套牌也可以保存，构筑器会指出问题所在。

    你可以粘贴从 Moxfield 导出的列表，或按常见的“1 Card Name”逐行写成的列表，也可以从牌张全部可玩的预组套牌开始。官方的指挥官禁牌表已经内置，你们的牌友圈也可以维护自己的家规禁牌表。
commander-online-title = 和朋友在线玩，或打排位
commander-online-body =
    在线牌桌位于 <gateways>Gateways</gateways> 上，这是任何人都可以运行的服务器。Baylee Sanctuary 向每位拥有免费账号的人开放，牌友圈也可以运行自己的 Gateway。好友、牌桌邀请和端到端加密的聊天都随账号提供，掉线的玩家有三分钟时间回到座位上。

    在<ranked>排位赛</ranked>中，指挥官是三种赛制之一：40 点生命的双人对决，每位玩家和每副套牌都有 Elo，还有赛季和公开排行榜。
commander-limits-title = 目前还没有的功能
commander-limits-body =
    Baylee 处于公开测试阶段，并且坦率地说明了这一点。Magic 的大多数牌都完全按照印刷的内容运作，但还不是每一张：起始页会显示<cards>最新版本认识多少张牌</cards>。Brawl、Oathbreaker 和 Planechase 尚未实现。游戏可在 Windows、macOS 和 Linux 上运行；目前还没有浏览器版或手机版，菜单只有英语和德语。
commander-q1 = Baylee 里的指挥官是免费的吗？
commander-a1 = 是的。Baylee 免费，而且会一直免费：没有付费墙，没有卡包，也没有广告。你也不需要收集牌张，套牌构筑器提供 Baylee 能玩的每一张牌。
commander-q2 = 我可以离线对着电脑玩指挥官吗？
commander-a2 = 可以。选择“Play offline”，用 Commander 模板创建牌桌，把空位交给内置 AI。你既不需要账号，也不需要网络连接。
commander-q3 = 一张指挥官牌桌可以坐几个人？
commander-a3 = 两到八个，真人和 AI 玩家可以任意搭配，混战或组队都行。
commander-q4 = 我可以使用 Moxfield 或其他网站的套牌列表吗？
commander-a4 = 可以。把列表复制为文本，用 Moxfield 的导出功能，或写成“1 Card Name”的逐行格式，然后粘贴到套牌构筑器中。Baylee 本身不会从网站获取套牌。

## /play-vs-ai
title-play-vs-ai = 与电脑对战万智牌：免费离线 AI
desc-play-vs-ai = 与六个等级的内置 AI 练习《万智牌》：离线、无需账号，对决或指挥官都行。免费，支持 Windows、macOS 和 Linux。
vsai-crumb = 对战 AI
vsai-eyebrow = 内置 AI
vsai-title = 与电脑对战《万智牌》（Magic: The Gathering）
vsai-lead = 今晚没有牌友？Baylee 的内置 AI 可以在你自己的电脑上陪你打对决和指挥官，离线、无需账号，等级由你选择：从 Novice 到 Expert 共五个公平的等级，外加会故意偷看的 Seer。
vsai-offline-title = 离线、免费、无需账号
vsai-offline-body =
    <download>下载 Baylee</download>，启动，选择“Play offline”，你就已经坐在牌桌前了。没有账号，没有网络连接，也没有任何要买的东西。套牌构筑器同样可以离线使用，并把你的套牌保存在你的电脑上；与内置 AI 的最近二十局对局会保存为回放，你可以从任何座位重新观看。

    对决是最快的开局方式；使用 Commander 模板的牌桌最多可坐八人，AI 玩家的数量不限。
vsai-levels-title = 六个等级，从 Novice 到 Seer
vsai-levels-body =
    <b>Novice</b>（新手）会保留每一手起手牌，把法术力全部用光，并一个一个地交换生物：适合用来学习游戏的对手。

    <b>Casual</b>（休闲）会按早期出牌和自己的颜色来审视起手牌，但仍会把法术力用光。

    <b>Steady</b>（稳健）会把多余的地放到牌库底，为反击咒语留好法术力，并把战斗技巧留到阻挡宣告之后再用。

    <b>Sharp</b>（敏锐）会权衡整个攻击以及所有阻挡它的方式，包括多重阻挡，并在值得时为异能产生法术力。

    <b>Expert</b>（专家）还会推演存活的对手能够反击什么，并用攻击之后剩下的生命来衡量这次攻击的价值。

    <b>Seer</b>（先知）打法和 Expert 一样，但会被告知每位对手的手牌、套牌列表，以及每个牌库的下三张牌。它是故意不公平的，在所有地方都有标注，也没有哪张牌桌会替你选择它。
vsai-fair-title = 遵守同样的规则，只看得到自己的牌
vsai-fair-body =
    除 Seer 外的每个等级，都只从自己座位的视角和自己的套牌列表出发，也就是坐在那个位子上的人会知道的信息。它使用和你相同的规则引擎，所以只能做规则允许的事，引擎检查它的每一步行动，就像检查你的一样。对局是确定性的：同一局重放一遍，结果相同。
vsai-tables-title = 满员牌桌、组队对局或连战
vsai-tables-body =
    每个空位都可以交给内置 AI，各有各的等级。你可以对阵三个 AI 玩一局四人<commander>指挥官</commander>，可以和一位 AI 队友打二对二，也可以来一场八人混战。AI 玩家的套牌由房主选择，所以你可以用必须击败的套牌来测试你的新套牌。
vsai-model-title = 牌桌上的语言模型
vsai-model-body =
    在 Gateway 上的牌桌，座位还可以交给使用你自己密钥的语言模型：Anthropic 的 Claude，任何支持 OpenAI 接口的服务，例如 DeepSeek，或者在你自己的电脑上通过 LM Studio 运行的模型。密钥保存在你操作系统的钥匙串中，每日、每月和每局的上限可以把费用控制在手里。模型把座位看作 P1 到 P8，永远看不到你的名字；有些 Gateway 也提供自己的模型，费用由其运营者承担。离线时，只有内置 AI 参与游玩。
vsai-people-title = 准备好面对真人了吗？
vsai-people-body =
    当你想要一个会独立思考的对手时，可以和朋友在 <gateways>Gateway</gateways> 上游玩，或者排队参加<ranked>排位赛</ranked>。在那里你可以选择只遇到真人、也遇到内置 AI，或者连语言模型也一起，而且每个 AI 账号在排行榜上都会标明是 AI。
vsai-q1 = 我可以免费与电脑对战《万智牌》吗？
vsai-q1-a = 可以。Baylee 是一款免费的《万智牌》爱好者游戏，它的内置 AI 可以离线、无需账号、无需购买任何东西，陪你打对决和指挥官。
vsai-q2 = AI 会作弊吗？
vsai-q2-a = 不会，除非你选择标注为不公平的 Seer。其他每个等级只看得到它的座位能看到的信息，并与你使用同一个规则引擎。
vsai-q3 = 没有网络连接也能和 AI 对战吗？
vsai-q3-a = 可以。离线游玩不需要账号，也不需要连接网络；只有在线牌桌和排位赛才需要账号。
vsai-q4 = AI 会玩指挥官吗？
vsai-q4-a = 会。2 至 8 人的指挥官牌桌上，任何一个座位都可以交给内置 AI，等级各自设定。
