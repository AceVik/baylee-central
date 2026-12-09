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

## /formats
title-formats = 万智牌赛制：指挥官、标准、Highlander
desc-formats = Baylee 支持的万智牌赛制：指挥官、标准、Baylee Highlander 和休闲牌桌，并可检查先驱、摩登、纯普等赛制的套牌是否合法。
formats-crumb = 赛制
formats-eyebrow = 赛制
formats-title = Baylee 支持的《万智牌》（Magic: The Gathering）赛制
formats-lead = 在休闲牌桌上用任何套牌开打，玩 2 至 8 人的指挥官，或者打三种排位赛制：标准、Baylee Highlander 和指挥官。入座之前，套牌构筑器会按你指定的赛制检查套牌是否合法。
formats-casual-title = 休闲牌桌：任何套牌，按你们的家规
formats-casual-body =
    牌桌从模板开始，再由房主调整：40 点生命的<b>Commander</b>，20 点生命的<b>对决</b>，或者让不同赛制的套牌同桌交手的<b>Mixed</b>。座位从两个到八个，可以混战也可以组队；所有人或某一个座位的起始生命可设为 1 至 999，免费调度从零次到七次，每个座位还可以在开局时就带上最多 32 个永久物，用来平衡实力或作为家规。

    在休闲牌桌上，引擎执行的是游戏本身的规则，而不是某个赛制的规则：40 张的套牌和 60 张的套牌一样能打，什么算合法，由牌友圈自己约定。房主可以为牌桌选择一份禁牌表，用官方的，或者用你自己的。
formats-commander-title = 指挥官（Commander）
formats-commander-body =
    连同指挥官共 100 张牌，除基本地外每张牌只有一张，每张牌都在指挥官的标识色之内，40 点生命，牌桌最多八人。在牌面允许的情况下，两位指挥官可以一同领军。从指挥区到与内置 AI 同桌对战，<commander>指挥官指南</commander>里都有详细介绍。
formats-standard-title = 标准：60 张牌，每张最多四张
formats-standard-body =
    标准套牌至少 60 张牌，除基本地外每张牌最多四张，备牌最多 15 张，并且所有牌张都符合官方清单目前的标准合法性。它在 20 点生命的对决牌桌上进行，在排位赛中，标准是三种赛制之一。
formats-highlander-title = Baylee Highlander：100 张牌，特选的牌池
formats-highlander-body =
    Baylee Highlander 是一种独立的单卡赛制：主牌组恰好 100 张，备牌最多 15 张，除基本地外，主牌与备牌合计每张牌只有一张，牌池为特选（Vintage）的牌池，禁牌和限牌表照用，20 点生命。它不是带积分表的欧洲或加拿大 Highlander，而是把指挥官的单卡精神带到双人对决里：没有指挥官，也没有标识色。
formats-more-title = 摩登、先驱、纯普等，用套牌构筑器检查
formats-more-body =
    套牌构筑器可以按更多赛制的官方禁牌表检查套牌：先驱、摩登、薪传、特选、纯普、Premodern、Old School、Penny Dreadful、Historic、Timeless、Gladiator、Alchemy、Duel Commander 等等。这些套牌可以用合适的模板在休闲牌桌上打，大多数是 20 点生命的对决。

    有些赛制的特殊规则目前还不会检查，例如纯普指挥官的指挥官稀有度。Brawl、Oathbreaker 和 Tiny Leaders 还没有做成赛制，也没有轮抽或现开。
formats-ranked-title = 排位：三种赛制、Elo 与赛季
formats-ranked-body =
    在<ranked>排位赛</ranked>中，两个人以标准、Baylee Highlander 或指挥官对战。Gateway 会在你排队时和对局开始时各检查一次双方的套牌，每张牌都必须完全可玩，没有免费调度，先手由抽签决定。每位玩家和每副套牌都有 Elo；打完十场定级赛后，由 Elo 决定联赛与分段，赛季每个持续几个月，并设有公开排行榜。你可以选择是否也遇到内置 AI 或语言模型，它们的账号会标明是 AI。
formats-q1 = 我可以在 Baylee 里玩摩登或先驱吗？
formats-a1 = 可以，在休闲牌桌上：组好套牌，让套牌构筑器按该赛制的禁牌表检查，然后打一局 20 点生命的对决。排位赛只有标准、Baylee Highlander 和指挥官。
formats-q2 = 什么是 Baylee Highlander？
formats-a2 = 一种单卡的双人对决赛制：恰好 100 张牌，除基本地外每张牌只有一张，备牌最多 15 张，使用特选的牌池，20 点生命。没有指挥官，也没有积分表。
formats-q3 = 有轮抽或现开活动吗？
formats-a3 = 没有。Baylee 面向构筑套牌，没有需要拆开的卡包。

## /rules
title-rules = 万智牌规则引擎：每条规则都替你检查
desc-rules = Baylee 的规则引擎遵循《万智牌》完整规则：优先权、堆叠、层、触发与战斗，每一步都有检查。免费、开源。
rules-crumb = 规则引擎
rules-eyebrow = 规则引擎
rules-title = 《万智牌》（Magic: The Gathering）规则引擎
rules-lead = Baylee 懂规则，所以牌桌上不必为规则争论。在每一个时刻，它都会准确算出每位玩家能做什么，牌桌只提供这些，别的都不给。
rules-what-title = 引擎会跟踪什么
rules-what-body =
    Baylee 的规则引擎用 Rust 编写，遵循 Magic 的完整规则：优先权与堆叠，触发式异能及其放上堆叠的顺序，替代性效应，按层和时间印记运作的持续性效应，状态动作，以及包含先攻、连击和每一种阻挡与伤害分配的战斗。费用按规则支付，召集、掘穴，以及其他永久物造成的费用增减也都包括在内。

    指挥官的规则同样是其中一部分：指挥区、指挥官税与指挥官伤害，详见<commander>指挥官指南</commander>。
rules-legal-title = 只给合法的操作，所以没人需要翻规则
rules-legal-body =
    引擎在每一步都会算出合法的选择，牌桌显示的正是这些：你能施放的咒语、它们可以选择的目标、可以宣告的攻击者和阻挡者。支付费用时有一个支付窗口，你可以先摆好要用的地，在真正横置之前，点一下就能收回，直到你确认支付。你可以用鼠标玩，也可以完全用键盘玩。
rules-fair-title = 从设计上就公平
rules-fair-body =
    在线对局时，游戏在 Gateway 上运行，你的电脑只会收到你的座位能看到的信息。对手的手牌和每个牌库只以数量的形式送达，绝不会是具体的牌，所以被修改过的程序也无法偷看：那些信息根本不在那里。内置 AI 遵守同样的规则；只有它的 <ai>Seer</ai> 等级会被告知更多信息，并且被标明为不公平。
rules-replay-title = 确定性，可回放
rules-replay-body =
    对局是确定性的：相同的操作会得到相同的对局。所以每一局都可以保存为回放，并从任何座位以半倍到八倍的速度重新观看，也所以在游戏里按 F8 发送的错误报告，会带上重现当时那一刻所需的一切。
rules-cards-title = 有多少牌可以玩
rules-cards-body =
    Baylee 逐张实现 Magic 的牌，每一张都对照印刷的规则文字检查，现在大部分都完全按照印刷内容运作。下面的数字来自最新版本。完全可玩的系列包括 Alpha、Arabian Nights、Antiquities、Legends、The Dark 和 Fallen Empires。
rules-limits-title = 目前的不足
rules-limits-body =
    并不是每一张牌都已经在牌池里，标为部分实现的牌仍缺少某个异能或某种边缘情况。涉及赌注、灵巧和子游戏的牌永远不会实现。如果有牌的表现和规则不一致，请在游戏里按 F8：报告会附带这局游戏，这张牌会为所有人修复。
rules-q1 = Baylee 会执行 Magic 的所有规则吗？
rules-a1 = 对它能玩的每一张牌，它都遵循完整规则，并且只提供规则允许的操作。尚未实现的牌不能放进会检查合法性的套牌。
rules-q2 = 如果某张牌的表现不对会怎样？
rules-a2 = 在游戏里按 F8，发送一份附带该局游戏的报告。引擎是确定性的，所以那一刻可以被精确重放，这张牌也就能得到修复。
rules-q3 = 玩家能用修改过的客户端作弊吗？
rules-a3 = 偷看不行：在线时，由 Gateway 运行对局，只向每台电脑发送它的座位能看到的信息，并按规则检查每一步操作。

## /deck-builder
title-deck-builder = 免费万智牌套牌构筑器：合法性检查，可离线
desc-deck-builder = 在 Baylee 里构筑《万智牌》套牌：边输入边搜索每张可玩的牌，法术力曲线与统计、合法性检查，可从 Moxfield 导入。免费，可离线。
deck-crumb = 套牌构筑器
deck-eyebrow = 套牌构筑器
deck-title = 《万智牌》（Magic: The Gathering）套牌构筑器
deck-lead = 边输入边搜索 Baylee 能玩的每一张牌，查看曲线和颜色，按赛制检查套牌，然后带着它在线下或线上入座，免费。
deck-search-title = 按玩家习惯的方式搜索
deck-search-body =
    输入几个词，牌池就随着输入缩小。搜索框能理解玩家们在大型查牌网站上熟悉的语法：<code>t:creature</code> 按类别，<code>c:wu</code> 按颜色，<code>id:</code> 按标识色，<code>mv=3</code> 按法术力值，<code>o:</code> 按规则文字，<code>pow</code>、<code>tou</code> 和 <code>loy</code>，<code>r:</code> 按稀有度，<code>s:</code> 按系列，<code>f:modern</code> 按赛制，<code>banned:</code> 和 <code>restricted:</code>，以及 <code>is:commander</code>。可以用 <code>or</code>、括号和减号来组合与排除。

    搜索同时匹配客户端的语言和英语；如果 Gateway 提供牌张目录，牌张文字最多可以用 19 种语言阅读。
deck-stats-title = 曲线、颜色和试抽手牌
deck-stats-body =
    统计会显示法术力曲线、颜色标志的分布、套牌中每种类别的牌数以及地的占比。<b>Draw seven</b>（抽七张）会发出一手示例起手牌，想抽几次都可以。
deck-legal-title = 合法，或者还缺什么
deck-legal-body =
    每次修改之后，构筑器都会告诉你套牌在它的赛制里是否合法，如果不合法，问题在哪里：有牌被禁、多了一张、有牌在指挥官的标识色之外、牌数不足。尚不合法的套牌随时都可以保存。每个赛制的官方禁牌表都已内置，你还可以为牌友圈的家规保存自己的列表，最多 50 份；用哪一份，由牌桌的房主选择。
deck-import-title = 导入与导出
deck-import-body =
    把套牌列表作为文本粘贴进来：Moxfield 的导出、“1 Lightning Bolt”或“4x Counterspell”这样的行，以及指挥官和备牌的分区标题都可以。Baylee 也能读取自己的文本格式、JSON 和 YAML，并可以导出为这些格式。它本身不会从网站获取套牌：在那边复制列表，粘贴到这里。

    也可以从预组套牌开始：牌张全部可玩的预组，会作为模板提供。
deck-offline-title = 离线、免费，就在你的电脑上
deck-offline-body =
    套牌构筑器既不需要账号，也不需要网络连接，Baylee 能玩的每一张牌都在其中：没有需要购买或解锁的收藏。把新套牌直接带到与<ai>内置 AI</ai>对战的牌桌，或者和朋友开一局。
deck-q1 = Baylee 的套牌构筑器是免费的吗？
deck-q1-a = 是的，Baylee 能玩的每一张牌都在里面，没有任何需要购买或解锁的东西。
deck-q2 = 我可以导入 Moxfield 上的套牌吗？
deck-q2-a = 可以。在 Moxfield 上把套牌导出为文本，粘贴到套牌构筑器里；“4x Card Name”这样的行也可以。
deck-q3 = 套牌构筑器会检查指挥官套牌吗？
deck-q3-a = 会：连同指挥官共 100 张牌，除基本地外每张牌只有一张，并且每张牌都在指挥官的标识色之内，双面牌的背面也包括在内。

## /cards
title-cards = Baylee 支持的万智牌与系列
desc-cards = Baylee 能玩多少张《万智牌》（Magic: The Gathering）：从 Alpha 到最新系列逐个统计，含已测试、已生成、部分实现的牌，随版本更新。
sets-crumb = 卡牌与系列
sets-eyebrow = 卡牌
sets-title = Baylee 能玩哪些万智牌，按系列统计
sets-lead = Baylee 逐张实现万智牌的牌。这个页面显示每个系列在最新版本中的进度：有多少张牌能玩，哪些系列可以完整游玩。
sets-how-title = 一张牌如何进入 Baylee
sets-how-body =
    每张牌的规则文字都用引擎自己的卡牌语言写成，并与印刷出来的牌核对。一张牌的所有规则都能运行并经过手工测试，就算<b>已实现</b>；由 Baylee 的生成器根据规则文字写出、每一句都有人读过，但还没有专门测试的，算<b>已生成</b>。两者都按印刷内容游玩。<b>部分实现</b>的牌可以玩，但仍缺少某个异能或某种边缘情况。

    涉及赌注、灵巧和子游戏的牌永远不会实现；除此之外的牌全部可玩，这个系列就算完整。<rules>规则引擎指南</rules>会介绍引擎如何处理这些牌。
sets-missing-title = 你需要的牌还没有？
sets-missing-body =
    大多数系列每个版本都在增加，而版本每隔几天就会发布。如果你套牌里的牌缺失或表现不对，请在游戏里按 F8，或到 <source>GitHub</source> 提交 issue：报告会说明是哪张牌，下一个版本往往就有了。在<deckbuilder>套牌构筑器</deckbuilder>里，用 <code>is:playable</code> 可以找到今天能玩的牌。
sets-table-title = 所有系列
sets-table-lead = 按时间从新到旧，数据为版本 { $tag } 在 { $date } 的统计。标为完整的系列，能玩所有可以实现的牌。
sets-col-set = 系列
sets-col-released = 发行
sets-col-playable = 可玩的牌
sets-col-share = 占比
sets-of = { $playable } / { $total }
sets-complete = 完整
sets-q1 = Baylee 支持多少张万智牌？
sets-q1-a = 大部分：本页顶部的数字说明最新版本能玩多少张万智牌，表格则列出每个系列的情况。
sets-q2 = 哪些系列可以完整游玩？
sets-q2-a = 表格中标为完整的系列。最早完整的有 Alpha、Arabian Nights、Antiquities、Legends、The Dark 和 Fallen Empires。
sets-q3 = 新牌多久更新一次？
sets-q3-a = 几乎每个版本都有，每隔几天一次。客户端会自动更新，所以新牌无需手动下载就会到来。

## /linux
title-linux = Linux 玩万智牌：免费原生开源
desc-linux = 在 Linux 上用 Baylee 玩《万智牌》：x86-64 与 ARM64 原生客户端，AppImage、.deb 或压缩包，可离线对战 AI，也可联机。免费开源。
linux-crumb = Linux
linux-eyebrow = Linux
linux-title = 在 Linux 上原生游玩《万智牌》（Magic: The Gathering）
linux-lead = Baylee 是一款免费的开源《万智牌》（Magic: The Gathering）爱好者游戏，可在 Linux 上原生运行：不需要 Wine、Java，也不用开浏览器标签页。支持最多八人的指挥官与对战，内置 AI 可离线使用，还可以在自己的服务器上架设自己的 Gateway。
linux-native-title = 同样为 Linux 打造的原生客户端
linux-native-body =
    Baylee 用 Rust 和 Bevy 引擎编写，3D 牌桌通过 Vulkan 绘制。Linux 版本在 Ubuntu 22.04 上为 x86-64 和 ARM64 构建，可在任何 glibc 2.35 或更高版本的发行版上运行，X11 和 Wayland 均可。Linux 不是事后补上的：同一个版本会在同一天发布 Linux、Windows 和 macOS 三个平台的客户端。
linux-install-title = 安装：AppImage、.deb 或压缩包
linux-install-body =
    <download>下载页面</download>提供三种方式。<b>AppImage</b> 只需要 <code>chmod +x</code> 再双击。<b>Debian 软件包</b>用 <code>sudo apt install ./baylee_*.deb</code> 安装，所需的其他依赖会一并装好。<b>压缩包</b>完全不用安装：解压后启动 <code>baylee</code> 即可。

    除了 Vulkan 驱动，游戏只用桌面系统常见的库：ALSA、udev、xkbcommon 和 Wayland 客户端库。每个文件旁都有 <code>.sha256</code> 校验和，已安装的客户端会从签名压缩包自动更新，并在替换任何内容之前先检查签名。
linux-play-title = 其他系统有的，这里都有
linux-play-body =
    在 Linux 上，Baylee 与其他平台是同一款游戏：<deckbuilder>套牌构筑器</deckbuilder>、无需账号即可离线与<ai>内置 AI</ai>对战、二至八人的<commander>指挥官</commander>、与朋友一起的线上牌桌和端到端加密聊天，以及<ranked>排位赛</ranked>。Linux、Windows 和 macOS 的玩家坐在同一张牌桌上。
linux-server-title = 在自己的服务器上架设自己的 Gateway
linux-server-body =
    线上牌桌在 Gateway 上，而 Gateway 是一个 Linux 服务器程序：包含 PostgreSQL、一个代理和引擎服务器，全部由 Baylee 的开源代码构建。<host>自己运行</host>只需几条命令，你的游戏小组就能在自己的服务器上游玩，获得批准后会列入 Baylee 的目录，也可以只供自己使用。
linux-q1 = Baylee 能在 Linux 上运行吗？
linux-q1-a = 可以，原生支持 x86-64 和 ARM64，提供 AppImage、Debian 软件包和压缩包。需要 glibc 2.35 或更高版本以及 Vulkan 驱动。
linux-q2 = 需要 Wine、Java 或 Steam 吗？
linux-q2-a = 不需要。Baylee 是原生 Linux 程序，只需要桌面系统自带的库和 Vulkan 驱动。
linux-q3 = 能在哪些发行版上运行？
linux-q3-a = 任何 glibc 2.35 或更高版本的发行版，也就是 Ubuntu 22.04 及更新版本和同时期的发行版，X11 和 Wayland 均可。

## /compare (every fact about the other projects from their own pages, read on 9 December 2026)
title-compare = Forge/XMage/Cockatrice/Baylee 对比
desc-compare = 四款可免费玩万智牌的电脑客户端，依据各项目自己的页面对比：规则引擎、AI、在线对战、指挥官、平台、许可证。
compare-crumb = 对比
compare-eyebrow = 免费客户端对比
compare-title = Forge、XMage、Cockatrice 与 Baylee 对比
compare-lead = 四款免费开源程序，都能在电脑上玩《万智牌》（Magic: The Gathering），各有所长。下面把它们各自页面上的说法并排列出，内容为 2026 年 12 月 9 日所读到的版本。
compare-short-title = 简而言之
compare-short-body =
    <b>Forge</b> 是单机游玩的首选：卡牌最多，还有对战 AI 的轮抽、现开、任务和冒险模式。<b>XMage</b> 在服务器上执行规则，有公共服务器、轮抽、锦标赛和评分。<b>Cockatrice</b> 是虚拟牌桌：和在真实牌桌上一样，由你们自己移动牌、自己遵守规则。<b>Baylee</b> 是最年轻的一个：3D 牌桌上的规则引擎，最多八人的指挥官对局，空位由内置 AI 补上，带端到端加密聊天的账号，使用 Elo 的排位赛，以及无需 Java 的原生程序。
compare-forge-title = Forge
compare-forge-body =
    Forge 自称是万智牌的非官方规则引擎，最擅长的是对战 AI：包括现开、轮抽、指挥官和 cube，还有任务模式，以及带地图探索的冒险模式。其 Wiki 统计的不同卡牌超过 3.2 万张。它可在 Windows、macOS 和 Linux 上运行，需要 Java 17 或更高版本，也支持 Android；iOS 版本尚处于早期阶段。

    在线对战时，由一位玩家的 Forge 主持游戏，最多另有七人连接进来；项目自己称联网对战仍在开发中。Forge 采用 GNU GPL 3.0，最新版本是 2026 年 11 月 11 日发布的 2.0.16。
compare-xmage-title = XMage
compare-xmage-body =
    XMage 自称是完整执行规则的引擎，可在线或在自己的服务器上与真人或电脑对战万智牌。规则和所有隐藏的牌都由服务器掌管，项目称有约 9,000 个单元测试。它有公共服务器、最多十人的对局、轮抽、最多十六人的锦标赛和 Glicko 评分，统计的不同卡牌超过 3.2 万张。

    要对战它的 AI，需要在自己的电脑上启动它的服务器。XMage 可在 Windows、Linux 和 macOS 上运行，需要 Java 8 或更高版本，采用 MIT 许可证，最新版本是 2026 年 11 月 17 日发布的 1.4.63V2。
compare-cockatrice-title = Cockatrice
compare-cockatrice-body =
    Cockatrice 自称是通过网络玩卡牌游戏的虚拟牌桌。它的页面没有介绍自动规则，也没有电脑对手：和在真实牌桌上一样，由玩家自己移动牌、自己遵守规则，因此也能玩其他卡牌游戏。它的服务器 Servatrice 运行着由各自管理员维护的公共服务器，其 Oracle 工具负责生成卡牌数据库。

    Cockatrice 用 C++ 和 Qt 编写，可在 Windows、macOS 和 Linux 上运行，也提供 Flatpak，有名为 Webatrice 的网页客户端，采用 GNU GPL 2.0，最新稳定版本是 2026 年 10 月 31 日发布的 3.1.2。
compare-baylee-title = Baylee
compare-baylee-body =
    Baylee 是《万智牌》（Magic: The Gathering）的爱好者游戏，规则引擎遵循完整规则，在 3D 牌桌上只提供合法的操作。在线对战时，由 Gateway 运行游戏，只把各座位有权看到的信息发给各自的电脑。内置 AI 有五个公平等级和一个不公平等级，可离线使用，无需账号；<commander>指挥官</commander>牌桌可坐二至八人。

    账号带来好友、端到端加密聊天，以及有 Elo 和赛季的<ranked>排位赛</ranked>。Baylee 用 Rust 编写，可在 Windows、macOS 和 Linux 上原生运行，支持 x64 和 ARM64，无需 Java。它采用 GNU AGPL 3.0，每隔几天就发布一个版本。

    目前还没有的：轮抽和现开、手机或浏览器版本、英语和德语以外的菜单语言，以及<cards>所有的牌</cards>：万智牌的大部分牌都能玩，但比 Forge 或 XMage 少。
compare-choose-title = 哪一个适合你
compare-choose-body =
    想用所有的牌、并且现在就对战 AI 轮抽：选 Forge。想要有轮抽、锦标赛和评分的公共服务器：选 XMage。想要一张由你们自己遵守规则的牌桌，玩万智牌或其他卡牌游戏：选 Cockatrice。想和朋友以及 AI 在 3D 牌桌上玩指挥官、打排位单挑、用加密聊天，而且除了游戏本身不想安装任何东西：选 Baylee。

    四个都是免费开源的，完全可以多试几个。
compare-sources-title = 来源
compare-sources-body =
    关于 Forge、XMage 和 Cockatrice 的每一项说法，都来自它们自己的仓库、Wiki 和网站，读取日期为 2026 年 12 月 9 日：<forge>GitHub 上的 Forge</forge>、<xmage>GitHub 上的 XMage</xmage>、<cockatrice>GitHub 上的 Cockatrice</cockatrice>。项目会不断变化；如果这里有过时之处，请通过<contact>联系页面</contact>告诉我们。
compare-table-title = 并排对比
compare-row-rules = 由程序执行规则
compare-row-ai = 电脑对手
compare-row-online = 在线对战
compare-row-commander = 指挥官
compare-row-draft = 轮抽和现开
compare-row-platforms = 系统
compare-row-runtime = 需要
compare-row-licence = 许可证
compare-yes = 有
compare-no = 无
compare-unsaid = 未说明
compare-tabletop = 无，是虚拟牌桌
compare-ai-offline = 有，可离线
compare-online-baylee = Gateway，公共或自建
compare-online-forge = 由玩家主持（开发中）
compare-servers = 公共服务器或自建服务器
compare-commander-baylee = 有，2 至 8 人
compare-platforms-cockatrice = Windows、macOS、Linux、网页客户端
compare-native = 无需其他
compare-q1 = 哪款免费的万智牌客户端卡牌最多？
compare-a1 = Forge 和 XMage：两者在各自页面上都统计有超过 3.2 万张不同的卡牌。Baylee 能玩万智牌的大部分牌，并且每次发布都会增加更多。
compare-q2 = 哪款免费的万智牌客户端会执行规则？
compare-a2 = Forge、XMage 和 Baylee 都会，各有自己的规则引擎。Cockatrice 是虚拟牌桌，规则由玩家自己遵守。
compare-q3 = Baylee 和 Forge 或 XMage 有关系吗？
compare-a3 = 没有。Baylee 是拥有自己规则引擎的独立项目，用 Rust 编写，不是 Forge 或 XMage 的分支。

## /standard
title-standard = 免费在电脑上玩标准赛制，排位与 AI 对战
desc-standard = 在 Baylee 玩《万智牌》标准赛制：60 张套牌按当前禁牌表检查，可与真人或 AI 对决，Elo 排位赛。免费。
standard-crumb = 标准
standard-eyebrow = 标准 · Standard
standard-title = 在电脑上玩标准赛制
standard-lead = 标准是使用最新系列牌张的赛制，在 Baylee 里它是一对一的对决：用当前系列组好套牌，按官方清单检查，离线与内置 AI 练习，再到排位赛里和真人一较高下。
standard-deck-title = Baylee 里的标准套牌
standard-deck-body =
    至少 60 张牌，除基本地外每种牌最多四张，备牌最多 15 张，每张牌都要符合官方清单今天对标准的规定。套牌构筑器在每次改动后都会检查，并指出问题所在，比如已经轮替出去的牌或第五张同名牌；<code>f:standard</code> 会把搜索限定在你可以使用的牌上。Baylee 根据牌张公开的合法性判断哪些牌合法，所以禁牌或轮替无需发布新版本就会反映到构筑器里。
standard-practise-title = 与内置 AI 练习
standard-practise-body =
    20 点生命的对决是 Baylee 里最快开始的牌桌：选择“Play offline”，把对面的座位交给内置 AI 并选好它的等级。让它拿上你的新套牌必须战胜的那副牌，想打多少次这个对局都行，不需要账号，也不需要网络。每一局与内置 AI 的对局都会保存为回放，所以你可以从任一座位回看出问题的那个回合。<ai>与电脑对战</ai>介绍了各个等级。
standard-ranked-title = 标准排位赛
standard-ranked-body =
    在<ranked>排位赛</ranked>中，标准是拥有各自天梯的三种赛制之一。两个人对战，Gateway 会在你排队时和对局开始时各检查一次双方的套牌，没有免费调度，先手由抽签决定。每位玩家和每副套牌都有 Elo；打完十场定级赛后，由它决定从纸牌到冠军的联赛，你达到的每个分段都会带来一个卡套和一张游戏垫，永远属于你。
standard-online-title = 和朋友一起
standard-online-body =
    在 <gateways>Gateway</gateways> 上的休闲牌桌里，标准对决怎么玩由你们决定：一局定胜负或打多少局都行，起始生命自己定，房主允许的话还可以有观战者。组队对局也可以用别的套牌来打，一张牌桌最多容纳八位玩家。
standard-q1 = 我可以免费玩标准赛制吗？
standard-q1-a = 可以。Baylee 是免费的，它能玩的每张牌都在套牌构筑器里，没有需要购买或解锁的东西。
standard-q2 = Baylee 知道哪些牌在标准里合法吗？
standard-q2-a = 知道。套牌构筑器会按官方的标准清单检查每副套牌，并指出不合法的牌。
standard-q3 = 我可以玩标准排位赛吗？
standard-q3-a = 可以，只需要一个免费的 Baylee 账号：一对一对决，你和你的套牌各有 Elo，设有赛季和公开排行榜。

## /highlander
title-highlander = Baylee Highlander：100 张单卡对决
desc-highlander = 为《万智牌》设计的 100 张单卡对决赛制：特选（Vintage）牌池，20 点生命，可排位或对战 AI。在 Baylee 里免费。
highlander-crumb = Highlander
highlander-eyebrow = Baylee Highlander
highlander-title = Baylee Highlander：100 张牌，每张只有一张
highlander-lead = Baylee Highlander 把指挥官玩家喜爱的单卡套牌带进了对决：100 张牌，每张只有一张，使用特选（Vintage）的全部牌池，没有指挥官。每一局都不一样，每张牌都有机会出场。
highlander-rules-title = 赛制规则
highlander-rules-body =
    主牌恰好 100 张，备牌最多 15 张，主牌与备牌合计除基本地外每张牌只能有一张。每张牌都必须在特选（Vintage）中合法，并遵守特选的禁牌与限牌，双方都从 20 点生命开始。没有指挥官，因此也没有标识色：套牌可以使用任何你能支付法术力的颜色。
highlander-not-title = 不是欧洲或加拿大的 Highlander
highlander-not-body =
    牌店里常玩的 Highlander 赛制往往用积分表来限制最强的牌。Baylee Highlander 没有积分：特选允许的，这里就允许。它是为 Baylee 的排位对决打造的独立赛制，取这个名字是为了不和其他赛制混淆。
highlander-ranked-title = Highlander 排位赛
highlander-ranked-body =
    在<ranked>排位赛</ranked>中，Baylee Highlander 与标准和指挥官并列，有各自面向玩家和套牌的天梯。Gateway 会在你排队时和对局开始时各检查一次双方的套牌；打完十场定级赛后，你的 Elo 决定你的联赛，赛季排行榜是公开的。
highlander-build-title = 构筑并测试
highlander-build-body =
    套牌构筑器会实时检查 Highlander 套牌：100 张牌，每张只有一张，每张都在特选（Vintage）中合法。可以粘贴来自 Moxfield 的列表或按“1 Card Name”逐行写成的列表，离线时有内置 AI 可以按你选的等级来测试套牌。<deckbuilder>套牌构筑器指南</deckbuilder>介绍了搜索语法。
highlander-q1 = 什么是 Baylee Highlander？
highlander-q1-a = 一种单卡的对决赛制：恰好 100 张牌，除基本地外每张牌只有一张，备牌最多 15 张，使用特选（Vintage）的牌池，20 点生命。
highlander-q2 = 它和加拿大 Highlander 一样吗？
highlander-q2-a = 不一样。它没有积分表；特选中合法的每张牌都允许使用，并遵守特选的限制。
highlander-q3 = 我可以和电脑打 Highlander 吗？
highlander-q3-a = 可以，离线也无需账号，内置 AI 的任何等级都行。

## /modes
title-modes = 每日与每周挑战、塔与降临节日历
desc-modes = 不止对决：带徽章和排名的每日与每周挑战，用指挥官套牌闯关的肉鸽之塔，以及 24 道谜题的降临节日历。
modes-crumb = 挑战与塔
modes-eyebrow = 小游戏
modes-title = 每日、每周、塔与降临节日历
modes-lead = 对局之余，Baylee 还有更多可玩：每天一个新的每日挑战，每周一个每周挑战，对所有人都一样；塔，是一场由指挥官对决组成的肉鸽闯关；十二月还有一本降临节日历，每扇门后都是一场谜题对决。
modes-daily-title = 每日挑战
modes-daily-body =
    每天 UTC 午夜，都有一道新题等着你：一个准备好的局面，一副给你的套牌，以及一位对所有人行动方式都相同的内置 AI 对手。每道题都有一个目标，即用几分钟的实际操作在某个回合之前获胜，而且每道题都验证过至少有三种不同的赢法。没有人会公布答案。
modes-weekly-title = 每周挑战
modes-weekly-body =
    每个星期一开始一个每周挑战：一整场对决，套牌围绕一个计划构建，比每日挑战更长也更难，到下个星期一之前对所有人都一样。客户端里的倒计时会告诉你当前这个还剩多久。
modes-rankings-title = 排名与徽章
modes-rankings-body =
    每道题有三个排名：失败尝试最少的首次获胜、回合数最少的获胜，以及最快的决策。提示能帮你，但会让这道题退出排名；只有你愿意，你的名字才会出现在榜上。徽章永远归你，不需要保持连续记录：Daily explorer（每日探索者）、Weekly adventurer（每周冒险者）、Tactician（战术家）、First try（一次成功）和 Regular visitor（常客），每个都分 Bronze、Silver、Gold、Platinum 和 Obsidian（青铜至黑曜石）几档。你用免费的 Baylee 账号在游戏里游玩。
modes-tower-title = Echoes of the Tower
modes-tower-body =
    塔是一场肉鸽闯关。你从提供给你的五十副套牌中选出三副指挥官套牌里的一副，每副都有自己的指挥官、39 张牌和 18 金币，然后一场接一场地向上攀登。两场之间你可以购物，用物品和药水填满六个装备栏，三个相同的物品可以合成更强的一个；每次获胜后，你从击败的那副套牌的五张牌里挑三张，失败后则挑一张。

    你的对手是其他玩家套牌的回响，或是内置 AI，一次闯关在八胜或五败后结束。除了勋章，什么都不会带到下一次闯关，勋章会一直保留：Duel master、Crown conqueror 和 Immaculate，每个都从 Bronze 到 Obsidian，并各有自己的排行榜。
modes-advent-title = 降临节日历
modes-advent-body =
    从 12 月 1 日到 24 日，每天德国时间午夜会打开一扇门，门后是一场手工设计的谜题对决，只有一到三个回合，牌桌布置得很有节日气氛：最初的门面向新手，接着是关键字和配合，最后是高手之门。每扇门有两条提示，你可以随意重来，之前的门会一直开到 1 月 6 日。

    你赢下的每扇门都会给你一个卡套或一张游戏垫，永远属于你，可以用在任何套牌上，排位赛中也可以。你要在登录状态下，从游戏的 Play 页签打开日历。
modes-q1 = 参加挑战需要账号吗？
modes-q1-a = 需要，一个免费的 Baylee 账号：挑战、塔和降临节日历由 Baylee Central 统计。离线对战 AI 则不需要。
modes-q2 = 我能赢得什么？
modes-q2-a = 挑战的徽章、塔的勋章，以及你赢下的每扇降临节之门的卡套或游戏垫。没有奖品，也没有要购买的东西。
modes-q3 = 在哪里玩？
modes-q3-a = 在 Windows、macOS 或 Linux 上的 Baylee 客户端里；网站上不能玩。

## /technology
title-technology = 快速、现代、高效：Baylee 背后的技术
desc-technology = Baylee 用 Rust 编写：确定性规则引擎、基于 Bevy 的原生 3D 客户端、x64 与 ARM64 优化构建、签名更新。
technology-crumb = 技术
technology-eyebrow = 幕后
technology-title = 快速、现代、高效
technology-lead = Baylee 不是窗口里的网页，也不是 Java 程序：它是用 Rust 编写的原生游戏，有自己的规则引擎和 3D 牌桌，并针对你电脑的处理器构建。
technology-engine-title = 用 Rust 编写的规则引擎
technology-engine-body =
    规则引擎本身就是一个独立的程序，用 Rust 编写，与绘制牌桌的客户端分开。它在每一步都算出所有合法的操作，并且是确定性的：一局游戏就是它的起始局面加上其中所做操作的列表，因此每一局都能完全重放，可以从任一座位重新观看，还能随错误报告一起发送。

    它在大型场面容易变慢的地方被做得很快。以下是 2026 年秋天在 Apple M1 Max 上的两项测量：刷新 20,000 个异能的堆叠，从 129.6 微秒降到 8.65 纳秒；宣告 900 个攻击者，速度提高到 8.5 倍。
technology-client-title = 原生 3D 客户端
technology-client-body =
    牌桌由 Bevy 引擎在 Vulkan、Metal 或 DirectX 上绘制，是 3D 的，战斗连线清晰，牌张预览即时出现。Baylee 支持的每个系统都有原生构建：Windows、macOS 和 Linux，各有 x64 和 ARM64 版本，因此搭载 Apple silicon 的 Mac 或 ARM 的 Windows 笔记本无需模拟就能运行 Baylee。x64 构建使用 x86-64-v2 指令集。
technology-pgo-title = 用游戏自己的运行数据优化
technology-pgo-body =
    面向 Apple silicon、Windows x64 和 Linux x64 的构建都经过基于运行数据的优化编译：编译器会看到游戏实际是怎么运行的，并据此安排程序。在 Mac 上，这为一整局游戏节省了约 7 % 的处理器时间；在 Windows 上，则为牌桌绘制一帧所需的时间节省了约 15 %（2026 年 11 月）。这些数据随每个版本一起提供，所以任何人都能重新构建出相同的程序。
technology-update-title = 自行校验的更新
technology-update-body =
    客户端在启动时以及每六小时检查一次新版本，分块下载，断线后也能继续，只有在其 Ed25519 签名与游戏内置的密钥相符时才会安装。“Restart to update”会让你回到之前的进度。每隔几天就会发布一个版本。
technology-fair-title = 从设计上保证公平
technology-fair-body =
    在线对局时，由 Gateway 运行游戏，并且只把座位有权看到的内容发给每台电脑：其他人的手牌和牌库只以张数形式送达。和朋友的聊天是端到端加密的，你的密码从不离开你的设备；<security>安全页面</security>一步一步地展示了这是怎么做到的。
technology-q1 = Baylee 是用什么编写的？
technology-q1-a = 用 Rust：规则引擎、基于 Bevy 的 3D 客户端、服务器，以及这个网站。
technology-q2 = Baylee 能在 Apple silicon 和 ARM 上原生运行吗？
technology-q2-a = 能。除 x64 构建外，macOS、Windows 和 Linux 都有原生的 ARM64 构建。
technology-q3 = Baylee 是开源的吗？
technology-q3-a = 是的，采用 GNU AGPL 3.0。游戏和 Baylee Central 的代码都在 GitHub 上公开。

## /features
title-features = Baylee 的全部功能：免费的万智牌爱好者游戏
desc-features = Baylee 的全部功能：2 至 8 人的指挥官、标准与 Highlander，离线与在线，内置 AI，Elo 排位，套牌构筑器，挑战，加密聊天等。
features-crumb = 全部功能
features-eyebrow = 一览无余
features-title = Baylee 能做的一切
features-lead = Baylee 是适用于 Windows、macOS 和 Linux 的免费《万智牌》爱好者游戏。这里把所有内容汇总在一处，并附上讲得更详细的指南。
features-play-title = 离线与在线游玩
features-play-body =
    <b>离线</b>时无需账号也无需网络：与内置 AI 的对决和指挥官、套牌构筑器、回放。<b>在线</b>时在 Gateway 上：<b>两到八位玩家</b>的牌桌，混战或组队，人数不均的队伍也行，空座位可以由朋友、陌生人或 AI 玩家填上，房主允许的话还可以观战，断线后有三分钟的时间回来。任何人都能运行 Gateway；Baylee Sanctuary 对每个拥有免费账号的人开放。
features-formats-title = 牌桌上的每种赛制
features-formats-body =
    <commander>指挥官</commander>，有指挥区、指挥官税和指挥官伤害；<standard>标准</standard>，使用当前的清单；<highlander>Baylee Highlander</highlander>，100 张牌，使用特选（Vintage）的牌池；任何套牌都能用的休闲牌桌，起始生命、免费调度和起始永久物都由你来定；套牌构筑器还能检查先驱、摩登、薪传、特选、纯普等赛制。<formats>赛制指南</formats>里全都有。
features-opponents-title = 各种各样的对手
features-opponents-body =
    六个等级的<ai>内置 AI</ai>，从新手到不公平的 Seer，离线时可以坐在任何座位上；当然还有真人；在排位赛中，AI 对手是内置 AI 和 Baylee 自己的 AI，遵守同样的规则，并在每个排行榜上都标明是 AI。
features-assistant-title = 处理琐事的助手
features-assistant-body = 登录后，Baylee 的助手能把一句话变成卡牌搜索（“法术力值三或以下、具敏捷异能的红色生物”），填好新牌桌的表单，或读取任何格式都读不懂的套牌列表。Baylee Central 会检查每个回答，并显示给你决定保留还是撤销：没有你的确认，什么都不会发生。你输入的文字会发送给外部的语言模型提供商，但不会发送你的名字或账号，发送前游戏会告诉你。
features-decks-title = 了解各种赛制的套牌构筑器
features-decks-body =
    边输入边搜索每一张可玩的牌，使用玩家熟悉的语法；法术力曲线、颜色、牌张类型和示例手牌；按官方禁牌表和你自己的清单对许多赛制做实时合法性检查；可从 Moxfield 和文本列表导入，以四种格式导出；还有预组套牌作为起点。<deckbuilder>套牌构筑器详情</deckbuilder>。
features-rules-title = 懂规则的规则引擎
features-rules-body =
    优先权、堆叠、层、替代效应、触发式异能和战斗，一律依照完整规则，只提供合法的操作，支付窗口会在任何东西横置之前先把地摆出来。《万智牌》的大多数牌张都完全按印刷效果运行，<sets>牌张页面</sets>展示每个系列的状态。可以用鼠标玩，也可以完全用键盘玩。
features-ranked-title = 有 Elo 和赛季的排位赛
features-ranked-body =
    标准、Baylee Highlander 和指挥官的一对一排位对决，每位玩家和每副套牌都有 Elo，十场定级赛，从纸牌到冠军的联赛，设有公开<ranked>排行榜</ranked>的赛季，以及你达到的每个分段对应的一个卡套和一张游戏垫。
features-modes-title = 挑战、塔与降临节日历
features-modes-body =
    每天每周为所有人更新的每日与每周挑战，带排名和徽章；塔，一场由指挥官对决组成、有物品、药水和勋章的肉鸽闯关；十二月还有 24 场谜题对决的降临节日历，每扇门后都有一个卡套或一张游戏垫。<modes>小游戏详情</modes>。
features-social-title = 好友与加密聊天
features-social-body =
    好友、牌桌邀请、私语、群组、牌桌和队伍聊天（端到端加密），以及公开的大厅聊天。你的聊天记录会加密备份，所以换了新电脑也能接着上次继续，聊天也可以在这个网站上打开。公开的玩家页面会显示你的排位名次和徽章。
features-platform-title = 快速、原生、免费
features-platform-body =
    面向 Windows、macOS 和 Linux 的 x64 与 ARM64 原生构建，用 Rust 编写，并用游戏自己的运行数据优化；签名更新会自动安装；牌张文字支持多达 19 种语言；免费，按 GNU AGPL 3.0 开源，没有广告，没有要购买的东西。<technology>背后的技术</technology>。
features-q1 = Baylee 免费吗？
features-q1-a = 是的，完全免费：没有付费墙，没有卡包，没有广告，没有需要解锁的东西。
features-q2 = 我可以离线玩 Baylee 吗？
features-q2-a = 可以：与内置 AI 的对决和指挥官，以及套牌构筑器，无需账号、无需网络就能使用。
features-q3 = 一张牌桌可以坐多少人？
features-q3-a = 两到八人，真人和 AI 玩家可以任意混搭，混战或组队都行。
