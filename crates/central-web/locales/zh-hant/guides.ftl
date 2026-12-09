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

## /formats
title-formats = 魔法風雲會賽制：指揮官、標準、Highlander
desc-formats = Baylee 支援的魔法風雲會賽制：指揮官、標準、Baylee Highlander 與休閒牌桌，並可檢查先驅、近代、純普等賽制的牌組是否合法。
formats-crumb = 賽制
formats-eyebrow = 賽制
formats-title = Baylee 支援的《魔法風雲會》（Magic: The Gathering）賽制
formats-lead = 在休閒牌桌上用任何牌組開打，玩 2 至 8 人的指揮官，或是打三種排位賽制：標準、Baylee Highlander 與指揮官。入座之前，牌組建構器會依你指定的賽制檢查牌組是否合法。
formats-casual-title = 休閒牌桌：任何牌組，照你們的家規
formats-casual-body =
    牌桌從範本開始，再由主持人調整：40 點生命的<b>Commander</b>、20 點生命的<b>對決</b>，或是讓不同賽制的牌組同桌交手的<b>Mixed</b>。座位從兩個到八個，可以混戰也可以組隊；所有人或某一個座位的起始生命可設為 1 至 999，免費調度從零次到七次，每個座位還能在開局時就帶上最多 32 個永久物，用來平衡實力或當作家規。

    在休閒牌桌上，引擎執行的是遊戲本身的規則，而不是某個賽制的規則：40 張的牌組和 60 張的牌組一樣能打，什麼算合法，由牌友圈自己約定。主持人可以為牌桌選擇一份禁牌表，用官方的，或用你自己的。
formats-commander-title = 指揮官（Commander）
formats-commander-body =
    連同指揮官共 100 張牌，除基本地外每張牌只有一張，每張牌都在指揮官的標識色之內，40 點生命，牌桌最多八人。在牌面允許的情況下，兩位指揮官可以一同領軍。從指揮區到與內建 AI 同桌對戰，<commander>指揮官指南</commander>裡都有詳細介紹。
formats-standard-title = 標準：60 張牌，每張最多四張
formats-standard-body =
    標準牌組至少 60 張牌，除基本地外每張牌最多四張，備牌最多 15 張，而且所有牌都符合官方清單目前的標準合法性。它在 20 點生命的對決牌桌上進行，在排位賽中，標準是三種賽制之一。
formats-highlander-title = Baylee Highlander：100 張牌，特選的牌池
formats-highlander-body =
    Baylee Highlander 是一種獨立的單張賽制：主牌組恰好 100 張，備牌最多 15 張，除基本地外，主牌與備牌合計每張牌只有一張，牌池為特選（Vintage）的牌池，禁牌與限牌表照用，20 點生命。它不是帶積分表的歐洲或加拿大 Highlander，而是把指揮官的單張精神帶到雙人對決裡：沒有指揮官，也沒有標識色。
formats-more-title = 近代、先驅、純普等，用牌組建構器檢查
formats-more-body =
    牌組建構器可以依更多賽制的官方禁牌表檢查牌組：先驅、近代、傳統、特選、純普、Premodern、Old School、Penny Dreadful、Historic、Timeless、Gladiator、Alchemy、Duel Commander 等等。這些牌組可以用合適的範本在休閒牌桌上打，大多數是 20 點生命的對決。

    有些賽制的特殊規則目前還不會檢查，例如純普指揮官的指揮官稀有度。Brawl、Oathbreaker 與 Tiny Leaders 還沒有做成賽制，也沒有輪抽或現開。
formats-ranked-title = 排位：三種賽制、Elo 與賽季
formats-ranked-body =
    在<ranked>排位賽</ranked>中，兩個人以標準、Baylee Highlander 或指揮官對戰。Gateway 會在你排隊時與牌局開始時各檢查一次雙方的牌組，每張牌都必須完全可玩，沒有免費調度，先手由抽籤決定。每位玩家與每副牌組都有 Elo；打完十場定級賽後，由 Elo 決定聯賽與分組，賽季每個持續幾個月，並設有公開排行榜。你可以選擇是否也遇到內建 AI 或語言模型，它們的帳號會標明是 AI。
formats-q1 = 我可以在 Baylee 裡玩近代或先驅嗎？
formats-a1 = 可以，在休閒牌桌上：組好牌組，讓牌組建構器依該賽制的禁牌表檢查，然後打一局 20 點生命的對決。排位賽只有標準、Baylee Highlander 與指揮官。
formats-q2 = 什麼是 Baylee Highlander？
formats-a2 = 一種單張的雙人對決賽制：恰好 100 張牌，除基本地外每張牌只有一張，備牌最多 15 張，使用特選的牌池，20 點生命。沒有指揮官，也沒有積分表。
formats-q3 = 有輪抽或現開活動嗎？
formats-a3 = 沒有。Baylee 是為構築牌組而做的，沒有需要拆開的卡包。

## /rules
title-rules = 魔法風雲會規則引擎：每條規則都替你檢查
desc-rules = Baylee 的規則引擎遵循《魔法風雲會》完整規則：優先權、堆疊、層、觸發與戰鬥，每一步都有檢查。免費、開放原始碼。
rules-crumb = 規則引擎
rules-eyebrow = 規則引擎
rules-title = 《魔法風雲會》（Magic: The Gathering）規則引擎
rules-lead = Baylee 懂規則，所以牌桌上不必為規則爭論。在每一個時刻，它都會準確算出每位玩家能做什麼，牌桌只提供這些，其他的都不給。
rules-what-title = 引擎會追蹤什麼
rules-what-body =
    Baylee 的規則引擎以 Rust 撰寫，遵循 Magic 的完整規則：優先權與堆疊，觸發式異能及其放上堆疊的順序，取代效應，依層與時間戳記運作的持續性效應，狀態動作，以及包含先攻、連擊和每一種阻擋與傷害分配的戰鬥。費用依規則支付，召集、掘穴，以及其他永久物造成的費用增減也都包括在內。

    指揮官的規則同樣是其中一部分：指揮區、指揮官稅與指揮官傷害，詳見<commander>指揮官指南</commander>。
rules-legal-title = 只給合法的操作，所以沒人需要翻規則
rules-legal-body =
    引擎在每一步都會算出合法的選擇，牌桌顯示的正是這些：你能施放的咒語、它們可以選擇的目標、可以宣告的攻擊者與阻擋者。支付費用時有一個支付視窗，你可以先擺好要用的地，在真正橫置之前，點一下就能收回，直到你確認支付。你可以用滑鼠玩，也可以完全用鍵盤玩。
rules-fair-title = 從設計上就公平
rules-fair-body =
    線上對局時，遊戲在 Gateway 上執行，你的電腦只會收到你的座位能看到的資訊。對手的手牌與每個牌庫只以數量的形式送達，絕不會是具體的牌，所以被修改過的程式也無法偷看：那些資訊根本不在那裡。內建 AI 遵守同樣的規則；只有它的 <ai>Seer</ai> 強度會被告知更多資訊，並且被標明為不公平。
rules-replay-title = 確定性，可重播
rules-replay-body =
    牌局是確定性的：相同的操作會得到相同的牌局。所以每一局都可以保存為重播，並從任何座位以半倍到八倍的速度重新觀看，也所以在遊戲裡按 F8 送出的錯誤回報，會帶上重現當時那一刻所需的一切。
rules-cards-title = 有多少牌可以玩
rules-cards-body =
    Baylee 逐張實作 Magic 的牌，每一張都對照印刷的規則文字檢查，現在大部分都完全依照印刷內容運作。下面的數字來自最新版本。完全可玩的系列包括 Alpha、Arabian Nights、Antiquities、Legends、The Dark 與 Fallen Empires。
rules-limits-title = 目前的不足
rules-limits-body =
    並不是每一張牌都已經在牌池裡，標為部分實作的牌仍缺少某個異能或某種邊緣情況。涉及賭注、靈巧與子遊戲的牌永遠不會實作。如果有牌的表現和規則不一致，請在遊戲裡按 F8：回報會附上這局遊戲，這張牌會為所有人修復。
rules-q1 = Baylee 會執行 Magic 的所有規則嗎？
rules-a1 = 對它能玩的每一張牌，它都遵循完整規則，而且只提供規則允許的操作。尚未實作的牌不能放進會檢查合法性的牌組。
rules-q2 = 如果某張牌的表現不對會怎樣？
rules-a2 = 在遊戲裡按 F8，送出一份附上該局遊戲的回報。引擎是確定性的，所以那一刻可以被精確重播，這張牌也就能得到修復。
rules-q3 = 玩家能用修改過的客戶端作弊嗎？
rules-a3 = 偷看不行：線上時，由 Gateway 執行牌局，只向每台電腦傳送它的座位能看到的資訊，並依規則檢查每一步操作。

## /deck-builder
title-deck-builder = 免費魔法風雲會牌組建構器：合法性檢查，可離線
desc-deck-builder = 在 Baylee 裡建構《魔法風雲會》牌組：邊輸入邊搜尋每張可玩的牌，法術力曲線與統計、合法性檢查，可從 Moxfield 匯入。免費，可離線。
deck-crumb = 牌組建構器
deck-eyebrow = 牌組建構器
deck-title = 《魔法風雲會》（Magic: The Gathering）牌組建構器
deck-lead = 邊輸入邊搜尋 Baylee 能玩的每一張牌，查看曲線與顏色，依賽制檢查牌組，然後帶著它離線或線上入座，免費。
deck-search-title = 照玩家習慣的方式搜尋
deck-search-body =
    輸入幾個詞，牌池就隨著輸入縮小。搜尋框能理解玩家們在大型查牌網站上熟悉的語法：<code>t:creature</code> 依類別，<code>c:wu</code> 依顏色，<code>id:</code> 依標識色，<code>mv=3</code> 依法術力值，<code>o:</code> 依規則文字，<code>pow</code>、<code>tou</code> 與 <code>loy</code>，<code>r:</code> 依稀有度，<code>s:</code> 依系列，<code>f:modern</code> 依賽制，<code>banned:</code> 與 <code>restricted:</code>，以及 <code>is:commander</code>。可以用 <code>or</code>、括號與減號來組合與排除。

    搜尋同時比對客戶端的語言與英文；如果 Gateway 提供牌張目錄，牌張文字最多可以用 19 種語言閱讀。
deck-stats-title = 曲線、顏色與試抽手牌
deck-stats-body =
    統計會顯示法術力曲線、顏色標誌的分布、牌組中每種類別的牌數，以及地的占比。<b>Draw seven</b>（抽七張）會發出一手示範起手牌，想抽幾次都可以。
deck-legal-title = 合法，或是還缺什麼
deck-legal-body =
    每次修改之後，建構器都會告訴你牌組在它的賽制裡是否合法，如果不合法，問題在哪裡：有牌被禁、多了一張、有牌在指揮官的標識色之外、牌數不足。尚不合法的牌組隨時都可以儲存。每個賽制的官方禁牌表都已內建，你還可以為牌友圈的家規儲存自己的清單，最多 50 份；用哪一份，由牌桌的主持人選擇。
deck-import-title = 匯入與匯出
deck-import-body =
    把牌組清單當成文字貼上：Moxfield 的匯出、「1 Lightning Bolt」或「4x Counterspell」這樣的行，以及指揮官與備牌的分區標題都可以。Baylee 也能讀取自己的文字格式、JSON 與 YAML，並可匯出成這些格式。它本身不會從網站取得牌組：在那邊複製清單，貼到這裡。

    也可以從預組牌組開始：牌全部可玩的預組，會作為範本提供。
deck-offline-title = 離線、免費，就在你的電腦上
deck-offline-body =
    牌組建構器既不需要帳號，也不需要網路連線，Baylee 能玩的每一張牌都在其中：沒有需要購買或解鎖的收藏。把新牌組直接帶到與<ai>內建 AI</ai>對戰的牌桌，或是和朋友開一局。
deck-q1 = Baylee 的牌組建構器是免費的嗎？
deck-q1-a = 是的，Baylee 能玩的每一張牌都在裡面，沒有任何需要購買或解鎖的東西。
deck-q2 = 我可以匯入 Moxfield 上的牌組嗎？
deck-q2-a = 可以。在 Moxfield 上把牌組匯出成文字，貼到牌組建構器裡；「4x Card Name」這樣的行也可以。
deck-q3 = 牌組建構器會檢查指揮官牌組嗎？
deck-q3-a = 會：連同指揮官共 100 張牌，除基本地外每張牌只有一張，而且每張牌都在指揮官的標識色之內，雙面牌的背面也包括在內。

## /cards
title-cards = Baylee 支援的魔法風雲會牌與系列
desc-cards = Baylee 能玩多少張《魔法風雲會》（Magic: The Gathering）：從 Alpha 到最新系列逐一統計，含已測試、已生成、部分實作的牌，隨版本更新。
sets-crumb = 卡牌與系列
sets-eyebrow = 卡牌
sets-title = Baylee 能玩哪些魔法風雲會的牌，按系列統計
sets-lead = Baylee 逐張實作魔法風雲會的牌。這個頁面顯示每個系列在最新版本中的進度：有多少張牌能玩，哪些系列可以完整遊玩。
sets-how-title = 一張牌如何進入 Baylee
sets-how-body =
    每張牌的規則文字都以引擎自己的卡牌語言寫成，並與印刷出來的牌核對。一張牌的所有規則都能運作並經過手動測試，就算<b>已實作</b>；由 Baylee 的產生器根據規則文字寫出、每一句都有人讀過，但還沒有專屬測試的，算<b>已生成</b>。兩者都依印刷內容遊玩。<b>部分實作</b>的牌可以玩，但仍缺少某個異能或某種邊緣情況。

    涉及賭注、靈巧與子遊戲的牌永遠不會實作；除此之外的牌全部可玩，這個系列就算完整。<rules>規則引擎指南</rules>會介紹引擎如何處理這些牌。
sets-missing-title = 你需要的牌還沒有嗎？
sets-missing-body =
    大多數系列每個版本都在增加，而版本每隔幾天就會發布。如果你牌組裡的牌缺少或表現不對，請在遊戲裡按 F8，或到 <source>GitHub</source> 開 issue：回報會說明是哪張牌，下一個版本往往就有了。在<deckbuilder>牌組建構器</deckbuilder>裡，用 <code>is:playable</code> 可以找到今天能玩的牌。
sets-table-title = 所有系列
sets-table-lead = 由新到舊排列，數據為版本 { $tag } 在 { $date } 的統計。標為完整的系列，能玩所有可以實作的牌。
sets-col-set = 系列
sets-col-released = 發行
sets-col-playable = 可玩的牌
sets-col-share = 占比
sets-of = { $playable } / { $total }
sets-complete = 完整
sets-q1 = Baylee 支援多少張魔法風雲會的牌？
sets-q1-a = 大部分：本頁頂端的數字說明最新版本能玩多少張魔法風雲會的牌，表格則列出每個系列的情況。
sets-q2 = 哪些系列可以完整遊玩？
sets-q2-a = 表格中標為完整的系列。最早完整的有 Alpha、Arabian Nights、Antiquities、Legends、The Dark 和 Fallen Empires。
sets-q3 = 新牌多久更新一次？
sets-q3-a = 幾乎每個版本都有，每隔幾天一次。用戶端會自動更新，所以新牌不必手動下載就會送到。

## /linux
title-linux = Linux 玩魔法風雲會：免費原生開源
desc-linux = 在 Linux 上用 Baylee 玩《魔法風雲會》：x86-64 與 ARM64 原生用戶端，AppImage、.deb 或壓縮檔，可離線打 AI 或連線。免費開源。
linux-crumb = Linux
linux-eyebrow = Linux
linux-title = 在 Linux 上原生遊玩《魔法風雲會》（Magic: The Gathering）
linux-lead = Baylee 是一款免費的開放原始碼《魔法風雲會》（Magic: The Gathering）同好遊戲，可在 Linux 上原生執行：不需要 Wine、Java，也不用開瀏覽器分頁。支援最多八人的指揮官與對戰，內建 AI 可離線使用，還能在自己的伺服器上架設自己的 Gateway。
linux-native-title = 同樣為 Linux 打造的原生用戶端
linux-native-body =
    Baylee 以 Rust 和 Bevy 引擎撰寫，3D 牌桌透過 Vulkan 繪製。Linux 版本在 Ubuntu 22.04 上為 x86-64 和 ARM64 建置，可在任何 glibc 2.35 或更新版本的發行版上執行，X11 與 Wayland 皆可。Linux 不是事後補上的：同一個版本會在同一天推出 Linux、Windows 和 macOS 三個平台的用戶端。
linux-install-title = 安裝：AppImage、.deb 或壓縮檔
linux-install-body =
    <download>下載頁面</download>提供三種方式。<b>AppImage</b> 只需要 <code>chmod +x</code> 再按兩下。<b>Debian 套件</b>用 <code>sudo apt install ./baylee_*.deb</code> 安裝，所需的其他相依項目會一併裝好。<b>壓縮檔</b>完全不用安裝：解壓縮後啟動 <code>baylee</code> 即可。

    除了 Vulkan 驅動程式，遊戲只用桌面系統常見的函式庫：ALSA、udev、xkbcommon 和 Wayland 用戶端函式庫。每個檔案旁都有 <code>.sha256</code> 檢查碼，已安裝的用戶端會從簽章壓縮檔自動更新，並在取代任何內容之前先檢查簽章。
linux-play-title = 其他系統有的，這裡都有
linux-play-body =
    在 Linux 上，Baylee 與其他平台是同一款遊戲：<deckbuilder>牌組建構器</deckbuilder>、不需帳號即可離線與<ai>內建 AI</ai>對戰、二至八人的<commander>指揮官</commander>、與朋友一起的線上牌桌和端對端加密聊天，以及<ranked>排位賽</ranked>。Linux、Windows 和 macOS 的玩家坐在同一張牌桌上。
linux-server-title = 在自己的伺服器上架設自己的 Gateway
linux-server-body =
    線上牌桌在 Gateway 上，而 Gateway 是一個 Linux 伺服器程式：包含 PostgreSQL、一個代理程式和引擎伺服器，全部由 Baylee 的開放原始碼建置。<host>自己架設</host>只需幾行指令，你的牌友就能在自己的伺服器上遊玩，經核准後會列入 Baylee 的目錄，也可以只供自己使用。
linux-q1 = Baylee 能在 Linux 上執行嗎？
linux-q1-a = 可以，原生支援 x86-64 和 ARM64，提供 AppImage、Debian 套件和壓縮檔。需要 glibc 2.35 或更新版本以及 Vulkan 驅動程式。
linux-q2 = 需要 Wine、Java 或 Steam 嗎？
linux-q2-a = 不需要。Baylee 是原生 Linux 程式，只需要桌面系統自帶的函式庫和 Vulkan 驅動程式。
linux-q3 = 能在哪些發行版上執行？
linux-q3-a = 任何 glibc 2.35 或更新版本的發行版，也就是 Ubuntu 22.04 及更新版本與同時期的發行版，X11 與 Wayland 皆可。

## /compare (every fact about the other projects from their own pages, read on 9 December 2026)
title-compare = Forge/XMage/Cockatrice/Baylee 比較
desc-compare = 四款可免費玩魔法風雲會的電腦用戶端，依據各專案自己的頁面比較：規則引擎、AI、線上對戰、指揮官、平台、授權。
compare-crumb = 比較
compare-eyebrow = 免費用戶端比較
compare-title = Forge、XMage、Cockatrice 與 Baylee 比較
compare-lead = 四款免費開源程式，都能在電腦上玩《魔法風雲會》（Magic: The Gathering），各有所長。以下把它們各自頁面上的說法並列出來，內容為 2026 年 12 月 9 日所讀到的版本。
compare-short-title = 簡而言之
compare-short-body =
    <b>Forge</b> 是單機遊玩的首選：卡牌最多，還有對戰 AI 的輪抽、現開、任務和冒險模式。<b>XMage</b> 在伺服器上執行規則，有公開伺服器、輪抽、錦標賽和評分。<b>Cockatrice</b> 是虛擬牌桌：和在真實牌桌上一樣，由你們自己移動牌、自己遵守規則。<b>Baylee</b> 是最年輕的一個：3D 牌桌上的規則引擎，最多八人的指揮官對局，空位由內建 AI 補上，附端對端加密聊天的帳號，採用 Elo 的排位賽，以及不需要 Java 的原生程式。
compare-forge-title = Forge
compare-forge-body =
    Forge 自稱是魔法風雲會的非官方規則引擎，最擅長的是對戰 AI：包括現開、輪抽、指揮官和 cube，還有任務模式，以及帶地圖探索的冒險模式。其 Wiki 統計的不同卡牌超過 3.2 萬張。它可在 Windows、macOS 和 Linux 上執行，需要 Java 17 或更新版本，也支援 Android；iOS 版本尚在早期階段。

    線上對戰時，由一位玩家的 Forge 主持遊戲，最多另有七人連線進來；專案自己稱網路對戰仍在開發中。Forge 採用 GNU GPL 3.0，最新版本是 2026 年 11 月 11 日發布的 2.0.16。
compare-xmage-title = XMage
compare-xmage-body =
    XMage 自稱是完整執行規則的引擎，可在線上或在自己的伺服器上與真人或電腦對戰魔法風雲會。規則和所有隱藏的牌都由伺服器掌管，專案稱有約 9,000 個單元測試。它有公開伺服器、最多十人的對局、輪抽、最多十六人的錦標賽和 Glicko 評分，統計的不同卡牌超過 3.2 萬張。

    要對戰它的 AI，需要在自己的電腦上啟動它的伺服器。XMage 可在 Windows、Linux 和 macOS 上執行，需要 Java 8 或更新版本，採用 MIT 授權，最新版本是 2026 年 11 月 17 日發布的 1.4.63V2。
compare-cockatrice-title = Cockatrice
compare-cockatrice-body =
    Cockatrice 自稱是透過網路玩卡牌遊戲的虛擬牌桌。它的頁面沒有介紹自動規則，也沒有電腦對手：和在真實牌桌上一樣，由玩家自己移動牌、自己遵守規則，因此也能玩其他卡牌遊戲。它的伺服器 Servatrice 執行著由各自管理員維護的公開伺服器，其 Oracle 工具負責產生卡牌資料庫。

    Cockatrice 以 C++ 和 Qt 撰寫，可在 Windows、macOS 和 Linux 上執行，也提供 Flatpak，有名為 Webatrice 的網頁用戶端，採用 GNU GPL 2.0，最新穩定版本是 2026 年 10 月 31 日發布的 3.1.2。
compare-baylee-title = Baylee
compare-baylee-body =
    Baylee 是《魔法風雲會》（Magic: The Gathering）的同好遊戲，規則引擎遵循完整規則，在 3D 牌桌上只提供合法的操作。線上對戰時，由 Gateway 執行遊戲，只把各座位有權看到的資訊傳給各自的電腦。內建 AI 有五個公平等級和一個不公平等級，可離線使用，不需要帳號；<commander>指揮官</commander>牌桌可坐二至八人。

    帳號帶來好友、端對端加密聊天，以及有 Elo 和賽季的<ranked>排位賽</ranked>。Baylee 以 Rust 撰寫，可在 Windows、macOS 和 Linux 上原生執行，支援 x64 和 ARM64，不需要 Java。它採用 GNU AGPL 3.0，每隔幾天就發布一個版本。

    目前還沒有的：輪抽和現開、手機或瀏覽器版本、英語和德語以外的選單語言，以及<cards>所有的牌</cards>：魔法風雲會的大部分牌都能玩，但比 Forge 或 XMage 少。
compare-choose-title = 哪一個適合你
compare-choose-body =
    想用所有的牌、並且現在就對戰 AI 輪抽：選 Forge。想要有輪抽、錦標賽和評分的公開伺服器：選 XMage。想要一張由你們自己遵守規則的牌桌，玩魔法風雲會或其他卡牌遊戲：選 Cockatrice。想和朋友以及 AI 在 3D 牌桌上玩指揮官、打排位單挑、用加密聊天，而且除了遊戲本身不想安裝任何東西：選 Baylee。

    四個都是免費開源的，完全可以多試幾個。
compare-sources-title = 來源
compare-sources-body =
    關於 Forge、XMage 和 Cockatrice 的每一項說法，都來自它們自己的儲存庫、Wiki 和網站，讀取日期為 2026 年 12 月 9 日：<forge>GitHub 上的 Forge</forge>、<xmage>GitHub 上的 XMage</xmage>、<cockatrice>GitHub 上的 Cockatrice</cockatrice>。專案會不斷變化；如果這裡有過時之處，請透過<contact>聯絡頁面</contact>告訴我們。
compare-table-title = 並列比較
compare-row-rules = 由程式執行規則
compare-row-ai = 電腦對手
compare-row-online = 線上對戰
compare-row-commander = 指揮官
compare-row-draft = 輪抽和現開
compare-row-platforms = 系統
compare-row-runtime = 需要
compare-row-licence = 授權
compare-yes = 有
compare-no = 無
compare-unsaid = 未說明
compare-tabletop = 無，是虛擬牌桌
compare-ai-offline = 有，可離線
compare-online-baylee = Gateway，公開或自架
compare-online-forge = 由玩家主持（開發中）
compare-servers = 公開伺服器或自架伺服器
compare-commander-baylee = 有，2 至 8 人
compare-platforms-cockatrice = Windows、macOS、Linux、網頁用戶端
compare-native = 不需要其他
compare-q1 = 哪款免費的魔法風雲會用戶端卡牌最多？
compare-a1 = Forge 和 XMage：兩者在各自頁面上都統計有超過 3.2 萬張不同的卡牌。Baylee 能玩魔法風雲會的大部分牌，並且每次發布都會增加更多。
compare-q2 = 哪款免費的魔法風雲會用戶端會執行規則？
compare-a2 = Forge、XMage 和 Baylee 都會，各有自己的規則引擎。Cockatrice 是虛擬牌桌，規則由玩家自己遵守。
compare-q3 = Baylee 和 Forge 或 XMage 有關係嗎？
compare-a3 = 沒有。Baylee 是擁有自己規則引擎的獨立專案，以 Rust 撰寫，不是 Forge 或 XMage 的分支。

## /standard
title-standard = 免費在電腦上玩標準賽制，排位與 AI 對戰
desc-standard = 在 Baylee 玩《魔法風雲會》標準賽制：60 張牌組依目前禁牌表檢查，可與真人或 AI 對決，Elo 排位賽。免費。
standard-crumb = 標準
standard-eyebrow = 標準 · Standard
standard-title = 在電腦上玩標準賽制
standard-lead = 標準是使用最新系列牌張的賽制，在 Baylee 裡它是一對一的對決：用目前的系列組好牌組，依官方清單檢查，離線與內建 AI 練習，再到排位賽裡和真人一較高下。
standard-deck-title = Baylee 裡的標準牌組
standard-deck-body =
    至少 60 張牌，除基本地外每種牌最多四張，備牌最多 15 張，每張牌都要符合官方清單今天對標準的規定。牌組建構器在每次更動後都會檢查，並指出問題所在，例如已經輪替出去的牌或第五張同名牌；<code>f:standard</code> 會把搜尋限定在你可以使用的牌上。Baylee 依據牌張公開的合法性判斷哪些牌合法，所以禁牌或輪替不需要發布新版本就會反映到建構器裡。
standard-practise-title = 與內建 AI 練習
standard-practise-body =
    20 點生命的對決是 Baylee 裡最快開始的牌桌：選擇「Play offline」，把對面的座位交給內建 AI 並選好它的等級。讓它拿上你的新牌組必須擊敗的那副牌，想打幾次這個對局都行，不需要帳號，也不需要網路。每一局與內建 AI 的對局都會存成重播，所以你可以從任一座位回看出問題的那個回合。<ai>與電腦對戰</ai>介紹了各個等級。
standard-ranked-title = 標準排位賽
standard-ranked-body =
    在<ranked>排位賽</ranked>中，標準是擁有各自天梯的三種賽制之一。兩個人對戰，Gateway 會在你排隊時與牌局開始時各檢查一次雙方的牌組，沒有免費調度，先手由抽籤決定。每位玩家與每副牌組都有 Elo；打完十場定級賽後，由它決定從紙牌到冠軍的聯賽，你達到的每個分組都會帶來一個卡套和一張遊戲墊，永遠屬於你。
standard-online-title = 和朋友一起
standard-online-body =
    在 <gateways>Gateway</gateways> 上的休閒牌桌裡，標準對決怎麼玩由你們決定：一局定勝負或打幾局都行，起始生命自己定，主持人允許的話還可以有觀戰者。組隊對局也能用別的牌組來打，一張牌桌最多容納八位玩家。
standard-q1 = 我可以免費玩標準賽制嗎？
standard-q1-a = 可以。Baylee 是免費的，它能玩的每張牌都在牌組建構器裡，沒有需要購買或解鎖的東西。
standard-q2 = Baylee 知道哪些牌在標準裡合法嗎？
standard-q2-a = 知道。牌組建構器會依官方的標準清單檢查每副牌組，並指出不合法的牌。
standard-q3 = 我可以玩標準排位賽嗎？
standard-q3-a = 可以，只需要一個免費的 Baylee 帳號：一對一對決，你和你的牌組各有 Elo，設有賽季與公開排行榜。

## /highlander
title-highlander = Baylee Highlander：100 張單張對決
desc-highlander = 為《魔法風雲會》設計的 100 張單張對決賽制：特選（Vintage）牌池，20 點生命，可排位或對戰 AI。在 Baylee 裡免費。
highlander-crumb = Highlander
highlander-eyebrow = Baylee Highlander
highlander-title = Baylee Highlander：100 張牌，每張只有一張
highlander-lead = Baylee Highlander 把指揮官玩家喜愛的單張牌組帶進了對決：100 張牌，每張只有一張，使用特選（Vintage）的全部牌池，沒有指揮官。每一局都不一樣，每張牌都有機會登場。
highlander-rules-title = 賽制規則
highlander-rules-body =
    主牌組恰好 100 張，備牌最多 15 張，主牌與備牌合計除基本地外每張牌只能有一張。每張牌都必須在特選（Vintage）中合法，並遵守特選的禁牌與限牌，雙方都從 20 點生命開始。沒有指揮官，因此也沒有標識色：牌組可以使用任何你能支付法術力的顏色。
highlander-not-title = 不是歐洲或加拿大的 Highlander
highlander-not-body =
    牌店裡常玩的 Highlander 賽制往往用積分表來限制最強的牌。Baylee Highlander 沒有積分：特選允許的，這裡就允許。它是為 Baylee 的排位對決打造的獨立賽制，取這個名字是為了不和其他賽制混淆。
highlander-ranked-title = Highlander 排位賽
highlander-ranked-body =
    在<ranked>排位賽</ranked>中，Baylee Highlander 與標準和指揮官並列，有各自面向玩家與牌組的天梯。Gateway 會在你排隊時與牌局開始時各檢查一次雙方的牌組；打完十場定級賽後，你的 Elo 決定你的聯賽，賽季排行榜是公開的。
highlander-build-title = 建構並測試
highlander-build-body =
    牌組建構器會即時檢查 Highlander 牌組：100 張牌，每張只有一張，每張都在特選（Vintage）中合法。可以貼上來自 Moxfield 的清單或依「1 Card Name」逐行寫成的清單，離線時有內建 AI 可以依你選的等級來測試牌組。<deckbuilder>牌組建構器指南</deckbuilder>介紹了搜尋語法。
highlander-q1 = 什麼是 Baylee Highlander？
highlander-q1-a = 一種單張的對決賽制：恰好 100 張牌，除基本地外每張牌只有一張，備牌最多 15 張，使用特選（Vintage）的牌池，20 點生命。
highlander-q2 = 它和加拿大 Highlander 一樣嗎？
highlander-q2-a = 不一樣。它沒有積分表；特選中合法的每張牌都允許使用，並遵守特選的限制。
highlander-q3 = 我可以和電腦打 Highlander 嗎？
highlander-q3-a = 可以，離線也不需要帳號，內建 AI 的任何等級都行。

## /modes
title-modes = 每日與每週挑戰、高塔與降臨節日曆
desc-modes = 不只是對決：附徽章與排名的每日與每週挑戰、用指揮官牌組闖關的 roguelike 高塔，以及 24 道謎題的降臨節日曆。
modes-crumb = 挑戰與高塔
modes-eyebrow = 小遊戲
modes-title = 每日、每週、高塔與降臨節日曆
modes-lead = 對局之餘，Baylee 還有更多可玩：每天一個新的每日挑戰，每週一個每週挑戰，對所有人都一樣；高塔，是一場由指揮官對決組成的 roguelike 闖關；十二月還有一本降臨節日曆，每扇門後都是一場謎題對決。
modes-daily-title = 每日挑戰
modes-daily-body =
    每天 UTC 午夜，都有一道新題等著你：一個準備好的局面、一副給你的牌組，以及一位對所有人行動方式都相同的內建 AI 對手。每道題都有一個目標，也就是用幾分鐘的實際操作在某個回合之前獲勝，而且每道題都驗證過至少有三種不同的贏法。沒有人會公布解答。
modes-weekly-title = 每週挑戰
modes-weekly-body =
    每個星期一開始一個每週挑戰：一整場對決，牌組圍繞一個計畫建構，比每日挑戰更長也更難，到下個星期一之前對所有人都一樣。用戶端裡的倒數計時會告訴你目前這個還剩多久。
modes-rankings-title = 排名與徽章
modes-rankings-body =
    每道題有三個排名：失敗嘗試最少的首次獲勝、回合數最少的獲勝，以及最快的決策。提示能幫你，但會讓這道題退出排名；只有你願意，你的名字才會出現在榜上。徽章永遠歸你，不需要維持連續紀錄：Daily explorer（每日探索者）、Weekly adventurer（每週冒險者）、Tactician（戰術家）、First try（一次成功）和 Regular visitor（常客），每個都分 Bronze、Silver、Gold、Platinum 和 Obsidian（青銅至黑曜石）幾檔。你用免費的 Baylee 帳號在遊戲裡遊玩。
modes-tower-title = Echoes of the Tower
modes-tower-body =
    高塔是一場 roguelike 闖關。你從提供給你的五十副牌組中選出三副指揮官牌組裡的一副，每副都有自己的指揮官、39 張牌和 18 金幣，然後一場接一場地向上攀登。兩場之間你可以購物，用物品和藥水填滿六個裝備欄，三個相同的物品可以合成更強的一個；每次獲勝後，你從擊敗的那副牌組的五張牌裡挑三張，失敗後則挑一張。

    你的對手是其他玩家牌組的迴響，或是內建 AI，一次闖關在八勝或五敗後結束。除了勳章，什麼都不會帶到下一次闖關，勳章會一直保留：Duel master、Crown conqueror 和 Immaculate，每個都從 Bronze 到 Obsidian，並各有自己的排行榜。
modes-advent-title = 降臨節日曆
modes-advent-body =
    從 12 月 1 日到 24 日，每天德國時間午夜會打開一扇門，門後是一場手工設計的謎題對決，只有一到三個回合，牌桌布置得很有節慶氣氛：最初的門適合新手，接著是關鍵字與配合，最後是高手之門。每扇門有兩則提示，你可以隨意重來，之前的門會一直開到 1 月 6 日。

    你贏下的每扇門都會給你一個卡套或一張遊戲墊，永遠屬於你，可以用在任何牌組上，排位賽中也可以。你要在登入狀態下，從遊戲的 Play 頁籤打開日曆。
modes-q1 = 參加挑戰需要帳號嗎？
modes-q1-a = 需要，一個免費的 Baylee 帳號：挑戰、高塔與降臨節日曆由 Baylee Central 統計。離線對戰 AI 則不需要。
modes-q2 = 我能贏得什麼？
modes-q2-a = 挑戰的徽章、高塔的勳章，以及你贏下的每扇降臨節之門的卡套或遊戲墊。沒有獎品，也沒有要購買的東西。
modes-q3 = 在哪裡玩？
modes-q3-a = 在 Windows、macOS 或 Linux 上的 Baylee 用戶端裡；網站上不能玩。

## /technology
title-technology = 快速、現代、高效：Baylee 背後的技術
desc-technology = Baylee 以 Rust 撰寫：確定性的規則引擎、以 Bevy 打造的原生 3D 用戶端、針對 x64 與 ARM64 最佳化的建置、簽章更新。
technology-crumb = 技術
technology-eyebrow = 幕後
technology-title = 快速、現代、高效
technology-lead = Baylee 不是視窗裡的網頁，也不是 Java 程式：它是用 Rust 撰寫的原生遊戲，有自己的規則引擎和 3D 牌桌，並針對你電腦的處理器建置。
technology-engine-title = 用 Rust 撰寫的規則引擎
technology-engine-body =
    規則引擎本身就是一個獨立的程式，用 Rust 撰寫，與繪製牌桌的用戶端分開。它在每一步都算出所有合法的操作，而且是確定性的：一局遊戲就是它的起始局面加上其中所做操作的清單，因此每一局都能完全重播，可以從任一座位重新觀看，還能隨錯誤回報一起送出。

    它在大型場面容易變慢的地方被做得很快。以下是 2026 年秋天在 Apple M1 Max 上的兩項量測：重新整理 20,000 個異能的堆疊，從 129.6 微秒降到 8.65 奈秒；宣告 900 個攻擊者，速度提高到 8.5 倍。
technology-client-title = 原生 3D 用戶端
technology-client-body =
    牌桌由 Bevy 引擎在 Vulkan、Metal 或 DirectX 上繪製，是 3D 的，戰鬥連線清晰，牌張預覽即時出現。Baylee 支援的每個系統都有原生建置：Windows、macOS 和 Linux，各有 x64 與 ARM64 版本，因此搭載 Apple silicon 的 Mac 或 ARM 的 Windows 筆電不需要模擬就能執行 Baylee。x64 建置使用 x86-64-v2 指令集。
technology-pgo-title = 用遊戲自己的執行資料最佳化
technology-pgo-body =
    針對 Apple silicon、Windows x64 和 Linux x64 的建置都經過依據執行資料的最佳化編譯：編譯器會看到遊戲實際是怎麼執行的，並據此安排程式。在 Mac 上，這為一整局遊戲省下約 7 % 的處理器時間；在 Windows 上，則為牌桌繪製一幀所需的時間省下約 15 %（2026 年 11 月）。這些資料隨每個版本一起提供，所以任何人都能重新建置出相同的程式。
technology-update-title = 自行驗證的更新
technology-update-body =
    用戶端在啟動時以及每六小時檢查一次新版本，分段下載，斷線後也能繼續，只有在其 Ed25519 簽章與遊戲內建的金鑰相符時才會安裝。「Restart to update」會讓你回到之前的進度。每隔幾天就會發布一個版本。
technology-fair-title = 從設計上保證公平
technology-fair-body =
    線上對局時，由 Gateway 執行遊戲，並且只把座位有權看到的內容傳給每台電腦：其他人的手牌和牌庫只以張數形式送達。和朋友的聊天是端對端加密的，你的密碼從不離開你的裝置；<security>安全性頁面</security>一步一步地展示了這是怎麼做到的。
technology-q1 = Baylee 是用什麼撰寫的？
technology-q1-a = 用 Rust：規則引擎、以 Bevy 打造的 3D 用戶端、伺服器，以及這個網站。
technology-q2 = Baylee 能在 Apple silicon 和 ARM 上原生執行嗎？
technology-q2-a = 能。除了 x64 建置外，macOS、Windows 和 Linux 都有原生的 ARM64 建置。
technology-q3 = Baylee 是開放原始碼的嗎？
technology-q3-a = 是的，採用 GNU AGPL 3.0。遊戲和 Baylee Central 的程式碼都公開在 GitHub 上。

## /features
title-features = Baylee 的全部功能：免費的魔法風雲會同好遊戲
desc-features = Baylee 的全部功能：2 至 8 人的指揮官、標準與 Highlander，離線與線上，內建 AI，Elo 排位，牌組建構器，挑戰，加密聊天等。
features-crumb = 全部功能
features-eyebrow = 一覽無遺
features-title = Baylee 能做的一切
features-lead = Baylee 是適用於 Windows、macOS 和 Linux 的免費《魔法風雲會》同好遊戲。這裡把所有內容彙整在一處，並附上講得更詳細的指南。
features-play-title = 離線與線上遊玩
features-play-body =
    <b>離線</b>時不需要帳號也不需要網路：與內建 AI 的對決和指揮官、牌組建構器、重播。<b>線上</b>時在 Gateway 上：<b>兩到八位玩家</b>的牌桌，混戰或組隊，人數不均的隊伍也行，空座位可以由朋友、陌生人或 AI 玩家填上，主持人允許的話還可以觀戰，斷線後有三分鐘的時間回來。任何人都能架設 Gateway；Baylee Sanctuary 對每個擁有免費帳號的人開放。
features-formats-title = 牌桌上的每種賽制
features-formats-body =
    <commander>指揮官</commander>，有指揮區、指揮官稅和指揮官傷害；<standard>標準</standard>，使用目前的清單；<highlander>Baylee Highlander</highlander>，100 張牌，使用特選（Vintage）的牌池；任何牌組都能用的休閒牌桌，起始生命、免費調度和起始永久物都由你來定；牌組建構器還能檢查先驅、近代、傳統、特選、純普等賽制。<formats>賽制指南</formats>裡全都有。
features-opponents-title = 各式各樣的對手
features-opponents-body =
    六個等級的<ai>內建 AI</ai>，從新手到不公平的 Seer，離線時可以坐在任何座位上；當然還有真人；在排位賽中，AI 對手是內建 AI 和 Baylee 自己的 AI，遵守同樣的規則，並在每個排行榜上都標明是 AI。
features-assistant-title = 處理瑣事的助手
features-assistant-body = 登入後，Baylee 的助手能把一句話變成卡牌搜尋（「魔法力值三或以下、具敏捷異能的紅色生物」），填好新牌桌的表單，或讀取任何格式都讀不懂的牌組列表。Baylee Central 會檢查每個回答，並顯示給你決定保留還是復原：沒有你的確認，什麼都不會發生。你輸入的文字會傳送給外部的語言模型供應商，但不會傳送你的名字或帳號，傳送前遊戲會告訴你。
features-decks-title = 了解各種賽制的牌組建構器
features-decks-body =
    邊輸入邊搜尋每一張可玩的牌，使用玩家熟悉的語法；法術力曲線、顏色、牌張類型和範例手牌；依官方禁牌表和你自己的清單對許多賽制做即時合法性檢查；可從 Moxfield 和文字清單匯入，以四種格式匯出；還有預組牌組作為起點。<deckbuilder>牌組建構器詳情</deckbuilder>。
features-rules-title = 懂規則的規則引擎
features-rules-body =
    優先權、堆疊、層、替代效應、觸發式異能和戰鬥，一律依照完整規則，只提供合法的操作，支付視窗會在任何東西橫置之前先把地擺出來。《魔法風雲會》的大多數牌張都完全依印刷效果運作，<sets>牌張頁面</sets>展示每個系列的狀態。可以用滑鼠玩，也可以完全用鍵盤玩。
features-ranked-title = 有 Elo 與賽季的排位賽
features-ranked-body =
    標準、Baylee Highlander 和指揮官的一對一排位對決，每位玩家與每副牌組都有 Elo，十場定級賽，從紙牌到冠軍的聯賽，設有公開<ranked>排行榜</ranked>的賽季，以及你達到的每個分組對應的一個卡套和一張遊戲墊。
features-modes-title = 挑戰、高塔與降臨節日曆
features-modes-body =
    每天每週為所有人更新的每日與每週挑戰，附排名和徽章；高塔，一場由指揮官對決組成、有物品、藥水和勳章的 roguelike 闖關；十二月還有 24 場謎題對決的降臨節日曆，每扇門後都有一個卡套或一張遊戲墊。<modes>小遊戲詳情</modes>。
features-social-title = 好友與加密聊天
features-social-body =
    好友、牌桌邀請、私語、群組、牌桌和隊伍聊天（端對端加密），以及公開的大廳聊天。你的聊天紀錄會加密備份，所以換了新電腦也能接著上次繼續，聊天也可以在這個網站上打開。公開的玩家頁面會顯示你的排位名次和徽章。
features-platform-title = 快速、原生、免費
features-platform-body =
    針對 Windows、macOS 和 Linux 的 x64 與 ARM64 原生建置，用 Rust 撰寫，並用遊戲自己的執行資料最佳化；簽章更新會自動安裝；牌張文字支援多達 19 種語言；免費，依 GNU AGPL 3.0 開放原始碼，沒有廣告，沒有要購買的東西。<technology>背後的技術</technology>。
features-q1 = Baylee 免費嗎？
features-q1-a = 是的，完全免費：沒有付費牆，沒有卡包，沒有廣告，沒有需要解鎖的東西。
features-q2 = 我可以離線玩 Baylee 嗎？
features-q2-a = 可以：與內建 AI 的對決和指揮官，以及牌組建構器，不需要帳號、不需要網路就能使用。
features-q3 = 一張牌桌可以坐多少人？
features-q3-a = 兩到八人，真人和 AI 玩家可以任意混搭，混戰或組隊都行。
