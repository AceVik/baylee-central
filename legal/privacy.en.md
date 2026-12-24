<!-- version: 2026-12-24 -->
<!-- updated: 2026-12-24 -->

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
  Everything else is optional.
- **We do not know your password.** Sign-in uses OPAQUE: your password never
  leaves your device; we store only a record it cannot be read from.
- **Your private data is unreadable to us.** Settings, deck backups and chat
  history are encrypted on your device before they reach us. That holds for
  this storage at Baylee Central. Games you play on a gateway are not
  encrypted like this: the gateway runs and records them under its own terms
  (end of section 3).
- **No tracking, no ads, no sale.** We use no analytics or advertising tools
  of third parties, do not follow you across other sites and pass no data on
  for advertising. How many people register, sign in and play, and which
  countries they come from, we count ourselves and as totals only
  (section 3).
- **Verifiable.** The source code of Baylee Central is publicly readable, so
  anyone can check that this policy is true.

## 3. What we process, why, and on what basis

- **Username, account ID, creation time, display name and tag** – running and showing your account. Other players see your display name and tag, never your username; an account moved from the official gateway keeps the name and tag it had there. Your public player profile at `/{lang}/player/{Name}-{tag}` (display name, tag, profile picture, ranked standings and earned badges) is visible by default and can be turned off at any time in your Profile settings. This does not affect your entries on the boards of ranked play (see there). *Art. 6(1)(b) GDPR (contract)*
- **Optional personal profile details (first name, last name, date of birth)** – stored exclusively for you in your private profile settings and never shown publicly or to other players or gateways. Date of birth is validated for the minimum age of 13. These fields are included in your data export and deleted when your account is deleted. *Art. 6(1)(b) GDPR*
- **Roles (administrator)** – administering Baylee Central. *Art. 6(1)(b) GDPR*
- **The time of your last sign-in with your password** (no address) – administering accounts and noticing misuse. *Art. 6(1)(f) GDPR (our interest in secure operation)*
- **Activity counts** – once a day we count, from the time of the last sign-in (above), how many people signed in with their password in the 24 hours and in the 7 days before, and, for the accounts made in each of the last 26 weeks, how many of them signed in in each week since. Only these totals are stored, without an account, name or identifier; AI players are not counted – seeing how Baylee is used. *Art. 6(1)(f) GDPR (our interest in knowing how Baylee is used)*
- **Country counts** – when you register or sign in with your password, Baylee Central looks up, on our own server in DB-IP's "IP to Country Lite" database (db-ip.com), which country the IP address of the request belongs to, and adds one to the count of the current month, that country and that event. Only this number is stored: not the address, not your account, not the day. Nobody outside our server is asked, and none of it is logged. Our administrators see a number below five only as "fewer than 5" – seeing where Baylee is used. *Art. 6(1)(f) GDPR (our interest in knowing where Baylee is used)*
- **OPAQUE sign-in record, encrypted key container, credential state** – sign-in, protecting your encrypted data. *Art. 6(1)(b) GDPR*
- **A reset code's fingerprint, if an administrator made one for you or one was sent to your e-mail address** (we keep only its SHA-256 digest, never the code) – letting you set a new password when you have forgotten yours. *Art. 6(1)(b) GDPR*
- **E-mail address (optional)**, the language its mails are written in and when you confirmed it; an address you named that waits for its code, with the code's digest; the times reset codes were mailed to you in the last 24 hours – confirming the address, sending a reset code when you or anyone who knows your sign-in name asks for one (three a day at most), telling the old address when it is replaced or removed, telling the confirmed address when a reset code set a new password, when your password was changed or when an administrator made a reset code for your account. *Art. 6(1)(b) GDPR*
- **Your key container, encrypted under your recovery code** (we never learn the code); a second sign-in factor (optional) will follow – protecting your account and your encrypted data. *Art. 6(1)(b) GDPR*
- **Sessions, sign-in tickets for gateways, gateway access**; when you pair the Baylee app with the signed-in website, for five minutes at most, the app's public key and your master key encrypted for it – keeping you signed in, pairing devices and signing you in to gateways. *Art. 6(1)(b) GDPR*
- **Encrypted objects (settings, gateway list, deck backups, chat history) with size, revision and time** – backup across devices. *Art. 6(1)(b) GDPR*
- **Profile picture (optional):** a square picture of 256 × 256 pixels (AVIF and PNG, and for a moving picture an animation of at most 100 frames) without the photo's details (such as place, camera or time), its fingerprint (SHA-256) and when you set it, under a random key – showing it beside your display name; anyone can see it at its address, signed in or not. *Art. 6(1)(b) GDPR.* Reports about a picture (the reporting account, the picture's fingerprint, the reason, an optional note, the time; the person whose picture it is never learns who reported it) and the count of your uploads (ten an hour, thirty a day) – removing unlawful and abusive pictures. *Art. 6(1)(f) GDPR (our interest in a service free of such content)*
- **Daily and weekly challenges and Tower expeditions:** attempts, results, hints used, chosen upgrades, remaining lives and badge progress; from the official gateway, a game's result and measured time – offering and scoring the challenges. Your display name, tag and result appear on a leaderboard only if you enable it for that challenge or season. *Art. 6(1)(b) GDPR*
- **Tower Echoes** (tower.baylee.app, a separate service of the same controller): your runs with the starting deck you chose, purchases, equipment, gold, the cards you chose and the cards you sold, every duel with its result and its game record, and your deck and equipment before each duel, as well as your consent to echo use and your best completed expedition per cohort. If you agreed when you started a run, we assign that state to other players as an opponent (an "echo"); in the duel they play against your deck and equipment. Your display name and tag appear on the Tower leaderboard only if you publish them; Central passes them to the Tower service when you sign in. The Tower service reports verified victories and completed expeditions to Baylee Central for your permanent Tower medals. – offering Tower Echoes, assigning opponents, verifying and scoring duels. *Art. 6(1)(b) GDPR*
- **Ranked play:** your entries in the queue (format, season, your Elo rating at that moment and a fingerprint of your deck); the games we pair you for (opponent, the gateways they run on, your approval of those gateways and their terms, times, result); your decks as fingerprints of the cards with their counts, never your notes, and a deck name only while a game runs; per format, season and deck your Elo rating, games, wins, losses and draws, placement progress, league and division, and your badges and the sleeves and playmats they unlock – pairing opponents, having the game played and scored on verified gateways, keeping the boards. While a game runs we also hold its opening, both decks, both players' decisions and their decision time, so that a second gateway can replay and check it or take it over after an outage. If your game sends your deck's name along, we hold it for the same time to show it to your opponent. Your connection to the game runs through Baylee Central; the game's gateway sees our IP address there, not yours. The boards of every season are public: anyone, signed in or not, sees there everyone who played a rated ranked game that season, with display name, tag, Elo rating, league, division, games, wins, losses and draws, on the deck board with an identifier of the deck from which its cards cannot be read. This holds even if you turned your player profile off; whoever wants to appear on none of these boards does not play ranked games. *Art. 6(1)(b) GDPR*
- **The versions of our terms and of the terms of the gateways you play on that you accepted, with the time** – proof of acceptance, showing new versions. *Art. 6(1)(b) and (c) GDPR*
- **Listed gateways, their addresses, description and administrators** – gateway directory and management. *Art. 6(1)(b) GDPR*
- **Bug reports you send, with the attachments you leave ticked** (directly or through a gateway) – finding and fixing bugs. When we review a forwarded report, the sender appears under a pseudonym only the gateway can generate. The gateway does not add your name, e-mail address or IP address. An attached game record identifies seats by number and names nobody. What you write into the text yourself and a ticked window picture (it can show other players' names) go as you send them. *Art. 6(1)(f) GDPR (our interest in a game without bugs)*
- **Bughunter badge:** When you report a bug in the game (a report of the kind "Bug") while signed in with your Baylee Central account and playing through the official gateway, the game tells you before sending, and the gateway also sends a session identifier and an identifier for this submission. Central uses them to attribute the submission to your account. Each submission attributed this way that reaches Central from 1 January 2027, 00:00 Berlin time, counts once, even if it is delivered repeatedly; what decides is when it reaches Central. Central does not count reports received earlier. The report carries a fingerprint so that repeat deliveries are recognised. With your account we store a different fingerprint for each counted submission, without the report text, report number or time. The badge shows the number of counted submissions together with a starting count for 2026 (next point); you earn it with the first. – keeping and showing the badge. *Art. 6(1)(b) GDPR*
- **Bughunter starting count for 2026:** Only at your request do we enter, once, the number of your confirmed bug reports from 2026 as a starting count for the Bughunter badge; to do so we check the attribution using your information, the report texts and any attached screenshots. For this we store with your account only this starting count and the time from which it applies, at the earliest 1 January 2027, 00:00 Berlin time. A starting count once entered stays: it is neither raised nor changed and is deleted only with your account. It counts towards the badge and alone unlocks the two rewards for 2026: a sleeve from one and a playmat from ten confirmed reports. – recognising your bug reports from 2026.
- **Crash reports, if you allowed them** – finding and fixing crashes. *Art. 6(1)(a) GDPR (consent, which you can withdraw at any time in the settings)*
- **Messages sent with the website's contact form** (the text; name and e-mail address only if you give them; language; time) – answering you. *Art. 6(1)(f) GDPR*
- **Anonymous usage count:** during an offline game the client sends, once a minute, a random identifier it makes for that game alone to the feedback service at feedback.baylee.app, which we also run; nothing else, no account or device identifier and nothing about the game. The service keeps the identifier in memory only and forgets it 150 seconds after the last beat; it counts your IP address for one hour, in memory only, to limit abuse, and does not store it – counting how many people play offline. *Art. 6(1)(f) GDPR (our interest in knowing how much is played offline)*; on by default, switched off in the client under Settings → Privacy & Data → "Send anonymous usage count", objection under section 8a.
- **Reports about content or accounts, moderation decisions** – enforcing the terms, duties as a hosting service. *Art. 6(1)(c) and (f) GDPR*
- **A record of what our administrators did** (who acted, what, which account or gateway it concerned, when; no names, reasons or notes) – keeping administrative decisions traceable. *Art. 6(1)(c) and (f) GDPR*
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
(sections 9 and 16). What Baylee Central itself keeps of a ranked game is
deleted after the game ends (section 7).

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

When you play in the browser, Central links your account to the gateway you chose and your website session. A one-time code is valid for 60 seconds. The gateway sets the necessary cookie __Host-baylee-play to keep you signed in when you reload. The play session ends when you sign out, 30 minutes after the last renewal or at most 12 hours after signing in with your password. A new play session at the same gateway replaces the previous one.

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
  last signed in, whether it has a recovery code, and the gateways you own,
  and your finished ranked games: when they ended, the format, your
  opponent's display name and tag or an AI player's badge, the result, the
  change in Elo rating, roughly how long they took and the gateway that
  hosted them. They never see your decks, your encrypted data, which we
  cannot read, or the identifiers by which gateways know you in a game. The
  administration's statistics consist of totals only (section 3).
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
  with your name only if your profile is public. It never shows the contents
  of your decks, replays or games at private tables.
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
- **Authorities** receive data only where we are legally obliged.

Data is transferred to countries outside the European Economic Area in
these cases only: if you enable notifications, your browser's push provider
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

- Account data is kept until you delete your account. We then remove it from
  the running system at once and from backups within 12 months at the latest,
  when the backups are overwritten in rotation. A gateway you registered is
  deleted with your account; players can then no longer sign in to it through
  Baylee Central. If your account moved from the official gateway, that
  gateway keeps its own copy of your old account there, its password removed;
  we delete it on request, and for every account once moving from the
  official gateway ends.
- Native client sessions end 30 minutes after their last use and at most 12 hours after signing in. Browser sessions automatically refresh within a 3-day sliding inactivity window (capped at 30 days after signing in with your password); sign-in tickets expire after seconds.
- Whether you are online and what you are doing exists only while the Baylee
  app is connected to Central, and only in memory. Your choice of how your
  friends see you (online, away, offline) is kept until you change it or
  delete your account.
- The time of your last sign-in is kept while your account exists.
- The record of what our administrators did is kept for three years, then
  deleted automatically.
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
  latest the following day; your deck's name is deleted the moment the game
  ends. The record the game's gateway keeps under its own
  terms is not affected (end of section 3).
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
withdraw a consent (crash reports, notifications) at any time for the
future; what happened until then remains lawful (Art. 7(3) GDPR). If you are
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
sign-in, the activity and country counts, bug reports, the contact form, the anonymous usage count, reports
and moderation, the record of administration, donation totals, technical
access data), you may object at any time on grounds relating to your
particular situation (Art. 21 GDPR). We then stop, unless we can show
compelling legitimate grounds that override your interests, or the
processing serves to establish, exercise or defend legal claims. An informal
message to the contact details in the legal notice is enough.

## 9. Required data, automated decisions

Without a username and password no account can exist; everything else is
optional. Offline you play without any account. There is no automated
decision-making or profiling within the meaning of Art. 22 GDPR. A program
computes your Elo rating, league and division and the choice of your
opponents in ranked play from your results; it rates only how you do in the
game and has no legal or similarly significant effect on you.

## 10. Changes

If this policy changes, we say so on the website and in the client.
