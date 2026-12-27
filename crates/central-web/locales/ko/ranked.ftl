# 랭크전 순위표(/ranked): 페이지, 막대, 목록, 그리고 각 상태.

nav-ranked = 랭킹
title-ranked = 랭크전 순위표: 시즌별 Elo
desc-ranked = 매직: 더 개더링 팬 게임 Baylee의 공개 랭크전 순위표. 스탠더드, European Highlander, 커맨더를 시즌·리그별 Elo와 승패로.
ranked-title = 순위표
ranked-lead = Baylee의 1대1 랭크전에서 누가 앞서 있는지 시즌별, 포맷별, 리그별로 볼 수 있어요.
ranked-script = 순위표를 불러오려면 JavaScript가 필요해요.
ranked-help = 랭크전은 Baylee 클라이언트에서 Standard, Highlander, Commander 중 1대1로 즐겨요. 한 포맷에서 배치 게임 10판을 마치면 첫 리그에 들어가고, 덱마다 자기만의 순위표가 있어요. <download>Baylee 다운로드</download>
ranked-ai-note = AI 플레이어는 Baylee가 직접 운영하는 계정이에요. 사람과 같은 규칙으로 플레이하고, 어디서나 배지가 붙어 있어요. AI와 한 경기도 다른 경기와 똑같이 반영돼요. 다만 졌을 때 덜 떨어지고 이겼을 때 더 오르는 혜택은 사람에게만 있어요.
ranked-how-title = 랭크전은 이렇게 진행돼요
ranked-how-1 = 랭크전은 1대1이에요. 두 사람이 같은 포맷으로 대결하고, 게이트웨이가 게임을 호스팅하며 시작 전에 두 덱을 모두 확인해요. Baylee 클라이언트에서 Baylee 계정으로 Standard, European Highlander, Commander 중 하나로 대기열에 들어가요. 무료 멀리건은 각자 한 번뿐이고, 선공은 추첨으로 정해져요.
ranked-how-2 = 모든 포맷에서 플레이어마다, 그리고 덱마다 Elo가 있어요. 한 포맷의 처음 10판은 배치 게임이고, 그 뒤에는 Elo만으로 리그와 디비전이 정해져요. 페이퍼, 우드, 아이언, 브론즈, 실버, 골드, 플래티넘, 다이아몬드에서 마스터, 그랜드마스터, 챔피언까지 있고, Elo는 결과마다 오르내려요. 이기면 적어도 1점은 오르고, 마스터 아래에서는 더 약한 상대에게 연달아 이기면 조금 더 올라요. 한 번 졌다고 많이 떨어지지는 않고, 더 약한 상대에게 거듭 질 때만 더 많이 떨어져요. 다이아몬드부터는 패배가 점점 더 크게 반영되고, 마스터부터는 온전히 반영돼요. 마스터와 그랜드마스터는 계속 플레이해야 유지되고, 챔피언은 Elo 2,490을 넘는 상위 100명이에요.
ranked-how-3 = 시즌은 몇 달 동안 이어지고, 끝난 뒤에도 순위표는 공개로 남아요. 사람하고만 만날지, 하우스 AI도 만날지, 언어 모델까지 만날지는 직접 고를 수 있어요. AI 계정도 같은 규칙으로 플레이하고, 순위에 오른 곳이면 어디서나 배지가 붙어 있어요. AI와 한 경기도 다른 경기와 똑같이 반영돼요.
ranked-tools = 순위표 선택
ranked-format = 포맷
ranked-track = 래더
ranked-track-players = 플레이어
ranked-track-decks = 덱
ranked-who = 대상
ranked-who-everyone = 모두
ranked-who-people = 사람
ranked-who-ai = AI 플레이어
ranked-league = 리그
ranked-league-all = { $league } · 모든 디비전
ranked-division = 디비전
ranked-season = 시즌
ranked-season-current = 현재 시즌
ranked-season-since = { $name } · { $date } 이후
ranked-season-span = { $name } · { $from }부터 { $until }까지
ranked-reload = 새로고침
ranked-pages = 순위표 페이지
ranked-previous = 이전 페이지
ranked-next = 다음 페이지
ranked-page = { $page }페이지
ranked-page-count = { $n ->
   *[other] { $page }페이지 · { $n }건
}
ranked-list = 순위표 { $format }, { $league }
ranked-place = { $place }위
ranked-unnamed = 이름 없는 플레이어
ranked-you = 나
ranked-deck = 덱 { $id }
ranked-wins-short = 승
ranked-losses-short = 패
ranked-draws-short = 무
ranked-record-said = 승리: { $wins }, 패배: { $losses }, 무승부: { $draws }
ranked-rate = { $rate }%
ranked-rate-said = 승률: { $rate }
ranked-games = { $n ->
   *[other] 이번 시즌 { $n }판
}
ranked-placements = 배치 게임 { $n }/10
ranked-elo = Elo
ranked-loading = 순위표를 불러오는 중 …
ranked-empty = 이 그룹에는 아직 순위가 없어요.
ranked-empty-season = 이번 시즌 { $format }에는 아직 순위가 있는 사람이 없어요.
ranked-show-everyone = 모두 보기
ranked-show-top = 순위가 있는 최고 리그 보기
ranked-play = Baylee 다운로드
ranked-no-season = 지금 진행 중인 시즌이 없어요.
ranked-no-season-lead = 지난 시즌의 순위표는 그대로 남아 있어요. “시즌”에서 골라 보세요.
ranked-failed = Central이 이 순위표를 불러오지 못했어요.
ranked-busy = 지금 요청이 너무 많아요. 잠시 기다렸다가 다시 시도해 주세요.
ranked-again = 다시 시도
