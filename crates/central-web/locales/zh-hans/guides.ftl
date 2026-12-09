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
