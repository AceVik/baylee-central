//! Whether words ask to start the game or speak of being ready, in the
//! client's languages, and in [`away`] whom they send out of the room.
//!
//! It bounds what the model may propose; the host still reads the step and
//! presses. A start is only read out of a part of the sentence that says
//! nothing else: every word of it has to be one of a request to begin. So
//! "start the game" is one, and "start with 30 life", "every player starts
//! with a land" and "do not start yet" are none, in any language and without a
//! list of what might stand beside the word.

pub(super) mod away;

/// Forms of "begin", as somebody is told to.
const STARTS: &str = "\
    start started begin launch starte starten startet gestartet beginne beginnen anfangen fang \
    fangt fangen loslegen losgehen empieza empiece empezar empezamos empecemos empezad \
    comienza comience comenzar comenzamos comencemos inicia iniciar inicie iniciemos iniciamos \
    inicio arranca arrancar arranquemos lanza lanzar lance lancer lancez lançons lancons \
    commence commencer commencez commençons commencons démarre démarrer démarrez démarrons \
    demarre demarrer demarrez demarrons inizia iniziare iniziamo iniziate inizio comincia \
    cominciare cominciamo cominciate avvia avviare avviamo partire partiamo começa começar \
    comece comecem começamos comecemos comeca comecar início lançar начни начните начать \
    начинай начинайте начинаем начнём начнем запусти запустите запустить запускай запускаем \
    старт стартуем стартуй поехали";

/// Words that say it only where nothing is said of a game: "let's go".
const GOES: &str = "go los";

/// The game, as it is called.
const GAMES: &str = "\
    game match duel round spiel partie runde duell partida juego duelo ronda jeu manche \
    partita gioco duello jogo rodada игру игра матч партию партия дуэль";

/// What a request to begin is made of beside: politeness, haste, articles and
/// helping verbs. No preposition that ties a start to something ("with",
/// "of"), and no word for "not" or "when".
const BESIDE: &str = "\
    the a this our please now right away immediately already just let lets us we you i id can \
    could would like want to get it ahead ok okay das die eine ein dieses diese unser unsere \
    bitte jetzt nun mal lass lasst uns wir ihr du ich es können könnt kannst möchte will \
    wollen soll sollen werden sofort gleich direkt einfach an geht gehts la el una esta este \
    por favor ahora ya vamos puedes podemos quiero que inmediatamente da dale le une cette ce \
    sil te vous plaît plait maintenant on peut peux tu va allons allez je veux voudrais tout \
    suite il questa questo per favore adesso ora subito possiamo puoi dai date alla al fai far \
    facciamo voglio vorrei o uma agora já ja pode quero dê ao imediatamente пожалуйста сейчас \
    теперь давай давайте можно можешь хочу эту ну ок сразу";

/// Words that join two wishes: what stands after one is a wish of its own.
const JOINS: &str = "\
    and then und dann danach anschließend y luego entonces et puis alors ensuite e ed poi \
    quindi depois então entao и затем потом";

/// The same in writing without spaces between words.
const SIGNS_START: &str = "\
    開始 始め はじめ スタート 시작 开始 开局 開局 开打 開打 启动 啟動";
const SIGNS_GAME: &str = "\
    ゲーム 試合 対戦 対局 게임 경기 대전 游戏 遊戲 对局 對局 比赛 比賽";
const SIGNS_BESIDE: &str = "\
    してください しましょう しよう します して する ましょう てください よう て る を 今すぐ すぐに それでは では じゃあ さあ お願いします 해주세요 해줘 합시다 \
    하세요 하자 해 을 를 이제 그럼 지금 바로 자 吧 了 现在 現在 立即 马上 馬上 请 請 就 那 我们 我們 再";
/// Before a request in the same breath, these say that it is none, or not yet.
const SIGNS_NOT: &str = "\
    ない まだ とき たら まで もし で 아직 안 때 면 까지 으로 不 别 別 勿 莫 未 没 沒 时 時 后 後 如果 等 以 用";

/// Forms of being ready.
const READY: &str = "\
    ready unready bereit unbereit fertig listo listos listas preparado preparada preparados \
    prêt prête prêts pret prete pronto pronta pronti pronte prontos готов готова готовы готово";
/// "lista" alone is a list.
const READY_PAIRS: &[(&str, &str)] = &[("estoy", "lista"), ("como", "lista"), ("ya", "lista")];
const SIGNS_READY: &str = "\
    準備 レディ 준비 레디 准备 就绪 就緒";

fn is_in(list: &str, word: &str) -> bool {
    list.split(' ').any(|one| one == word)
}

/// Lower case, an apostrophe no end of a word, and cut where a clause ends.
fn clauses(words: &str) -> Vec<String> {
    let mut plain = words.to_lowercase();
    plain.retain(|c| !matches!(c, '\'' | '’' | 'ʼ'));
    plain
        .split(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .map(str::to_owned)
        .collect()
}

/// Whether the words ask to start the game.
pub(super) fn begin(words: &str) -> bool {
    clauses(words).iter().any(|clause| {
        let words: Vec<&str> = clause.split_whitespace().collect();
        words.split(|word| is_in(JOINS, word)).any(asks) || signs(&words.concat())
    })
}

/// Whether these words are a request to begin and nothing else.
fn asks(words: &[&str]) -> bool {
    let game = words.iter().any(|word| is_in(GAMES, word));
    let start = |word: &&str| is_in(STARTS, word) || !game && is_in(GOES, word);
    words.iter().any(start)
        && words
            .iter()
            .all(|word| start(word) || is_in(GAMES, word) || is_in(BESIDE, word))
}

/// The same for writing without spaces. A request that names the game may
/// follow something else, unless that turns it round.
fn signs(clause: &str) -> bool {
    clause.char_indices().any(|(at, _)| {
        let (before, tail) = clause.split_at(at);
        match request(tail) {
            Some(game) => at == 0 || game && !SIGNS_NOT.split(' ').any(|not| before.contains(not)),
            None => false,
        }
    })
}

/// Whether all of `rest` is a request to begin, and whether it names the game.
fn request(mut rest: &str) -> Option<bool> {
    let (mut starts, mut game) = (false, false);
    while !rest.is_empty() {
        let longest = |list: &str| {
            let fits = list.split(' ').filter(|part| rest.starts_with(part));
            fits.map(str::len).max().unwrap_or(0)
        };
        let found = [SIGNS_START, SIGNS_GAME, SIGNS_BESIDE].map(longest);
        let most = found.into_iter().max().filter(|most| *most > 0)?;
        starts |= found[0] == most;
        game |= found[1] == most;
        rest = &rest[most..];
    }
    starts.then_some(game)
}

/// Whether the words speak of being ready, or not.
pub(super) fn ready(words: &str) -> bool {
    clauses(words).iter().any(|clause| {
        let words: Vec<&str> = clause.split_whitespace().collect();
        words.iter().any(|word| is_in(READY, word))
            || words
                .windows(2)
                .any(|two| READY_PAIRS.contains(&(two[0], two[1])))
            || SIGNS_READY.split(' ').any(|part| clause.contains(part))
    })
}
