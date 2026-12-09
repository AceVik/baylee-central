# Guides: pages that answer what players search for (docs/proposals/frontend-rewrite.md §29).
# The game is named only as what Baylee is a fan game for; Baylee is the subject.

foot-guides = 指南
guide-questions = 常見問題
guide-more = 更多指南
guide-cta = 免費下載 Baylee
guide-cta-note = 支援 Windows、macOS 與 Linux · 免費開放原始碼 · 離線遊玩不需帳號

## /commander
title-commander = 在電腦上免費玩指揮官（EDH），含 AI 對手
desc-commander = 在 Windows、macOS 或 Linux 上玩指揮官：2 至 8 人牌桌，空位由內建 AI 補上，每條規則都有檢查。免費、開放原始碼，也能離線。
commander-crumb = Commander
commander-eyebrow = 指揮官 · Commander / EDH
commander-title = 在電腦上玩指揮官（Commander / EDH）
commander-lead = Baylee 是一款免費的《魔法風雲會》（Magic: The Gathering）同好遊戲，內建指揮官賽制：2 至 8 人的牌桌，任何空位都可以交給內建 AI，規則引擎會管理指揮區、指揮官稅與指揮官傷害，讓牌桌上聊的是牌局，而不是規則。
commander-table-title = 2 至 8 人的指揮官牌桌
commander-table-body =
    建立牌桌並選擇<b>Commander</b>範本：每位玩家從 40 點生命開始，其餘由主持人設定。座位數從兩個到八個，可以混戰，也可以組隊，甚至可以是三對二這種人數不等的隊伍；還能設定每個人有幾次免費調度，如果你們的牌友圈喜歡，也可以替某一個座位設定不同的起始生命。

    每位玩家在自己的座位上選擇自己的牌組，AI 玩家的牌組由主持人選擇。<b>Mixed</b>範本讓不同賽制的牌組在同一張牌桌上交手；在 Gateway 上，主持人還能決定是否允許旁觀。
commander-ai-title = 內建 AI 補上每一個空位
commander-ai-body =
    今晚湊不齊一桌人？把空椅子交給內建 AI，一個人也能玩一局四人對戰，離線、不需帳號。每個 AI 座位都有自己的強度：從會保留每一手起手牌的<i>Novice</i>，到會針對多名對手規劃進攻，並考慮每位對手能反擊什麼的<i>Expert</i>。<ai>與電腦對戰</ai>詳細介紹了每個強度。

    在 Gateway 上，座位還能交給用你自己的金鑰接入的語言模型，所以一桌四人可以是你、一位朋友、內建 AI 和一個模型。
commander-rules-title = 指揮區、指揮官稅與指揮官傷害
commander-rules-body =
    Baylee 的規則引擎遵循 Magic 的完整規則，指揮官的規則也包含在內。你的指揮官一開始在指揮區，每從那裡施放一次，費用就多兩點。當它將要進入你的手牌或牌庫，或剛剛進入墳場或放逐區時，遊戲會詢問你是否讓它改為回到指揮區。引擎會統計每位指揮官對每位玩家造成的戰鬥傷害，同一位指揮官造成 21 點，該玩家的這局就結束了。

    在牌面寫明的情況下，兩位指揮官可以一同領軍：Partner、Background、Friends forever 與 Doctor's companion。在每個時刻，牌桌都會準確地提供你能做的事，所以沒有人需要去查現在輪到誰有優先權，或哪個觸發先放上堆疊。
commander-deck-title = 組好並檢查你的指揮官牌組
commander-deck-body =
    牌組建構器會在你輸入時搜尋 Baylee 能玩的每一張牌，使用玩家們熟悉的搜尋語法：<code>is:commander</code> 找出可以領軍牌組的生物，<code>id:</code> 依標識色縮小牌池。它會即時檢查指揮官牌組：連同指揮官共 100 張牌，除基本地外每張牌只有一張，而且每張牌都在指揮官的標識色之內，雙面牌的背面也包括在內。尚不合法的牌組也可以先儲存，建構器會指出問題在哪裡。

    你可以貼上從 Moxfield 匯出的清單，或依常見的「1 Card Name」逐行寫成的清單，也可以從牌全部可玩的預組牌組開始。官方的指揮官禁牌表已經內建，你們的牌友圈也可以維護自己的家規禁牌表。
commander-online-title = 和朋友線上玩，或打排位
commander-online-body =
    線上牌桌位於 <gateways>Gateways</gateways> 上，這是任何人都能架設的伺服器。Baylee Sanctuary 開放給每位擁有免費帳號的人，牌友圈也可以架設自己的 Gateway。朋友、牌桌邀請與端對端加密的聊天都隨帳號提供，斷線的玩家有三分鐘時間回到座位上。

    在<ranked>排位賽</ranked>中，指揮官是三種賽制之一：40 點生命的雙人對決，每位玩家與每副牌組都有 Elo，還有賽季與公開排行榜。
commander-limits-title = 目前還沒有的功能
commander-limits-body =
    Baylee 處於公開測試階段，而且坦白地說明了這一點。Magic 的大多數牌都完全依照印刷內容運作，但還不是每一張：起始頁會顯示<cards>最新版本認得多少張牌</cards>。Brawl、Oathbreaker 與 Planechase 尚未實作。遊戲可在 Windows、macOS 與 Linux 上執行；目前還沒有瀏覽器版或手機版，選單只有英文與德文。
commander-q1 = Baylee 裡的指揮官是免費的嗎？
commander-a1 = 是的。Baylee 免費，而且會一直免費：沒有付費牆，沒有卡包，也沒有廣告。你也不需要收集卡牌，牌組建構器提供 Baylee 能玩的每一張牌。
commander-q2 = 我可以離線對著電腦玩指揮官嗎？
commander-a2 = 可以。選擇「Play offline」，用 Commander 範本建立牌桌，把空位交給內建 AI。你既不需要帳號，也不需要網路連線。
commander-q3 = 一張指揮官牌桌可以坐幾個人？
commander-a3 = 兩到八個，真人與 AI 玩家可以任意搭配，混戰或組隊都行。
commander-q4 = 我可以使用 Moxfield 或其他網站的牌組清單嗎？
commander-a4 = 可以。把清單複製成文字，用 Moxfield 的匯出功能，或寫成「1 Card Name」的逐行格式，然後貼到牌組建構器裡。Baylee 本身不會從網站取得牌組。

## /play-vs-ai
title-play-vs-ai = 與電腦對戰魔法風雲會：免費離線 AI
desc-play-vs-ai = 與六種強度的內建 AI 練習《魔法風雲會》：離線、不需帳號，雙人對決或指揮官都行。免費，支援 Windows、macOS 與 Linux。
vsai-crumb = 對戰 AI
vsai-eyebrow = 內建 AI
vsai-title = 與電腦對戰《魔法風雲會》（Magic: The Gathering）
vsai-lead = 今晚沒有牌友？Baylee 的內建 AI 可以在你自己的電腦上陪你打對決與指揮官，離線、不需帳號，強度由你選擇：從 Novice 到 Expert 共五種公平的強度，外加會故意偷看的 Seer。
vsai-offline-title = 離線、免費、不需帳號
vsai-offline-body =
    <download>下載 Baylee</download>，啟動，選擇「Play offline」，你就已經坐在牌桌前了。沒有帳號，沒有網路連線，也沒有任何要買的東西。牌組建構器同樣可以離線使用，並把你的牌組存在你的電腦上；與內建 AI 的最近二十局對局會保存成重播，你可以從任何座位重新觀看。

    對決是最快的開局方式；使用 Commander 範本的牌桌最多可坐八人，AI 玩家的數量不限。
vsai-levels-title = 六種強度，從 Novice 到 Seer
vsai-levels-body =
    <b>Novice</b>（新手）會保留每一手起手牌，把法術力全部用光，並一隻一隻地交換生物：適合用來學習遊戲的對手。

    <b>Casual</b>（休閒）會依早期出牌與自己的顏色來檢視起手牌，但仍會把法術力用光。

    <b>Steady</b>（穩健）會把多餘的地放到牌庫底，替反擊咒語留好法術力，並把戰鬥技巧留到宣告阻擋之後再用。

    <b>Sharp</b>（敏銳）會權衡整個攻擊以及所有阻擋它的方式，包括多重阻擋，並在值得時為異能產生法術力。

    <b>Expert</b>（專家）還會推演存活的對手能夠反擊什麼，並用攻擊之後剩下的生命來衡量這次攻擊的價值。

    <b>Seer</b>（先知）打法和 Expert 一樣，但會被告知每位對手的手牌、牌組清單，以及每個牌庫的下三張牌。它是故意不公平的，在所有地方都有標示，也沒有哪張牌桌會替你選擇它。
vsai-fair-title = 遵守同樣的規則，只看得到自己的牌
vsai-fair-body =
    除 Seer 外的每個強度，都只從自己座位的視角與自己的牌組清單出發，也就是坐在那個位子上的人會知道的資訊。它使用和你相同的規則引擎，所以只能做規則允許的事，引擎檢查它的每一步行動，就像檢查你的一樣。牌局是確定性的：同一局重播一遍，結果相同。
vsai-tables-title = 滿員牌桌、組隊對局或連戰
vsai-tables-body =
    每個空位都可以交給內建 AI，各有各的強度。你可以對上三個 AI 玩一局四人<commander>指揮官</commander>，可以和一位 AI 隊友打二對二，也可以來一場八人混戰。AI 玩家的牌組由主持人選擇，所以你可以用必須擊敗的牌組來測試你的新牌組。
vsai-model-title = 牌桌上的語言模型
vsai-model-body =
    在 Gateway 上的牌桌，座位還可以交給使用你自己金鑰的語言模型：Anthropic 的 Claude，任何支援 OpenAI 介面的服務，例如 DeepSeek，或是在你自己的電腦上透過 LM Studio 執行的模型。金鑰存放在你作業系統的鑰匙圈中，每日、每月與每局的上限可以把費用控制在手裡。模型把座位看作 P1 到 P8，永遠看不到你的名字；有些 Gateway 也提供自己的模型，費用由其營運者負擔。離線時，只有內建 AI 參與遊玩。
vsai-people-title = 準備好面對真人了嗎？
vsai-people-body =
    當你想要一位會獨立思考的對手時，可以和朋友在 <gateways>Gateway</gateways> 上遊玩，或排隊參加<ranked>排位賽</ranked>。在那裡你可以選擇只遇到真人、也遇到內建 AI，或連語言模型也一起，而且每個 AI 帳號在排行榜上都會標明是 AI。
vsai-q1 = 我可以免費與電腦對戰《魔法風雲會》嗎？
vsai-q1-a = 可以。Baylee 是一款免費的《魔法風雲會》同好遊戲，它的內建 AI 可以離線、不需帳號、不需購買任何東西，陪你打對決與指揮官。
vsai-q2 = AI 會作弊嗎？
vsai-q2-a = 不會，除非你選擇標示為不公平的 Seer。其他每個強度只看得到它的座位能看到的資訊，並與你使用同一個規則引擎。
vsai-q3 = 沒有網路連線也能和 AI 對戰嗎？
vsai-q3-a = 可以。離線遊玩不需要帳號，也不需要連線；只有線上牌桌與排位賽才需要帳號。
vsai-q4 = AI 會玩指揮官嗎？
vsai-q4-a = 會。2 至 8 人的指揮官牌桌上，任何一個座位都可以交給內建 AI，強度各自設定。
