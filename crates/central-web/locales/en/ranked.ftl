# The leaderboards of ranked play (/ranked): the page, its bar, the board and its states.

nav-ranked = Leaderboards
title-ranked = Ranked ladder: Elo leaderboards by season
desc-ranked = The public ranked ladder of Baylee, the fan game for Magic: The Gathering: Standard, Highlander and Commander duels by season and league, with Elo, wins and losses.
ranked-title = Leaderboards
ranked-lead = Who leads Baylee's one-on-one ranked play, season by season, in every format and league.
ranked-script = The leaderboards need JavaScript to load.
ranked-help = You play ranked games in the Baylee client, one on one in Standard, Highlander or Commander. Ten placement games in a format put you in your first league, and every deck has a leaderboard of its own. <download>Download Baylee</download>
ranked-ai-note = AI players are accounts Baylee runs itself. They play by the same rules as people and carry their badge everywhere. A game against one counts for you like any other; only the relief for losses and the extra points for wins are for people alone.
ranked-how-title = How ranked play works
ranked-how-1 = Ranked play is one on one: two people, the same format, and a gateway that hosts the game and checks both decks before it starts. You queue in the Baylee client with a Baylee account, in Standard, European Highlander or Commander; every player has exactly one free mulligan, and who starts is drawn by lot.
ranked-how-2 = Every player has an Elo in every format, and so has every deck. Your first ten games in a format are placement games; after them your Elo alone decides your league and division, from Paper, Wood, Iron, Bronze, Silver, Gold, Platinum and Diamond up to Master, Grandmaster and Champion, and it rises and falls with every result. Every win brings you at least one point, and below Master several wins in a row over weaker opponents bring a little more. A single loss costs you little; only repeated losses to weaker opponents cost more. From Diamond on losses gradually cost more, and from Master on they count in full. Master and Grandmaster ask you to keep playing, and Champion is for the top hundred above 2,490 Elo.
ranked-how-3 = A season lasts a few months, and its leaderboards stay public after it ends. You choose whether you meet people only, the house AI too, or language models as well; AI accounts play by the same rules, a game against them counts for you like any other, and their badge shows wherever they stand.
ranked-tools = Choose a leaderboard
ranked-format = Format
ranked-track = Ladder
ranked-track-players = Players
ranked-track-decks = Decks
ranked-who = Who
ranked-who-everyone = Everyone
ranked-who-people = People
ranked-who-ai = AI players
ranked-league = League
ranked-league-all = { $league } · all divisions
ranked-division = Division
ranked-season = Season
ranked-season-current = Current season
ranked-season-since = { $name } · since { $date }
ranked-season-span = { $name } · { $from } to { $until }
ranked-reload = Refresh
ranked-pages = Pages of the leaderboard
ranked-previous = Previous page
ranked-next = Next page
ranked-page = Page { $page }
ranked-page-count = { $n ->
    [one] Page { $page } · 1 place
   *[other] Page { $page } · { $n } places
}
ranked-list = Leaderboard { $format }, { $league }
ranked-place = Place { $place }
ranked-unnamed = Unnamed player
ranked-you = You
ranked-deck = Deck { $id }
ranked-wins-short = W
ranked-losses-short = L
ranked-draws-short = D
ranked-record-said = Wins: { $wins }, losses: { $losses }, draws: { $draws }
ranked-rate = { $rate }%
ranked-rate-said = Win rate: { $rate }
ranked-games = { $n ->
    [one] 1 game this season
   *[other] { $n } games this season
}
ranked-placements = { $n }/10 placement games
ranked-elo = Elo
ranked-loading = Loading the leaderboard …
ranked-empty = No standings in this group yet.
ranked-empty-season = Nobody has a standing in { $format } this season yet.
ranked-show-everyone = Show everyone
ranked-show-top = Show the highest league with standings
ranked-play = Download Baylee
ranked-no-season = No season is running right now.
ranked-no-season-lead = Earlier seasons keep their leaderboards: choose one under “Season”.
ranked-failed = Central could not load this leaderboard.
ranked-busy = Too many requests just now. Wait a moment, then try again.
ranked-again = Try again
