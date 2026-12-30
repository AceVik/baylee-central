# The AIs of the upper leagues, their models, places, names and what they
# noticed (docs/play/ai-setup.md §13, §14).

# The leagues
ai-league = 리그
ai-leagues = 상위 리그 AI
ai-leagues-lead = 플래티넘 이상 각 리그에 언어 모델이 몇 명 있고 얼마나 깊이 생각하는지예요. Elo 차이가 350 이내인 사람과만 대전해요.
ai-league-present = 지금: { $players }
ai-league-decks = 추첨할 덱: { $decks }
ai-league-players = AI 수
ai-league-invalid = 한 리그의 AI는 0~8명이에요.
ai-league-conflict = 아무것도 바꾸지 않았어요. 관련된 내용이 그사이 바뀌었어요. 현재 상태를 보여 드려요.
ai-effort = 생각
ai-effort-low = 낮음
ai-effort-medium = 보통
ai-effort-high = 높음
ai-nothing-new = 여기에는 바뀐 것이 없어요.
ai-leagues-saved = 저장했어요. 러너가 다음에 접속할 때 읽어요.
ai-fill = 부족한 AI 만들기
ai-fill-title = AI { $count }명을 만들까요?
ai-fill-text = 각각 리그의 모델, 추첨한 덱, 임시 이름을 받아요. 모델이 이름을 제안하고 하나를 고를 때까지 꺼져 있어요.
ai-filled = 부족한 AI를 만들었어요.

# The language models
ai-models = 언어 모델
ai-models-lead = 상위 리그 AI가 생각하는 데 쓰는 모델이에요. AI는 매 게임을 자기 모델로 시작해요.
ai-model-change = 변경
ai-model-new = 모델 추가
ai-model-key = 짧은 이름
ai-model-key-hint = 영문자, 숫자, 하이픈. 나중에 바꿀 수 없어요.
ai-model-id = 모델 ID
ai-model-id-hint = 제공업체가 쓰는 그대로 적어요. 새 ID로 바꾸면 그 AI의 처음 30게임을 다시 세요.
ai-model-from = { $league }부터
ai-model-lowest = 가장 낮은 리그
ai-model-paths = 이용 방법
ai-model-paths-hint = 구독은 제공업체의 자체 프로그램으로 플레이하고, API 키는 쓴 만큼 요금이 나와요.
ai-model-plays = AI가 자기 모델로 쓸 수 있음
ai-model-plays-not = 대체 전용
ai-model-plays-now = 아무것도 바꾸지 않았어요. 이 모델을 쓰는 AI가 있어요. 먼저 다른 모델을 주세요.
ai-model-substitute = 대체 순서
ai-model-substitute-hint = 게임 도중 AI의 모델을 쓸 수 없게 되면 1번부터 불러요. 비워 두면 부르지 않아요.
ai-model-stands-in = 대체 { $place }
ai-model-effect = 대체 모델은 그 게임만 끝까지 플레이하고, 그 모델이 표시돼요. 남은 모델이 없으면 하우스 AI가 이어서 해요.
ai-model-invalid = 이 칸이 올바르게 채워지지 않았어요.
ai-model-remove-title = “{ $model }”을(를) 삭제할까요?
ai-model-remove-text = 더는 어떤 AI에게도 주어지지 않고 대체도 하지 않아요.
ai-path-subscription = 구독
ai-path-key = API 키
ai-path-then = { $first }, 그다음 { $second }

# The providers
ai-provider = 제공업체
ai-ways = 제공업체
ai-ways-lead = 러너가 마지막으로 알린 각 방법의 상태와 허용 범위예요. 키와 로그인 정보는 러너의 컴퓨터에만 있어요.
ai-ways-hard = 확실한 한도는 제공업체에서 직접 정하는 한도예요. 여기 숫자는 새 게임이 시작되지 않게만 해요.
ai-way-working = 작동함
ai-way-missing = 설정 안 됨
ai-way-quota = 사용량 소진
ai-way-refused = 로그인 거부됨
ai-way-spent = 한도 도달
ai-way-unreachable = 연결 안 됨
ai-way-other = 오류
ai-way-until = { $time }까지
ai-way-games = 오늘 { $games }게임
ai-way-month = 이번 달 { $dollars }달러
ai-way-said = { $time } 기준
ai-way-unknown = 아직 아무 러너도 알리지 않았어요.
ai-limit-daily = 하루 구독 게임 수
ai-limit-at-once = 동시 구독 게임 수
ai-limit-month = 월 미국 달러
ai-limit-day = 일 미국 달러
ai-limit-none = 비워 두면 한도가 없어요.
ai-limits-invalid = 범위 안의 정수를 입력하거나 칸을 비워 두세요.

# One AI's place
ai-seat-lead = 시즌이 시작될 때 이 AI를 두는 리그예요. 시즌 중에는 다른 플레이어처럼 오르내려요.
ai-seat-on = 상위 리그에서 플레이
ai-seat-model = 모델
ai-seat-elo = 시작 Elo
ai-seat-elo-hint = 500~2,700, 두 형식 모두에 적용돼요.
ai-seat-invalid = 모델을 고르고 500~2,700 사이의 Elo를 입력하세요.
ai-seat-title = { $league }에 둘까요?
ai-seat-text = 두 형식의 Elo가 시작 값이 되고 배치가 끝난 것으로 쳐요.
ai-seat-leave = 상위 리그에서 뺄까요?
ai-seat-leave-text = Elo는 { $most }까지, 덱과 이름은 그대로예요.
ai-seat-conflict = 아무것도 바꾸지 않았어요. AI 플레이어가 켜져 있거나 아직 대전 중이거나, 이 모델은 이 리그에서 플레이하지 않아요.
ai-seat-none = 상위 리그 자리 없음
ai-seat-off-first = 자리는 AI 플레이어가 꺼져 있을 때만 바꿀 수 있어요.
ai-seat-since = { $time }부터 이 모델로 플레이해요.
ai-seat-taken-over = 오늘 다른 모델이 이어받은 경기: { $others }, 하우스 AI가 이어받은 경기: { $house }.
ai-seat-left = 리그를 벗어남
ai-seat-left-text = 배정된 리그에 더는 있지 않아요.
ai-seat-unnamed = 아직 이름 없음
ai-why-unnamed = 아직 임시 이름이에요. 모델이 제안한 이름 중 하나를 고른 다음 켜세요.
ai-on-conflict = 켜지지 않았어요. 확인을 통과한 덱이 없거나 아직 임시 이름이에요.
ai-invalid-league-elo = Elo는 500~2,700 사이의 숫자예요.
ai-first-games = 처음 게임: { $most } 중 { $games }
ai-nobody-in-reach = 아직 범위 안에 상대가 없음

# Its name
ai-names = 이름
ai-names-lead = 모델이 스스로 이름을 제안하고, 그중 하나를 골라요.
ai-names-ask = 이름 묻기
ai-names-asked = 러너가 다음에 접속할 때 모델에게 물어봐요.
ai-names-waiting = 모델에게 물었지만 아직 답이 없어요.
ai-names-none = 제안된 이름이 없어요.
ai-name-take = 선택
ai-name-take-title = “{ $name }” 이름을 쓸까요?
ai-name-take-text = 이제부터 모든 플레이어에게 보여요. Elo, 기록, 덱은 그대로예요.
ai-name-taken-now = 쓰지 못했어요. 그사이 누군가 이 이름을 써요.
ai-name-fine = 사용 가능
ai-name-shape = 올바르지 않은 이름
ai-name-office = 운영진처럼 들림
ai-name-provider = 제공업체나 모델 이름이 들어 있음
ai-name-insult = 모욕적임
ai-name-person = 실제 인물의 이름
ai-name-taken = 이미 사용 중
ai-name-other = 사용할 수 없음

# Its decks
ai-changes-loss = 패배 후 카드 수
ai-changes-drop = 디비전이나 리그 강등 후 카드 수
ai-deck-reserve = 예비 카드 { $cards }장
ai-deck-may = 지금 { $cards }장 교체 가능
ai-reserve = 예비 카드
ai-reserve-hint = 모델이 넣을 수 있는 카드예요. 한 줄에 한 종류씩 장수와 함께 적어요. 비워 두면 규칙이 허용하는 모든 카드예요.
ai-reserve-save = 예비 카드 저장

# The faults an AI noticed
ai-fault-times = { $times }번 발견됨
ai-fault-list = 발견된 곳
ai-fault-turn = { $turn }턴
ai-fault-match = 대전 { $id }
