//! How the client's languages say that somebody is to leave the room.
//!
//! What is missing here is a request nobody reads: the host then removes the
//! person by hand. A word that is too much could remove somebody. So a verb
//! stands here only if it means just that beside a name, and a word that ties
//! a request to something stands in `doubts`.

/// One language. Every list holds phrases with a space between them and `_`
/// for a space in them, in lower case and without apostrophes; the longest
/// phrase that fits is read.
pub(super) struct Tongue {
    /// Whether words stand apart. Where they do not, all spaces are taken out
    /// of the words first, so no phrase has one.
    pub spaced: bool,
    /// What says it and stands before the person: "kick", "raus mit".
    pub before: &'static str,
    /// What says it only with one of `out`: "throw".
    pub opens: &'static str,
    /// Where to: "out"; in Chinese the verb after "把".
    pub out: &'static str,
    /// "from" and `room` are the same: "from the table".
    pub from: &'static str,
    pub room: &'static str,
    /// What says it and stands after the person: "rauswerfen".
    pub after: &'static str,
    /// Those of the four above that are said of things too: "remove seat 3"
    /// may be about the chair.
    pub things: &'static str,
    /// Articles, and what stands with a name.
    pub the: &'static str,
    /// A person, whoever it is.
    pub who: &'static str,
    /// A seat, but no word for the chair alone, which the room may lose.
    pub seat: &'static str,
    /// What ties a person to a seat: "the player on seat 3".
    pub at: &'static str,
    /// What makes a number before it a seat's: "3号".
    pub nth: &'static str,
    /// What may stand around a request and changes nothing in it.
    pub beside: &'static str,
    /// The same, and makes a question a request: "can you".
    pub asks: &'static str,
    /// What joins two people.
    pub and: &'static str,
    /// What joins two wishes, or a wish and its reason.
    pub then: &'static str,
    /// How a next wish begins as an order.
    pub next: &'static str,
    /// What turns a sentence round, puts it off, ties it to something, tells
    /// what somebody else wants, seats the person elsewhere or is about a team.
    pub doubts: &'static str,
    /// What takes a wish back or answers no.
    pub back: &'static str,
    /// What says that somebody stays.
    pub keeps: &'static str,
}

pub(super) static TONGUES: [Tongue; 10] = [
    // English. "Nicht" and the like are here because "kick" is said in many
    // languages.
    Tongue {
        spaced: true,
        before: "kick boot eject expel evict throw_out toss_out chuck_out remove take_out \
                 get_rid_of",
        opens: "throw toss chuck take send",
        out: "out away out_of_here from_here",
        from: "from off out_of",
        room: "room table game match lobby",
        after: "",
        things: "remove take_out get_rid_of take send",
        the: "the this that our my both",
        who: "player players person people user guy",
        seat: "seat seats number",
        at: "on in at sitting_on sitting_in sitting_at",
        nth: "",
        beside: "please pls now right_now right_away immediately just simply also too again first \
                 finally instead after_all ok okay yes yeah hey well thanks thank_you i_want i_want_to \
                 i_want_you_to we_want_to i_would_like i_would_like_to id_like id_like_to lets \
                 let_us",
        asks: "can_you could_you would_you will_you",
        and: "and & plus as_well_as",
        then: "and & then and_then and_also but so because",
        next: "put give set start begin make let add fill seat swap move mix spread change open \
               invite use play call",
        doubts: "not dont never cant cannot wont isnt doesnt didnt shouldnt wouldnt if when \
                 whenever once unless until till after before while as_soon_as only except later \
                 soon tomorrow says said say asks asked told tells wants want thinks thought \
                 should shall would could may might can_i how why what \
                 put_him put_her put_them seat_him seat_her seat_them move_him move_her move_them \
                 from_team from_the_team off_the_team nicht pas pero não",
        back: "no nope nah wait stop never_mind nevermind not not_now not_yet not_really better_not \
               rather_not just_kidding kidding cancel",
        keeps: "stay stays keep keeps leave remain remains",
    },
    // German
    Tongue {
        spaced: true,
        before: "kick kicke kickt raus_mit weg_mit entferne entfern entfernt",
        opens: "wirf werf werfe werft schmeiß schmeiss schmeiße schmeisse schmeißt nimm nehmt \
                schick schicke schickt",
        out: "raus hinaus heraus weg",
        from: "aus vom von",
        room: "raum zimmer tisch spiel partie runde lobby",
        after: "raus soll_raus sollen_raus rauswerfen rausschmeißen rausschmeissen rauskicken \
                rausnehmen hinauswerfen kicken entfernen",
        things: "raus_mit weg_mit entferne entfern entfernt nimm nehmt schick schicke schickt \
                 raus soll_raus sollen_raus rausnehmen entfernen",
        the: "den die das der dem diesen diese dieser diesem unserem unserer meinem meiner beide",
        who: "spieler spielern spielerin mitspieler mitspielerin person",
        seat: "platz plätze plätzen sitz sitzplatz sitzplätze nummer",
        at: "auf an",
        nth: "",
        beside: "bitte mal jetzt nun sofort gleich direkt einfach auch noch doch zuerst endlich \
                 ok okay ja hey danke stattdessen lieber ich_will ich_möchte wir_wollen \
                 wir_möchten lass_uns lasst_uns",
        asks: "kannst_du könntest_du würdest_du könnt_ihr könntet_ihr können_sie könnten_sie",
        and: "und & sowie",
        then: "und & dann und_dann danach aber also weil denn",
        next: "setz setze setzt gib gebt mach mache starte start beginne fang füll fülle tausch \
               tausche verteil verteile stell stelle misch mische pack packe öffne lade nenn nenne",
        doubts: "nicht nie niemals wenn falls sobald sofern bevor ehe bis nachdem später morgen \
                 erst nur außer ausser sagt sagte meint meinte will wollte fragt fragte sollte \
                 könnte würde darf ob warum wieso setz_ihn setz_sie setze_ihn setze_sie \
                 aus_team aus_dem_team vom_team",
        back: "nein nee nö nicht warte stopp stop halt moment doch_nicht lieber_nicht nicht_jetzt \
               noch_nicht vergiss_es",
        keeps: "bleibt bleiben bleib behalte behalten lass lasst",
    },
    // Spanish
    Tongue {
        spaced: true,
        before: "echa eche echad echar expulsa expulse expulsad expulsar bota bote botar kickea \
                 kickear saca saque sacad sacar quita quite quitad quitar elimina elimine eliminar \
                 retira retire retirar fuera",
        opens: "manda mande mandar",
        out: "fuera de_aquí",
        from: "de del fuera_de fuera_del",
        room: "sala mesa partida juego lobby",
        after: "",
        things: "saca saque sacad sacar quita quite quitad quitar elimina elimine eliminar retira \
                 retire retirar fuera manda mande mandar",
        the: "a al el la los las este esta mi nuestra",
        who: "jugador jugadora jugadores persona",
        seat: "asiento asientos puesto puestos plaza plazas número números",
        at: "en de del",
        nth: "",
        beside: "por_favor porfa ahora ahora_mismo ya también simplemente primero mejor ok vale \
                 oye bueno sí gracias quiero queremos quisiera me_gustaría vamos_a \
                 inmediatamente",
        asks: "puedes podrías puede podría podéis podrían",
        and: "y e &",
        then: "y e & entonces y_luego y_después y_entonces pero porque",
        next: "pon pone ponga da dale empieza inicia comienza cambia llena añade agrega reparte \
               sienta mezcla mueve invita abre llama",
        doubts: "no nunca jamás si cuando salvo excepto hasta antes después luego mientras solo \
                 sólo tarde mañana dice dijo dicen pide pidió quiere quieren por_qué debería \
                 debo puedo ponlo ponla siéntalo siéntala del_equipo",
        back: "no espera para mejor_no ahora_no todavía_no aún_no olvídalo",
        keeps: "queda quede quedan deja dejad mantén sigue",
    },
    // French
    Tongue {
        spaced: true,
        before: "vire virer virez expulse expulser expulsez éjecte éjecter éjectez ejecte ejecter \
                 exclus exclure excluez dégage dégager dégagez degage kick kicke kicker \
                 fais_sortir faites_sortir retire retirer retirez enlève enlever enlevez enleve \
                 supprime supprimer supprimez dehors",
        opens: "mets mettez mettre jette jetez jeter",
        out: "dehors à_la_porte dici",
        from: "de du hors_de hors_du",
        room: "table salle partie salon jeu lobby",
        after: "",
        things: "dégage dégager dégagez degage retire retirer retirez enlève enlever enlevez \
                 enleve supprime supprimer supprimez dehors mets mettez mettre",
        the: "le la les ce cette ma notre",
        who: "joueur joueuse joueurs personne",
        seat: "place places siège sièges numéro numéros",
        at: "à sur de du",
        nth: "",
        beside: "sil_te_plaît sil_te_plait sil_vous_plaît sil_vous_plait stp svp maintenant \
                 tout_de_suite immédiatement aussi simplement dabord plutôt ok oui bon merci \
                 je_veux je_voudrais jaimerais on_veut",
        asks: "peux_tu tu_peux pourrais_tu tu_pourrais pouvez_vous vous_pouvez pourriez_vous \
               veux_tu",
        and: "et & ainsi_que",
        then: "et & puis et_puis alors et_ensuite mais car parce_que",
        next: "mets mettez donne donnez lance lancez commence commencez démarre remplis ajoute \
               place répartis échange mélange change invite ouvre appelle",
        doubts: "ne pas jamais rien si sil sils quand lorsque dès sauf seulement avant après \
                 ensuite demain tard dit disait veut veulent demande demandé pourquoi devrait \
                 puis_je je_peux mets_le mets_la place_le place_la léquipe",
        back: "non pas attends attendez stop pas_maintenant pas_encore plutôt_pas laisse_tomber oublie",
        keeps: "reste restent garde gardez laisse laissez",
    },
    // Italian
    Tongue {
        spaced: true,
        before: "caccia cacciare cacciate espelli espellere espellete kick kicka kickare rimuovi \
                 rimuovere rimuovete togli togliere togliete elimina eliminare eliminate fuori",
        opens: "butta buttare buttate sbatti sbattere manda mandare mandate",
        out: "fuori via da_qui",
        from: "dal dalla fuori_dal fuori_dalla",
        room: "tavolo stanza partita gioco sala lobby",
        after: "",
        things: "rimuovi rimuovere rimuovete togli togliere togliete elimina eliminare eliminate \
                 fuori manda mandare mandate",
        the: "il lo la i gli le questo questa",
        who: "giocatore giocatrice giocatori persona",
        seat: "posto posti numero numeri",
        at: "al a nel in sul",
        nth: "",
        beside: "per_favore per_piacere adesso ora subito anche semplicemente ok va_bene sì grazie \
                 invece pure voglio vorrei vogliamo",
        asks: "puoi potresti potete potreste vuoi",
        and: "e ed &",
        then: "e ed & e_poi quindi allora ma perché",
        next: "metti mettete dai date fai avvia avviate inizia comincia riempi aggiungi scambia \
               mescola dividi sposta invita apri chiama",
        doubts: "non mai se quando appena finché prima dopo poi tranne eccetto solo soltanto \
                 domani tardi dice chiede vuole vogliono posso dovrei dovrebbe mettilo mettila \
                 dalla_squadra dal_team",
        back: "no non aspetta aspettate fermo ferma lascia_stare non_ora non_ancora meglio_di_no",
        keeps: "resta restano rimane rimangono tieni lascia",
    },
    // Portuguese
    Tongue {
        spaced: true,
        before: "expulsa expulse expulsar chuta chute chutar kick kicka kicke kickar remove remova \
                 remover tira tire tirar retira retire retirar elimina elimine eliminar fora",
        opens: "bota bote botar joga jogue jogar manda mande mandar",
        out: "fora embora para_fora pra_fora daqui",
        from: "da do fora_da fora_do",
        room: "sala mesa partida jogo lobby",
        after: "",
        things: "remove remova remover tira tire tirar retira retire retirar elimina elimine \
                 eliminar fora bota bote botar manda mande mandar",
        the: "o a os as este esta minha nossa",
        who: "jogador jogadora jogadores pessoa",
        seat: "lugar lugares assento assentos número números",
        at: "no na em do da",
        nth: "",
        beside: "por_favor agora já também tambem simplesmente primeiro ok sim obrigado \
                 imediatamente quero queremos gostaria_de vamos",
        asks: "pode poderia você_pode voce_pode você_poderia podem",
        and: "e &",
        then: "e & então entao e_depois e_então mas porque pois",
        next: "coloca coloque põe ponha dá dê começa comece inicia inicie preenche adiciona troca \
               sorteia mistura move mude convida abre chama",
        doubts: "não nao nunca jamais se quando até antes depois enquanto exceto menos só somente \
                 apenas amanhã tarde diz disse pede pediu quer querem por_que posso deveria \
                 coloca_ele coloca_ela põe_ele põe_ela \
                 do_time da_equipe",
        back: "não nao espera espere melhor_não agora_não ainda_não deixa_pra_lá",
        keeps: "fica ficam fique mantém mantenha deixa deixe",
    },
    // Russian. The verb stands on either side.
    Tongue {
        spaced: true,
        before: "выгони выгоните выгнать выкинь выкиньте выкинуть кикни кикните кикнуть исключи \
                 исключите исключить выстави выставите выставить убери уберите убрать удали \
                 удалите удалить",
        opens: "",
        out: "вон прочь отсюда",
        from: "из со с из_за",
        room: "комнаты стола игры партии лобби зала",
        after: "выгони выгоните выгнать выкинь выкиньте выкинуть кикни кикните кикнуть исключи \
                исключите исключить выстави выставите выставить убери уберите убрать удали \
                удалите удалить",
        things: "выкинь выкиньте выкинуть исключи исключите исключить выстави выставите выставить \
                 убери уберите убрать удали удалите удалить",
        the: "этого эту",
        who: "игрока игроков человека",
        seat: "место месте места номер",
        at: "на",
        nth: "",
        beside: "пожалуйста сейчас теперь сразу немедленно просто тоже также ещё еще сначала лучше \
                 ок да ну спасибо давай давайте хочу хотим нужно надо",
        asks: "можешь можете ты_можешь мог_бы могли_бы",
        and: "и &",
        then: "и & и_потом и_затем а но потому_что",
        next: "поставь поставьте посади посадите дай дайте начни начните запусти запустите добавь \
               заполни поменяй перемешай раздели открой пригласи сделай назови",
        doubts: "не никогда если когда пока после потом затем позже завтра только кроме прежде \
                 говорит сказал сказала просит просил хочет хотят почему зачем должен посади_его \
                 посади_её посади_ее поставь_его из_команды",
        back: "нет стой стоп подожди погоди не_сейчас не_надо отмена",
        keeps: "останется остаётся остается остаются оставь оставьте пусть",
    },
    // Japanese
    Tongue {
        spaced: false,
        before: "",
        opens: "",
        out: "部屋から 卓から テーブルから ルームから ゲームから ここから 外に 外へ",
        from: "",
        room: "",
        after: "追い出して 追い出す 追い出そう 追放して 追放 退出させて 退室させて キックして キック \
                蹴り出して 外して 除外して 削除して",
        things: "外して 除外して 削除して",
        the: "さん くん 君 ちゃん 氏 様 の",
        who: "プレイヤー プレーヤー 人",
        seat: "席 座席",
        at: "にいる に座っている",
        nth: "番 番目 号",
        beside: "を も 今 今すぐ すぐに まず 先に 代わりに ください 下さい お願いします お願い ほしい 欲しい \
                 ね よ じゃあ では",
        asks: "くれる くれますか もらえる もらえますか いただけますか",
        and: "と や &",
        then: "そして それから でも",
        next: "",
        doubts: "ない もし たら なら れば とき 時 まで 以外 だけ あとで 後で 後に 明日 言って 言った \
                 言う べき なぜ だめ ダメ やめ チームから",
        back: "いや いいえ 待って やっぱり やめて ストップ",
        keeps: "残 そのまま",
    },
    // Korean. Its spaces are taken out because endings stand with the name.
    Tongue {
        spaced: false,
        before: "",
        opens: "",
        out: "방에서 테이블에서 게임에서 로비에서 여기서 밖으로",
        from: "",
        room: "",
        after: "내보내 내쫓아 쫓아내 강퇴 추방 퇴장시켜 킥 빼 제거해 삭제해",
        things: "빼 제거해 삭제해",
        the: "님 씨 의 그",
        who: "플레이어 사람 유저",
        seat: "자리 좌석",
        at: "에있는 에앉은",
        nth: "번 번째",
        beside: "을 를 도 좀 지금 바로 당장 제발 그냥 먼저 이제 그럼 네 대신 줘 줘요 주세요 세요 자 해 해줘 \
                 해주세요 하세요 하자 시켜 시켜줘 시켜주세요",
        asks: "줄래 줄수있어 줄수있나요 해줄래 해줄수있어 주실래요 주시겠어요",
        and: "와 과 랑 이랑 하고 &",
        then: "고 하고 시키고 그리고 그다음 하지만",
        next: "",
        doubts: "빼고 말고 말아 마세요 지마 지말 않 안돼 아직 면 때 까지 후에 다음에 나서 나중 내일 싶지 이외 \
                 라고 다고 왜 어떻게 팀에서",
        back: "아니 아니요 아니야 잠깐 잠깐만 기다려 취소",
        keeps: "남 그대로 유지",
    },
    // Chinese, both scripts
    Tongue {
        spaced: false,
        before: "踢 踢掉 踢出 踢走 赶走 趕走 赶出 趕出 请出 請出 驱逐 驅逐 移除 移出 删除 刪除",
        opens: "把 将 將",
        out: "踢 踢掉 踢出 踢出去 踢走 踢出房间 踢出房間 踢出游戏 踢出遊戲 赶走 趕走 赶出去 趕出去 \
              赶出房间 趕出房間 请走 請走 请出去 請出去 请出房间 請出房間 驱逐 驅逐 移除 移出 移出房间 \
              移出房間 删除 刪除 删掉 刪掉 出去 出房间 出房間",
        from: "",
        room: "",
        after: "",
        things: "移除 移出 移出房间 移出房間 删除 刪除 删掉 刪掉",
        the: "的 那个 那個 这个 這個",
        who: "玩家 人",
        seat: "座位 位 位子 位置",
        at: "坐在 在 上",
        nth: "号 號",
        beside: "请 請 现在 現在 立刻 立即 马上 馬上 直接 先 也 都 就 吧 好 谢谢 謝謝 给我 給我 帮我 幫我 \
                 麻烦 麻煩 我要 我想 从房间 從房間 从房间里 從房間裡 从这里 從這裡",
        asks: "你能 你可以 好吗 好嗎 行吗 行嗎 可以吗 可以嗎",
        and: "和 跟 与 與 及 以及 还有 還有 &",
        then: "然后 然後 再 并 並 并且 並且 接着 接著 但 但是 因为 因為",
        next: "放 让 讓 给 給 设 設 开始 開始 加 换 換 用 把 交换 交換",
        doubts: "不 别 別 勿 莫 没 沒 如果 要是 的话 的話 时候 時候 以后 以後 之后 之後 后 後 等 除了 除非 \
                 只 说 說 为什么 為什麼 怎么 怎麼 明天 应该 應該 队 隊",
        back: "不 不用 不用了 不要 算了 等等 等一下 取消",
        keeps: "留",
    },
];
