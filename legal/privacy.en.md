<!-- version: 2027-01-01 -->
<!-- updated: 2027-01-01 -->

# Baylee Central privacy policy

This policy describes which personal data Baylee Central (baylee.app and
central.baylee.app) processes, why, and for how long. Gateways you play on
process data of their own; their own privacy notices explain that.

*This is a translation for your convenience. Only the German version is
legally binding.*

## 1. Controller

The controller is the operator of Baylee Central. Name, address and contact
details are in the [legal notice](https://baylee.app/impressum). There is no
data protection officer, as none is required.

## 2. Our principles

- **As little as possible.** An account needs only a username and a password.
  You don’t have to provide any other details when you register.
- **We do not know your password.** Sign-in uses OPAQUE: your password never
  leaves your device; we store only a record it cannot be read from.
- **We can’t read your encrypted files.** Settings, deck backups and chat
  history are encrypted on your device before they reach us. That holds for
  this storage at Baylee Central. Games you play on a gateway are not
  encrypted like this: the gateway runs and records them under its own terms
  (end of section 3).
- **No cross-site tracking, no ads, no sale.** We use no analytics or advertising tools
  of third parties, do not follow you across other sites and pass no data on
  for advertising. We count how many people register, sign in and play
  and which countries they come from. Section 3 explains
  what we also store with your account.
- **Verifiable.** The source code of Baylee Central is publicly readable, so
  anyone can check that this policy is true.

## 3. What we process, why, and on what basis

- **Username, account ID, creation time, display name and tag** – running and showing your account. Other players see your display name and tag, never your username; an account moved from the official gateway keeps the name and tag it had there. Your public player profile at `/{lang}/player/{Name}-{tag}` (display name, tag, profile picture, ranked standings and earned badges) is visible by default and can be turned off at any time in your Profile settings. This does not affect your entries on the boards of ranked play (see there). *Art. 6(1)(b) GDPR (contract)*
- **Optional personal profile details (first name, last name, date of birth)** – stored exclusively for you in your private profile settings and never shown publicly or to other players or gateways. Date of birth is validated for the minimum age of 13. These fields are included in your data export and deleted when your account is deleted. *Art. 6(1)(b) GDPR*
- **Roles (administrator)** – administering Baylee Central. *Art. 6(1)(b) GDPR*
- **Last sign-in.** We store the time you last signed in with your password or a device, without your IP address. This helps us manage accounts and detect misuse. *Art. 6(1)(f) GDPR (our interest in secure operation)*
- **Activity counts.** Once a day we use the last sign-in time to count how many people signed in over the past 24 hours and the past 7 days. Sign-ins with a password and with a device count equally. For each of the past 26 weeks, we also count how many people registered that week and signed in during each week since. AI players are excluded. For these counts we store only totals, without accounts, names or identifiers. *Art. 6(1)(f) GDPR (our interest in knowing how Baylee is used)*
- **Country counts** – when you register or sign in with your password, Baylee Central looks up, on our own server in DB-IP's "IP to Country Lite" database (db-ip.com), which country the IP address of the request belongs to, and adds one to the count of the current month, that country and that event. For this count we keep only the total. It contains no IP address, account details or day of the month. Nobody outside our server is asked, and none of it is logged. We also store the country separately with your account. Our administrators see a number below five only as "fewer than 5" – seeing where Baylee is used. *Art. 6(1)(f) GDPR (our interest in knowing where Baylee is used)*
- **What we record about your account**
  When you create your account, we save your country, your language and whether you came via the website, the browser game or the installed game. If you followed a link, we save the name of the referring website and any campaign keyword in the link. When you sign in, we record your country. The installed game also reports your operating system, device type, game version and language setting. We keep only the latest value for each. We also save the days you were active. We don’t store your IP address or set a cookie for this. This helps us understand how people find Baylee and whether they stay. We also count your first ranked game for this purpose (legitimate interest, Art. 6(1)(f) GDPR).

  You can choose to tell us your date of birth and how you heard about Baylee (consent, Art. 6(1)(a) GDPR). You can change or delete either answer under “About you”. These answers are separate from the birthday in your profile, which only you can see. You must be at least 13 to use Baylee. If the date you enter shows you’re younger, we don’t save it or create a new account.

  Only you and Central’s administrators can see these details. You can find your optional answers under “About you” and everything else in your data download. Administrators can also see your sign-in name, your devices and sign-in times, the terms you accepted and the reason for any suspension. We delete your activity dates after 400 days. We delete the remaining details when you delete your account or sooner.
- **OPAQUE sign-in record, encrypted key container, credential state** – sign-in, protecting your encrypted data. *Art. 6(1)(b) GDPR*
- **A reset code's fingerprint, if an administrator made one for you or one was sent to your e-mail address** (we keep only its SHA-256 digest, never the code) – letting you set a new password when you have forgotten yours. *Art. 6(1)(b) GDPR*
- **E-mail address (optional)**, the language its mails are written in and when you confirmed it; an address you named that waits for its code, with the code's digest; the times reset codes were mailed to you in the last 24 hours – confirming the address, sending a reset code when you or anyone who knows your sign-in name asks for one (three a day at most), telling the old address when it is replaced or removed, telling the confirmed address when a reset code set a new password, when your password was changed or when an administrator made a reset code for your account. When you add a device for signing in, Central sends an e-mail to your confirmed address. *Art. 6(1)(b) GDPR*
- **Your key container, encrypted under your recovery code** (we never learn the code); a second sign-in factor (optional) will follow – protecting your account and your encrypted data. *Art. 6(1)(b) GDPR*
- **Sessions, sign-in tickets for gateways, gateway access**; when you pair the Baylee app with the signed-in website, for five minutes at most, the app's public key and your master key encrypted for it – keeping you signed in, pairing devices and signing you in to gateways. *Art. 6(1)(b) GDPR*
- **Device sign-in.** If you use your fingerprint or face to sign in, your
  device's operating system checks it. Baylee and Central never receive this
  data. For each device you set up for this, Central stores a public key and
  the device's name and type. Central notes when you set it up and last used
  it. Central also stores a random key share in encrypted form. Only together
  with the share on your device does it unlock your data. When you remove the
  device or change your password, Central deletes the details of this device.
  Device sign-in expires after 90 days without use. Central deletes expired
  entries daily. *Art. 6(1)(b) GDPR*
- **Encrypted objects (settings, gateway list, deck backups, chat history) with size, revision and time** – backup across devices. *Art. 6(1)(b) GDPR*
- **Profile picture (optional):** a square picture of 256 × 256 pixels (AVIF and PNG, and for a moving picture an animation of at most 100 frames) without the photo's details (such as place, camera or time), its fingerprint (SHA-256) and when you set it, under a random key – showing it beside your display name; anyone can see it at its address, signed in or not. *Art. 6(1)(b) GDPR.* Reports about a picture (the reporting account, the picture's fingerprint, the reason, an optional note, the time; the person whose picture it is never learns who reported it) and the count of your uploads (ten an hour, thirty a day) – removing unlawful and abusive pictures. *Art. 6(1)(f) GDPR (our interest in a service free of such content)*
- **Daily and weekly challenges and Tower expeditions:** attempts, results, hints used, chosen upgrades, remaining lives and badge progress; from the official gateway, a game's result and measured time – offering and scoring the challenges. Your display name, tag and result appear on a leaderboard only if you enable it for that challenge or season. *Art. 6(1)(b) GDPR*
- **Tower Echoes** (tower.baylee.app, a separate service of the same controller): your runs with the starting deck you chose, purchases, equipment, gold, the cards you chose and the cards you sold, every duel with its result and its game record, and your deck and equipment before each duel, as well as your consent to echo use and your best completed expedition per cohort. If you agreed when you started a run, we assign that state to other players as an opponent (an "echo"); in the duel they play against your deck and equipment. Your display name and tag appear on the Tower leaderboard only if you publish them; Central passes them to the Tower service when you sign in. The Tower service reports verified victories and completed expeditions to Baylee Central for your permanent Tower medals. – offering Tower Echoes, assigning opponents, verifying and scoring duels. *Art. 6(1)(b) GDPR*
- **Ranked play:** your entries in the queue (format, season, your Elo rating at that moment and a fingerprint of your deck); the games we pair you for (opponent, the gateways they run on, your approval of those gateways and their terms, times, result); your decks as fingerprints of the cards with their counts, never your notes; per format, season and deck your Elo rating, games, wins, losses and draws, placement progress, league and division, and your badges and the sleeves and playmats they unlock – pairing opponents, having the game played and scored on verified gateways, keeping the boards. While a game runs we also hold its opening, both decks, both players' decisions and their decision time, so that a second gateway can replay and check it or take it over after an outage. If your game sends the deck name, we show it to your opponent at the table. Your connection to the game runs through Baylee Central; the game's gateway sees our IP address there, not yours. The boards of every season are public: anyone, signed in or not, sees there everyone who played a rated ranked game that season, with display name, tag, Elo rating, league, division, games, wins, losses and draws, on the deck board with an identifier of the deck from which its cards cannot be read. This holds even if you turned your player profile off; whoever wants to appear on none of these boards does not play ranked games. *Art. 6(1)(b) GDPR*
- **The versions of our terms and of the terms of the gateways you play on that you accepted, with the time** – proof of acceptance, showing new versions. *Art. 6(1)(b) and (c) GDPR*
- **Listed gateways, their addresses, description and administrators** – gateway directory and management. *Art. 6(1)(b) GDPR*
- **Bug reports you send, with the attachments you leave ticked** (directly or through a gateway) – finding and fixing bugs. When we review a forwarded report, the sender appears under a pseudonym only the gateway can generate. The gateway does not add your name, e-mail address or IP address. An attached game record identifies seats by number and names nobody. What you write into the text yourself and a ticked window picture (it can show other players' names) go as you send them. *Art. 6(1)(f) GDPR (our interest in a game without bugs)*
- **Bughunter badge:** When you report a bug in the game (a report of the kind "Bug") while signed in with your Baylee Central account and playing through the official gateway, the game tells you before sending, and the gateway also sends a session identifier and an identifier for this submission. Central uses them to attribute the submission to your account. Each submission attributed this way that reaches Central from 1 January 2027, 00:00 Berlin time, counts once, even if it is delivered repeatedly; what decides is when it reaches Central. Central does not count reports received earlier. The report carries a fingerprint so that repeat deliveries are recognised. With your account we store a different fingerprint for each counted submission, without the report text, report number or time. The badge shows the number of counted submissions together with a starting count for 2026 (next point); you earn it with the first. – keeping and showing the badge. *Art. 6(1)(b) GDPR*
- **Bughunter starting count for 2026:** Only at your request do we enter, once, the number of your confirmed bug reports from 2026 as a starting count for the Bughunter badge; to do so we check the attribution using your information, the report texts and any attached screenshots. For this we store with your account only this starting count and the time from which it applies, at the earliest 1 January 2027, 00:00 Berlin time. A starting count once entered stays: it is neither raised nor changed and is deleted only with your account. It counts towards the badge and alone unlocks the two rewards for 2026: a sleeve from one and a playmat from ten confirmed reports. – recognising your bug reports from 2026.
- **Crash reports, if you allowed them** – finding and fixing crashes. *Art. 6(1)(a) GDPR (consent, which you can withdraw at any time in the settings)*
- **Messages sent with the website's contact form** (the text; name and e-mail address only if you give them; language; time) – answering you. *Art. 6(1)(f) GDPR*
- **Anonymous usage count:** during an offline game the client sends, once a minute, a random identifier it makes for that game alone to the feedback service at feedback.baylee.app, which we also run; nothing else, no account or device identifier and nothing about the game. The service keeps the identifier in memory only and forgets it 150 seconds after the last beat; it counts your IP address for one hour, in memory only, to limit abuse, and does not store it – counting how many people play offline. *Art. 6(1)(f) GDPR (our interest in knowing how much is played offline)*; on by default, switched off in the client under Settings → Privacy & Data → "Send anonymous usage count", objection under section 8a.
- **Reports about content or accounts, moderation decisions** – enforcing the terms, duties as a hosting service. *Art. 6(1)(c) and (f) GDPR*
- **Administration log.** To make decisions traceable, we record who did what, when and which account or gateway was affected. The log contains no names, reasons or notes. Central logs the orders it signs for the official gateway. Only the check for updates is exempt. An order's entry names only the administrator's account ID, not the affected player's. *Art. 6(1)(c) and (f) GDPR*
- **Donations through GitHub Sponsors and Ko-fi:** the amount, the currency, when it reached us, whether it was given once, regularly or refunded, and a fingerprint (SHA-256) of the platform's transaction number so that a payment reported twice counts once; no names, addresses, messages or accounts. Ko-fi notifies us of each payment; everything else in the notice is discarded without being stored or logged. Of GitHub Sponsors we ask only the account's totals and its one-time sponsorships, without the sponsors' names, of Liberapay only its public weekly total; the euro exchange rates come from the European Central Bank – showing how much of the monthly costs is covered and what was given once, as totals only, never as a single donation. *Art. 6(1)(f) GDPR (our interest in showing openly how Baylee is funded)*
- **Technical access data (IP address, time, requested address) briefly in memory and in logs** – security, defending against abuse and overload. *Art. 6(1)(f) GDPR*

Our legitimate interest in the last item is secure and undisturbed
operation. Sign-in attempts are counted to slow down password guessing;
these counters live only in memory.

Baylee Central does not otherwise see what you play on gateways: games, decks on
gateways, game chat delivery and replays are processed by the gateway concerned
under its own privacy notice, the gateway we run ourselves included. Ranked
games and the results of challenges are the exception, as described above.

That includes the records of your games. A gateway records its games under
its own terms, ranked games, challenge games and Tower Echoes duels
included. The official gateway keeps every game in full, hidden cards
included, without a time limit and unencrypted. The record itself names
nobody, the seats are numbered; which account sat in which seat the gateway
keeps apart from it. So it is pseudonymised, not anonymous. For debugging,
balancing and training Baylee's AIs it uses only extracts without the
game's identifier, without times and without account identifiers. What the
gateway records, why, on what basis and how you object is in its terms
(sections 9 and 16). Section 7 explains which data Central deletes after a
ranked game.

When you open your replays, our game server asks Baylee Central which ranked
games were yours. It stores that only if you archive one of them. If you play
against a language model, its provider receives the course of the game, but
not your name. If the model gives out, another one or the house AI plays the
game to its end.

## 4. What the Baylee app connects to by itself

Besides Baylee Central and the gateways you choose, the Baylee client
connects only to:

- **GitHub** (github.com, api.github.com) for the desktop version to look for
  updates and download them; you can switch this off ("Check for updates
  automatically"). GitHub's terms apply.
- **Scryfall** (scryfall.com) for card images and card data when you are not
  signed in to a gateway; signed in, the gateway provides them (the browser
  version always loads card images from Scryfall). Scryfall's terms apply.

These providers learn your IP address, but nothing about your account.

## 5. Cookies and browser storage

The website sets only strictly necessary session cookies while you are signed in: a short-lived access cookie (`__Host-central`, 15 minutes) and a sliding refresh cookie (`__Host-central-refresh`, 3 days of inactivity, capped at 30 days from sign-in). It protects itself against forged requests without a cookie. This needs no consent (section 25(2) no. 2 TDDDG). Your choice of language and display is stored locally by your browser. There are no tracking cookies and no embedded third-party services that collect data about you.

When you play in the browser directly on a gateway's own page, Central links your account to the gateway you chose and your website session. A one-time code is valid for 60 seconds. The gateway sets the necessary cookie __Host-baylee-play to keep you signed in when you reload. The play session ends when you sign out, 30 minutes after the last renewal or at most 12 hours after signing in with your password. A new play session at the same gateway replaces the previous one.

On play.baylee.app Baylee runs in your browser. Central keeps a separate
session for it (Art. 6(1)(b) GDPR). The game page sets no cookies. Central
stores a digest of the access key, your account ID and the session's start and
end times. With the sign-in code Central stores the page's address. The code
works once and is valid for 60 seconds. Connections in the game use single-use
tickets that are valid for 30 seconds each. Central keeps only digests of the
code and tickets. The daily cleanup deletes expired entries. You can sign out
in the game or end the session on the account page. It ends 30 minutes after
the last renewal or at most 12 hours after you signed in with your password.
Central deletes the entry when you end the session or by the next day if it
expires.

On play.baylee.app (section 25(2) no. 2 TDDDG, Art. 6(1)(b) GDPR) your browser
stores your session and keys in encrypted form so you stay signed in after a
reload. Your master key reaches the page encrypted. Central cannot read it.
After a reload, your browser needs a second key share to decrypt it. Central
releases this share only during the session and deletes it with the session
entry. When you sign out, the browser deletes the session entry. If the session
has expired, it deletes the entry the next time you open the page. Your browser
also stores settings and guest decks. It stores deck drafts and game logs in
encrypted form. Game files and card images may stay in the cache. The tab keeps
a link you used to open the game until the game follows it.

## 5a. Chat and notifications

For the chat (Art. 6(1)(b) GDPR), Central stores personal contacts, contact
requests, blocks and group memberships, device public keys,
and encrypted personal-message envelopes and delivery metadata. Chat text is decrypted
only on your device. Personal chat uses Central; game chat remains with the gateway.
Central stores at most 5,000 messages per sender and per device; after that,
new ones are refused. History is not deleted automatically; it stays until you
delete your account.

While the Baylee app is signed in, it keeps a connection to Central open, on
which Central tells it that something about your own chats, contacts or groups
changed; the content itself does not travel on it. While that connection is
open, your friends (contacts you both accepted) see that you are online,
recognisable by your tag (the code after your display name), and whether you
are away, playing or sitting at a table; they do not see what you play, and
where only if you share your table (see below).
Nobody else sees it, neither pending requests nor blocked accounts
(Art. 6(1)(b) GDPR). Whether you are online and what you are doing, Central
keeps only in memory while the connection is open; it is neither stored nor
logged. The status a gateway shows while you play is that gateway's own.

In the Baylee app you choose whether your friends see you online, away or
offline. If you choose "offline", they never see you online, and nothing else
of your being connected reaches them either. Central stores this choice with
your account. "Playing" means you sit in a game that is running, online or
against the house AI; "at a table", that you sit at a table whose game has
not begun; you also appear away after ten minutes without input. The app
tells Central so (Art. 6(1)(b) GDPR).

If you share your table (a setting of the gateway you play on; it is on until
you turn it off), the app also tells Central which table you sit at while you
play or sit at one: the gateway's address, the game's identifier there, the
table's name, how many seats it has and how many are taken; never for a table
with a password. Central passes this to your friends as it does your status,
to nobody else and not while you chose "offline", likewise keeps it only in
memory while the connection is open, and neither stores nor logs it
(Art. 6(1)(b) GDPR).

If you enable notifications (Art. 6(1)(a) GDPR, section 25(1) TDDDG: your
consent, which you can withdraw for the future at any time in your profile),
Central stores this browser's push endpoint, public key,
authentication secret, language, a random installation generation and your category
choices. Your browser's push provider (Google, Mozilla or Apple) carries encrypted
generic hints and can see transport metadata such as IPs, times and sizes. Hints
contain no chat text, names or report contents. You can disable each category or
this device in your profile; administrator-only categories require current admin rights.
Logout removes subscriptions bound to that session, and account deletion removes
all subscriptions. Pending hints expire after one day. Subscriptions older than
90 days are no longer used and are removed when the account next subscribes.

The installed web app caches its public files and fonts for offline startup. Browser
storage also holds notification consent and an installation generation, never plaintext
chat history. Clearing site data removes that local state. Permission is requested
only after you choose to enable notifications; OS/browser settings can block delivery.

## 6. Recipients

- **Hosting:** our servers are with a hosting provider in Germany acting as a
  processor (Art. 28 GDPR) on our instructions only.
- **E-mail:** if you add an e-mail address, Baylee's own mail service on
  our server sends its confirmation code, the reset codes asked for and the
  notices through mailbox.org (Heinlein Hosting GmbH, Berlin, Germany),
  acting as a processor, which receives the address and the mail.
- **Our administrators** see, for administering accounts, your username,
  display name and tag, where your account came from, when it was created and
  when you last signed in. They also see whether you have a recovery code and
  which gateways you own. For running and finished ranked games, they see both
  players' display names and tags and their Elo ratings and ranks where
  available. During the game they also see the names and ratings of the decks,
  if any. When they watch, they see the sleeves and playmats. Central shows
  them neither your deck lists nor your encrypted data. The identifiers by
  which the gateways know you in the game also stay hidden from them. For
  finished games they also see the format, the result, the change in Elo
  rating, when the game ended, its approximate duration, the gateway and, for
  an AI opponent, its badge. Along with the activity and country totals,
  they see the details listed under “What we record about your account”
  in section 3.
- **Gateways:** when you sign in to a gateway, it receives your account ID,
  your display name and tag, and the confirmation that you are signed in, but
  not your password or your encrypted data. The gateways that host a ranked
  game receive, instead of your account ID, an identifier for that game and
  that gateway only, together with your deck and the game itself, and only
  after you approved them and their current terms; a gateway that takes over
  an interrupted game only after you approve it again.
  The gateway on which you play a Tower Echoes duel receives from the Tower
  service the decks and equipment of both sides of that duel.
- **Other players:** your contacts and the members of your groups see your
  display name and tag and the messages you send them; your friends also see
  that you are online, and whether you are away, playing or sitting at a
  table, and at which table if you share it, while the Baylee app is
  connected to Central and you did not choose
  "offline" (section 5a). Anyone can see your profile picture, signed in or not, and
  your entry on a leaderboard you enable, and your entries on the boards of
  ranked play (section 3). Your opponent in a ranked game sees your display
  name and tag and, once the game has started, your deck's name, if your
  game sends it along, and its figures from the deck board (Elo rating,
  league, division, placement progress, games, wins, losses and draws).
  If your player profile is public, anyone can see your Bughunter badge
  and its count there (counted submissions and starting count together).
  The reports themselves do not appear on your profile.
  If your profile is public, it also shows your finished ranked games: the
  day, season, format, result and your Elo rating with its change. It names
  human opponents only if their profile is public too, and AI opponents
  always. In turn, the game also stands in your opponent's public profile,
  with your name only if your profile is public.
  Anyone can see your medals and badges on your public profile. It also shows
  your ranks from the last twelve seasons in which you played ranked games. For
  past seasons, only some placements are known. You decide separately for each
  deck whether to show its cover. It shows the name, format and colours and,
  depending on the deck, also the commander, artwork, rating and last day
  played. The card list stays hidden. Central deletes the cover when you hide
  it, make your profile private or delete your account.
  On your public profile, signed-in players can watch finished games that
  started on or after 1 January 2027. This applies to ranked games and open
  tables that allow spectators. They see the game as a spectator would. Hidden
  cards stay hidden. Games at private tables never appear. The same goes for
  games stopped because of a report or by a moderator. If you make your profile
  private, your game list disappears within a minute. In that time your name
  also disappears from other players' game lists. The game may still be visible
  on another participant's public profile.
  If your profile is public, it also shows in how many years you opened all 24
  doors of the Advent calendar.
  In Tower Echoes, other players play against your echo, that is, against
  your deck and equipment before one of your duels, if you agreed to that
  when you started the run.
- **Backups:** The program Baylee Backup backs up our server's databases
  every hour and every night. Each backup is encrypted on our server with
  restic (AES-256) before it leaves it, and is then kept in a Google Drive of
  the operator at Google Ireland Limited (Gordon House, Barrow Street,
  Dublin 4, Ireland). Only the operator holds the key; Google cannot read
  the backups. Sessions, logs and games in progress are never backed up.
  Hourly backups are kept for at most 14 days, nightly ones for at most
  12 months (section 7). Baylee Backup signs in only to the operator's own
  Google account, never to yours, uses the Google Drive API only with the
  permission for the files it created itself (drive.file), uses what it
  receives from Google APIs only to store and restore these backups, passes
  none of it on, and adheres to the Google API Services User Data Policy,
  including the Limited Use requirements. Legal basis: Art. 6(1)(f) GDPR (our
  legitimate interest in restoring the data after a failure).
- **The providers of the language models you play against** (the course of the
  game without your name); they may be based outside the European Economic
  Area.
- **Assistant.** What you write to the assistant goes to the language model
  provider named in the game. Central adds neither your name nor your account
  ID. If you ask for help in the zone dialog, the provider also receives the
  cards mentioned. If you ask for advice on which cards to choose, it also gets
  your hand, the board, life totals and the number of cards in each pile. The
  provider may process the request outside the European Economic Area. Central
  keeps the request in memory only and discards it shortly after the answer. It
  logs only the task, model tier, success or failure, duration and input and
  output token counts. *Art. 6(1)(b) GDPR*
- **Telegram.** Our administrators can choose to receive alerts through
  Telegram. If you send them a direct message or contact request, the alert may
  include your display name. Alerts about registrations, first access to a
  gateway and bug reports omit your name. Chat text and the contents of bug
  reports are not included. The provider is based in the British Virgin
  Islands, outside the EU. By its own account, Telegram transfers data within
  its group under the European Commission's standard contractual clauses.
  *Art. 6(1)(f) GDPR (our interest in responding quickly to messages and bugs)*
- **Authorities** receive data only where we are legally obliged.

The assistant's provider and Telegram may process data outside the European
Economic Area as described above. Other transfers there are limited to the
following cases. If you enable notifications, your browser's push provider
(Google, Mozilla or Apple, USA) carries them, and Google may also keep our
encrypted backups in data centres outside the European Economic Area, for
example at Google LLC in the USA. Each rests on the European Commission's
adequacy decision on the EU-US Data Privacy Framework, as far as the provider
is certified under it.
If you play against a language model, its provider may process the course of
the game, without your name, outside the European Economic Area too. Gateways
run by others can be in any country; whether you sign in there or entrust a
ranked game to them is your decision.

## 7. How long we keep data

- We keep account data only as long as your account exists. We then remove it from
  the running system at once and from backups within 12 months at the latest,
  when the backups are overwritten in rotation. A gateway you registered is
  deleted with your account; players can then no longer sign in to it through
  Baylee Central. If your account moved from the official gateway, that
  gateway keeps its own copy of your old account there, its password removed;
  we delete it on request, and for every account once moving from the
  official gateway ends.
- Native client sessions end 30 minutes after their last use and at most 12 hours after signing in. Website sessions automatically refresh within a 3-day sliding inactivity window (capped at 30 days after signing in with your password); sign-in tickets expire after seconds.
- Sessions on play.baylee.app end 30 minutes after the last renewal and at most
  12 hours after you signed in with your password.
- Whether you are online and what you are doing exists only while the Baylee
  app is connected to Central, and only in memory. Your choice of how your
  friends see you (online, away, offline) is kept until you change it or
  delete your account.
- The time of your last sign-in is kept while your account exists.
- We delete your activity dates after 400 days or when you delete your
  account, whichever comes first.
- We keep the administration log for three years. The acting administrator's ID
  stays for that period even if they delete their account. We then delete the
  entry automatically.
- The activity counts and the country counts hold totals only; we delete
  them after 25 months.
- A reset code's fingerprint is deleted when the code is used or you change
  your password, and otherwise within a day after it expires: 24 hours after
  it was made for an administrator's code, one hour for a code sent by
  e-mail.
- An e-mail address is kept until you remove it or delete your account. An
  address that waits for its code is kept until you confirm or withdraw it,
  and at most a day after its code expired (15 minutes after it was sent).
- Server logs are deleted after 14 days at the latest.
- Reports and moderation decisions are kept as long as needed to keep them
  traceable, at most three years; decided reports about profile pictures,
  one year.
- A profile picture stays until you replace or remove it, an administrator
  removes it or you delete your account; it is then deleted at once. A
  browser that showed it may keep a copy for up to an hour.
- Challenges, expeditions and leaderboard entries stay until you delete your
  account; you withdraw a leaderboard entry at any time by switching it off.
- Tower Echoes data (runs, duels with their game records, echoes and best
  results) is kept until the end of the season it was made in; a season
  lasts about six months. This also holds if you delete your account before
  then: other players played against your echo, and their verified results
  and the season's leaderboard rest on it. When your account is deleted we
  take your display name and tag off the Tower leaderboard, by the following
  day at the latest; after that the data is tied only to a random identifier
  that no account resolves to any more. *Art. 6(1)(f) GDPR (our legitimate
  interest in a fair, verifiable season for everyone who played in it).*
  Your Tower medals at Baylee Central are deleted with your account. You
  withdraw a leaderboard entry at any time by switching it off.
- Ranked games with their results, Elo ratings, deck fingerprints, badges and
  unlocked sleeves and playmats stay until you delete your account. Entries
  in the queue are deleted daily once they are a day old, counted from the
  end of their wait or of their game. A game's opening, decks, decisions and
  decision time are deleted after it ends, usually within minutes, at the
  latest the following day. We delete the deck name used at the table when the
  game ends. Section 6 covers the name on a shared deck cover. The gateway's
  own recording is unaffected (end of section 3).
- What pairing a device leaves is deleted once the pairing is redeemed, at
  the latest after five minutes.
- Bug and crash reports are deleted once the bug is dealt with, after three
  years at the latest.
  If a language model notices a fault of the program in a ranked game, it
  reports it to Central, without your name and without chat. It is kept for
  the same time.
- We delete the fingerprint in the bug report with the report. The
  separate Bughunter fingerprints, the 2026 starting count with its time,
  the count and the badge stay until you delete your account.
- Contact form messages are deleted 90 days after they are dealt with, a
  year after they arrived at the latest.
- The anonymous usage count forgets a game 150 seconds after its last sign
  of life and the IP address it came from after one hour; both are kept in
  memory only.
- Single donation records are deleted after 40 days; before that their
  amounts are added to one total per platform, from which no single
  donation can be read any more.
- The record of which version of our terms you accepted is kept for as long as
  your account exists.

## 8. Your rights

You have the right of access (Art. 15), rectification (Art. 16), erasure
(Art. 17), restriction (Art. 18) and data portability (Art. 20 GDPR). You can
withdraw your consent (answers under “About you”, crash reports,
notifications) at any time. This does not affect the lawfulness of earlier
processing (Art. 7(3) GDPR). If you are
under 16, a consent counts only with the agreement of your parents or other
guardians (Art. 8 GDPR). You can
exercise many of your rights yourself: deleting your account, exporting your
data and changing details is in the settings; deleting asks for your
password again, and a deleted account cannot be restored. Otherwise a message
to the contact details in the legal notice is enough.

You may lodge a complaint with a data protection supervisory authority, for
example the one where you live or the one responsible for us.

## 8a. Your right to object

Where we process data on the basis of Art. 6(1)(f) GDPR (the time of your last
sign-in, analysis of how people find Baylee and whether they stay, the activity and country
counts, bug reports, the contact form, the anonymous usage count, reports
and moderation, the record of administration, donation totals, technical
access data), you may object at any time on grounds relating to your
particular situation (Art. 21 GDPR). We then stop, unless we can show
compelling legitimate grounds that override your interests, or the
processing serves to establish, exercise or defend legal claims. An informal
message to the contact details in the legal notice is enough.

## 9. Required data, automated decisions

An account requires a username and password. You don’t have to provide
any other details when you register. Offline you play without any account. There is no automated
decision-making or profiling within the meaning of Art. 22 GDPR. A program
computes your Elo rating, league and division and the choice of your
opponents in ranked play from your results; it rates only how you do in the
game and has no legal or similarly significant effect on you.

## 10. Changes

If this policy changes, we say so on the website and in the client.
