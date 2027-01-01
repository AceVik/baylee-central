# Legal texts of Baylee Central

**Published versions** are 2026-12-10 for the terms and 2027-01-01 for the
privacy notice.

**Privacy notice of 1 January 2027.** The owner approved the German wording
of “Was wir über dein Konto festhalten” in § 3 on 1 January 2027. It covers
the [account details](../docs/accounts/about-you.md), voluntary answers,
administrator access and deletion. The notice distinguishes these details
from the activity and country totals. In all eleven languages the website
shows the three paragraphs after the account section. The
[service switch](../docs/operations.md#about-you) stays off by default.
The terms are unchanged. Nobody needs to accept them again.

**Version 2026-12-31 of the privacy policy: what release 0.6.0 adds (approved
by the owner on 31 December 2026).** The owner approved the German wording,
with three corrections: the website names both session cookies and their times,
the new parts name their legal basis, and "frühere Saisons" became "vergangene
Saisons". It covers what administrators see of running and finished ranked
games ([administration](../docs/administration.md#who-sits-in-a-ranked-game))
and the log of the orders Central signs for the official gateway, the sessions
and browser storage of [play.baylee.app](../docs/accounts/page-sign-in.md),
[device sign-in](../docs/accounts/device-sign-in.md) with the e-mail that
reports a new device, the assistant and its
[help with a zone's cards](../docs/website/assistant.md#help-with-a-zones-cards),
the administrators' [Telegram alerts](../docs/operations/telegram.md), and what
a public profile shows of
[seasons and deck covers](../docs/accounts/browser.md#seasons-and-deck-covers).
Signed-in players can also watch finished games there that began on or after 1
January 2027. It changes §§ 3, 5, 6 and 7. The website's privacy page gains
`privacy-device-sign-in`, `privacy-page`, `privacy-admin`, `privacy-assistant`,
`privacy-telegram`, `privacy-book` and `privacy-spectators`, moves the last
sentence of `privacy-recipients` to `privacy-transfers-end`, and changes
`privacy-updated`, `privacy-device`, `privacy-account`, `privacy-email`,
`privacy-cookie-title`, `privacy-cookie`, `privacy-counts`,
`privacy-recipients`, `privacy-ranked` and `privacy-ranked-profile`, and
`sec-signin-s5` on the security page (eleven languages; a model compared the
nine other than German and English with the German text, no native speaker has
read them). Nothing is accepted anew: the terms are unchanged, and a new
privacy policy is shown, not accepted.

**Version 2026-12-24 of the privacy policy: what a public profile shows of
ranked games and of Advent, replays and language models (approved by the owner
on 24 December 2026, relayed by the PM).** The two files were brought to the
text of the website's page of the same date (what opening the replays asks,
what a language model's provider receives, the faults a model reports), and
two new sentences say that a public profile also shows the player's finished
ranked games ([the list](../docs/web-accounts.md#ranked-games-of-a-player))
and in how many years they opened all doors of the Advent calendar
([the award](../docs/advent.md#the-award)). The new sentences are in § 6 here
and in `privacy-ranked-profile` and `privacy-profile-advent` on the website,
where the hint under the switch (`profile-public-hint`) names the ranked games
too (eleven languages; the nine other than German and English are machine
translations no speaker has read). No legal basis changes. Nothing is accepted
anew: the terms are unchanged, and a new privacy policy is shown, not accepted.

**Version 2026-12-20 of the privacy policy: a deck's name and figures at a
ranked table (approved on 20 December 2026).** The two players of a ranked
game may see each other's deck title and that deck's figures from the deck
board ([ranked](../docs/ranked.md#a-deck-at-the-table)). The version before
says that Central never keeps a deck name, and names the display name with its
tag as what the opponent sees. § 3 now limits the first to the time a game
runs, § 6 names what the opponent sees once the game has started, § 7 the
name's deletion in the moment the game ends. The website's privacy page
changes `privacy-ranked` and `privacy-updated` (eleven languages; the nine
other than German and English are machine translations no speaker has read).
The legal basis stays Art. 6(1)(b) GDPR, as for the rest of ranked play. The
feature is off until the operator sets `"ranked_table_decks": true` in
`central.json` ([operations](../docs/operations.md#ranked-deck-titles-and-records)),
which happens only once this text is approved and deployed; until then
Central keeps no title and shows none. The account download carries no title:
it exists only during a game, like the opening and the decisions. Nothing is
accepted anew: the terms are unchanged, and a new privacy policy is shown, not
accepted. The owner also approved § 5 and `privacy-cookie` in all eleven languages
for browser play, including the one-time code, gateway cookie, linked play
session, replacement and expiry.

**Version 2026-12-18 of the privacy policy, its second part: the
administration's ranked history, statistics and country counts (approved by
the owner on 18.12.2026).** Administrators now read an account's finished
ranked games and every game of a period
([administration](../docs/administration.md#ranked-games-18-december-2026)),
a statistics page made of totals, with the activity counts the daily
sweep keeps (migration 000069), and monthly counts of registrations and
password sign-ins by country (migration 000070), the country looked up
from the request's address in DB-IP's "IP to Country Lite" table on
Central's own server, only its two letters kept, counts below five shown
as "< 5", deleted after 25 months. It changes § 2 (the "no
analytics" sentence now says what is true: no analytics tools of third
parties, Central's own counts as totals only), adds two entries to § 3
(activity counts, country counts; Art. 6(1)(f) GDPR), extends § 6 (what
administrators see of ranked games, and that the statistics are totals),
adds a point to § 7 (25 months) and the counts to § 8a's list. The
website's privacy page changes `privacy-short`, `privacy-recipients` and
`privacy-objection` and gains the section `privacy-counts` (eleven
languages; the nine other than German and English are machine
translations no speaker has read). Both kinds of counts are off
until the operator turns them on (`"countries"` in `central.json`, the
sweep run as `--sweep-and-count-stdin`), which happens only once this text
is deployed; until then nothing it newly describes is
collected, whatever code is deployed. On 18.12.2026 the owner (relayed by the PM)
approved the draft of pull request #178 as it stands
("Ja, freigegeben"): its wording, Art. 6(1)(f) GDPR (a legitimate interest
in knowing how and where Baylee is used) as the legal basis of both kinds
of counts, and no notice beyond it for the lookup at registration and
sign-in. By the PM's direction the version stays 2026-12-18, the same day's
as the Bughunter part: both files' headers and `privacy-updated` in all
eleven languages say so. It goes live with release 0.4.3. Nothing in it is
accepted anew: the terms are unchanged, and a new privacy policy is shown,
not accepted.

**Version 2026-12-18 of the privacy policy: Bughunter (approved by the
owner on 18.12.2026).** [Bughunter](../docs/bughunter.md) adds two entries
to § 3 (the badge, and the 2026 starting count), a sentence to § 6 (the
badge and its count on a public profile) and a point to § 7 (retention);
the website's privacy page has the section `privacy-bughunter` (eleven
languages). On 18.12.2026 the owner (relayed by the PM) approved
the texts, the count's visibility on a public profile and Art. 6(1)(b)
GDPR as the legal basis for counting attributed submissions, as for the
task and ranked badges. **By the owner's choice the text names no legal
basis for the 2026 starting count**: asked which one applies, he answered
"Garnichts" and confirmed when asked again that none is to be named. The
text therefore describes it only as it works: entered once and only at
the player's request, never raised or changed, deleted only with the
account, and nothing that reads like a consent that could be withdrawn,
since the code cannot remove it. He decided the same day that the counter
counts every attributed submission as intended (a second report about the
same bug counts too; only a repeated delivery of one submission does
not) and that Bughunter data gets no export of its own (the account sees
the sum on its badge; Art. 15 requests go through the Impressum's
contact). The implementing agent then aligned the approved draft and the
website text with each other and with the code, without changing what is
processed: the website said that earlier reports are not counted, the
draft described the starting count as given "with your consent". Both
now say that Central counts attributed reports automatically only from
1 January 2027, 00:00 Berlin time, and that a reviewed 2026 total can be
entered as a starting count by the separate offline importer (migration
000067, [provisioning](../docs/bughunter-provisioning.md)); it alone
unlocks the sleeve (from one report) and the playmat (from ten). The terms
are unchanged, so nobody is asked to accept anything again; a new privacy
policy is shown, not accepted. The website's nine other languages are
machine translations no speaker has read.

**Previous versions: terms 2026-12-10, privacy policy 2026-12-10** (the audit of 10.12.2026, below; rights holders and what Central answers for, below; backups to Google Drive, below; Tower Echoes, below; ranked play added on 26.11.2026, below; the
minimum age, below; before it 2026-11-19). The
privacy policy's presence text (§ 5a's new paragraph, § 7's new point) was
reviewed by the owner on 19.11.2026; the status his later decision of the same
day added changed that paragraph and point again, and he approved the German
status sentences too, the same day, through the PM ("Ja, passt"; § 5a's
changed sentence and new paragraph, § 7's retention, the terms' § 1, § 6 named
as saying the same in one sentence; told that the website's nine other
languages are machine translations no speaker has read). The version's other
changes await his review (see the last paragraphs below; before
it, the terms at 2026-11-11 and the privacy policy at 2026-11-18. On 11.11.2026
the owner asked for the texts to be corrected: an administrator's
reset code, deleting the account in its settings on the website, the Fan
Content notice in its given words, the chat's and the notifications' legal
bases, and the push services as recipients outside the EEA; before that the
terms at 2026-10-22 and the privacy policy at 2026-11-02). Being a new
version of the terms, every account is asked to accept it again. What is
still the owner's to decide or confirm stands in
[the text review](../docs/proposals/website-text-review.md). The owner published the drafts on
21.10.2026 with registration on `baylee.app`, after only the statements the
deployed service did not yet bear out were corrected: deletion is on request
until it is in the settings, there is no password reset or e-mail yet, and the
recovery code wraps the key container. What the
[roadmap](../docs/roadmap-accounts-web.md) still adds (e-mail, 2FA, display
name, profile picture, bug reports in Central) is marked as to follow. The
owner's full review, and ideally a lawyer's, are still to come; each change is
a new version.

On 12.11.2026 the owner had e-mail built (an optional address, a reset
code by mail) and decided that version 2026-11-11, not yet published,
carries it: the terms' two sentences on e-mail and the privacy policy's
e-mail lines changed (`updated: 2026-11-12`), the version stayed. Nobody
outside local tests has accepted 2026-11-11 before the change. The same
day the privacy policy's e-mail line gained the notices to a confirmed
address (a reset finished, the password changed, an administrator's
reset code), which Central sends since then; the version stayed.

On 18.11.2026 the owner decided that the donations Baylee Central collects
(`docs/operations.md` §"Donations") make a new version of the privacy
policy, 2026-11-18: § 3 names what a donation leaves behind and why, § 7
how long a single record is kept (40 days, then one total per platform).
The terms are unchanged and stay at 2026-11-11, so nobody is asked to
accept anything again; a new privacy policy is shown, not accepted.

On 19.11.2026 the owner decided that Central serves the Baylee client's
push socket with presence ([push socket](../docs/push-socket.md)). That
makes the privacy policy's version 2026-11-19: § 5a says what the socket
carries and that accepted friends see when an account is online, held in
memory only, § 7 how long (while the client is connected). Written by the
implementing agent in the same pull request; the owner read § 5a's
paragraph and § 7's point in German, with "erkennbar an deinem Tag (dem
Kürzel hinter deinem Anzeigenamen)", and answered "Ja, passt" (19.11.2026,
relayed by the PM). The English follows the German.

The same day the owner asked for all of Central's legal texts to be brought
in line, and chose the contract (Art. 6(1)(b) GDPR) as presence's legal
basis, with the terms describing it. So both documents are at 2026-11-19:

- **Terms:** § 1 names what Central offers today beside the account, the
  storage and the directory: personal chats, contacts and groups, friends
  seeing that one is online, a profile picture, the daily and weekly
  challenges and Tower expeditions with opt-in leaderboards, notifications;
  § 6 says that people, not machines, decide on reports and moderation, and
  that an objection is decided again (Art. 14 and 17 DSA). Being a new
  version of the terms, every account is asked to accept it again.
- **Privacy policy:** besides presence (§ 5a, § 7), the profile picture
  (it said "will follow"), the challenges and expeditions, pairing a device,
  the other players as recipients, the legal basis of the push providers'
  transfer to the USA (the EU-US Data Privacy Framework, as far as a provider
  is certified; whether each is, is the owner's to confirm), withdrawing a
  consent, and the right to object in a part of its own (Art. 21(4) GDPR).
- **The website's privacy page** (`crates/central-web/locales/*/site.ftl`)
  says the same about presence, the other players and the transfer, in its
  eleven languages.

**Terms 2026-12-09: rights holders, own services only.** On
09.12.2026 the owner asked, through the coordinator, for the texts to protect
him as far as they can in the grey area of an unofficial game: a clear
statement that Baylee is unofficial and not affiliated with Wizards of the
Coast, a limit on liability, a way for rights holders to object with what
they object to taken offline promptly, and responsibility only for the
instances he runs and can take offline, forks, copies and other people's
gateways and servers being their operators'. The owner reviewed the draft
on 09.12.2026 and kept the Fan Content notice in its given words as the
only statement of the unofficial status: no added "not affiliated" sentence
in the terms, the footer or `/fan-content`, whose lead stays as it was (the
notice matches the policy's German and English wording, checked the same
day). So § 4 no. 2 makes an operator answer for their gateway and lets a
rights holder's objection withdraw a directory listing; § 7 no. 3 keeps four weeks' notice
for closing the service but allows less for good cause, such as a rights
holder's demand; § 8 keeps the Fan Content notice in its given words (no. 1)
and adds Wizards of the Coast's rights (no. 2), notices
from rights holders (no. 3), what Central answers for (no. 4) and changes on
demand (no. 5); § 9 keeps the liability limit as it was, not widened, and
adds that what others run is not part of the service (no. 2). The website's `/fan-content` page
says how a rights holder writes and what Central runs, in eleven languages, the nine beside German and English machine
translations. Being a new version of the terms, every account is asked to
accept it again. Written by the implementing agent; not legal advice, and
the owner's review (ideally a lawyer's) is still to come. Live with the next
release only.

**The audit of 10.12.2026 (privacy policy 2026-12-10, terms 2026-12-10).** The owner asked for a whole audit of the legal texts against
the code. Checked against the code and changed: the privacy policy now says
that the encrypted storage covers only what a device stores at Central, and
that the gateway a game runs on records it under its own terms, the
official gateway keeping every game, ranked games included, pseudonymised
(seat numbers, the account-to-seat mapping apart) and without a time limit,
and training only on extracts without the game's id, times and accounts
(baylee `crates/baylee-gateway/src/recordexport.rs`); that the anonymous
usage count goes to the feedback service at feedback.baylee.app, which
counts the address for an hour in memory (baylee
`crates/baylee-feedback/src/alive.rs`); and what a report forwarded by a
gateway carries (a gateway pseudonym, no name, address or e-mail; baylee
`crates/baylee-gateway/src/report/central.rs`). The terms, whose 2026-12-09
went live with Central 0.3.4 the same day, become 2026-12-10 and gain § 4
no. 3 (what a listed gateway must keep to: free, no ads, non-commercial,
the Fan Content Policy, no public offering of Wizards' card images, a cache
for its own players only, else delisting and revoked keys)
and a sentence in § 5 saying that the official-clients rule is Central's
own and that a gateway's terms decide about modified clients in its games.
The website's privacy page says the same in `legal.ftl`. Being a new
version of the terms, every account is asked to accept it again. Written by
the implementing agent; not legal advice, the owner's review is to come.

| file | what |
| --- | --- |
| `terms.de.md` | Nutzungsbedingungen (binding) |
| `terms.en.md` | terms of use (translation) |
| `privacy.de.md` | Datenschutzerklärung (binding) |
| `privacy.en.md` | privacy policy (translation) |

## Rules for these files

- German is binding; the English file is a translation and says so.
- Each file starts with `<!-- version: … -->` and `<!-- updated: … -->`.
  Both languages of one document carry the same version. The version `draft`
  means not in force, and it is the only thing that holds a text out of
  force (`docs/terms.md`): publishing replaces it by a real version in a
  reviewed commit. A new version of the terms needs every account's
  acceptance again (accept, later = signed out, or delete the account);
  nobody continues under an older one. The privacy policy is information,
  not a contract: a new version is shown, not accepted.
- The text uses only the Markdown subset the Baylee client renders: `#`/`##`
  headings, paragraphs, `**bold**`, `*italic*`, lists, rules and links. No
  tables, no HTML, no images.
- The links name the website's pages: `https://baylee.app/impressum`,
  `/agb` and `/datenschutz` (German), `/terms` and `/privacy` (English).
  The Impressum's data is the operator's and never in this repository.
- What a statement claims has to be true of the deployed service: retention
  times, recipients and legal bases are checked against the code and the
  server before a version is published (for example the 30-minute session
  limit in `central-migration`, the log retention on the host).

Each gateway has terms of its own, edited in its admin area. The Baylee
repository ships a default text and privacy notice any operator may adapt.

The status (the owner's decision of 19.11.2026, relayed by the PM; in short:
a person sets itself online, AFK or offline, a busy or in-game status is set
by itself, and at a table; [push socket](../docs/push-socket.md) §"Status")
is in the same unpublished version 2026-11-19: § 5a says what
friends see (away, playing, at a table; never what, and where only for a
shared table, below), that offline
hides the account, that the choice is stored and the rest is not; § 6 names
the friends among the recipients with what they see; § 7 how long the choice
is kept; the terms' § 1 names the status and appearing
offline. The website's privacy page says the same. The owner approved the
German status sentences on 19.11.2026 through the PM ("Ja, passt"); the
English texts and the website's other languages follow them.

**Awaiting the owner's review: the shared table.** Later on 19.11.2026 the
owner decided that a friend sees which table a friend sits at through
Central ([push socket](../docs/push-socket.md) §"Tables"). That made § 5a's
"nicht aber wo oder was du spielst" untrue for a player who shares the
table, so the implementing agent changed the privacy policy in the same pull
request: § 5a's first paragraph now says that friends see where only if the
table is shared, a new paragraph after the status says what the app tells
Central then (the gateway's address, the game's identifier, the table's
name, its seats and how many are taken; never for a table with a password),
to whom Central passes it and that it is kept only in memory, and § 6 adds
"und an welchem Tisch, wenn du ihn teilst". § 7 needs no change (what you are
doing exists only while connected). The terms are unchanged: § 1 says
nothing of where. The version stays 2026-11-19, which is not published yet;
should it be published before the owner reads these sentences, they make a
new version of the privacy policy (shown, not accepted). The English follows
the German; the website's privacy page (`privacy-chat`, eleven languages,
the nine beside German and English machine translations) says the same.

**Version 2026-11-25: the minimum age is 13.** On 25.11.2026 the owner
decided that Central, like the official gateway, takes players from 13, the
age Magic: The Gathering itself names (Baylee #316). The terms' § 2 says 13
and keeps the parents' consent for anyone not yet of age (§§ 106 ff. BGB);
being a new version of the terms, every account is asked to accept it again.
The privacy policy's date-of-birth check says 13, and § 8 adds that a
consent (crash reports, notifications) given under 16 counts only with the
parents' agreement (Art. 8 GDPR, 16 in Germany): the account itself rests on
the contract (Art. 6(1)(b)), which Art. 8 does not govern. Registration's
age box, the date picker's warning and the profile's birth-date check
(`central-postgres` `set_profile_details`) say and check 13; the website's
privacy page says the same in its eleven languages, the nine beside German
and English machine translations. Written by the implementing agent; the
owner's review of these sentences is still to come.

**Ranked play, in the same version 2026-11-25 (`updated: 2026-11-26`).**
Ranked play ([global ranked play](../docs/ranked.md)) was in neither text,
and the privacy policy said Central sees nothing of what is played on a
gateway (Baylee #316). Version 2026-11-25 is merged but not yet published,
so, as on 12.11.2026, the version stays and only `updated` changes (an
acceptance holds the text's digest too, so anyone who accepted the earlier
text is asked again in any case): the
privacy policy's § 3 gains an item for ranked play (the queue, the pairing,
the decks as card fingerprints and counts, ratings, placement, league,
badges and cosmetics; the game's opening, decks, decisions and clocks while
it runs; the relay that keeps the player's address from the game's
gateway; the public boards), the sentence on gateways names ranked play and
challenge results as the exception, § 6 adds what a ranked game's gateways
and the opponent receive and that boards are public, § 7 how long (until
the account is deleted; a game's private replay material after it ends,
usually within minutes, by the daily sweep at the latest), § 9 that the
rating is computed by a program without a legal or similarly significant
effect. The terms' § 1 names ranked play with its public boards, and at the
owner's request ("Passe die AGBs dafür an", 26.11.2026) a new § 4a sets
its rules: the deck is fixed at the queue, the game runs on verified gateways
the player approves, a technical break or a disagreement ends it unscored,
the boards are public, fair play, what a breach may cost (results out,
ratings corrected, entries removed, exclusion from ranked, with § 6's reasons
and objection), and seasons and rules may change while earned badges and
cosmetics stay. The boards
list every player with a rated game in the season by display name and tag,
whatever the public-profile switch says, as the owner decided on 26.11.2026
("Ja, öffentlich lassen") (`central-postgres`
`ranked::boards::standings`); the texts and the profile switch's hint say
so, and the basis is the contract (Art. 6(1)(b)), since a public ladder is
what ranked play offers. The website's privacy page has a part of its own
for it (`privacy-ranked`, eleven languages, the nine beside German and
English machine translations). Ranked data is not yet in the account's data
export. Written by the implementing agent; the owner's review is still to
come.

**Ranked retention and export (`updated: 2026-11-26`, same version).** Once
closed queue tickets are pruned (the daily sweep deletes them a day after
their wait or their game ended, AceVik/baylee-central#101), § 7 says so
instead of "until the account is deleted", and the website's ranked part
names the daily deletion and that ranked data is in the account's data
export (#101 adds it). Published together with #101; written by the
implementing agent, the owner's review is still to come.

**Privacy policy 2026-11-27: Tower Echoes.** Tower Echoes, the run mode of
the Baylee client, is a separate service of the same controller
(`tower.baylee.app`, Baylee's `baylee-tower-service`); Central keeps only its
permanent medals (`docs/tower-echoes.md`). On 27.11.2026 the owner decided
that its data is not deleted with a Central account but kept for the whole
season, about six months, and that the end of a season is the next major
update's ("Daten für Towerrun erhalten bleiben für die ganze Season", "eine
Season dauert ca. 6 Monate"); the coordinator, for him, chose to change only
the privacy policy and leave the terms as they are, so nobody is asked to
accept anything again (a new privacy policy is shown, not accepted). Under
Art. 17 GDPR this holds only because a deleted account is pseudonymised
there: § 7 says the Tower leaderboard drops the display name and tag by the
following day, after which the data hangs on a random identifier no account
resolves to, and names the legitimate interest (Art. 6(1)(f)) of everyone who
played against the echo in a fair, verifiable season. Baylee's Tower service
withdraws the names with a daily check of the accounts it lists against
Central's award ingestion, which answers "account gone" for a deleted one.
§ 3 gains an item for Tower Echoes (runs, duels and records, the pre-duel
state other players meet as an echo, the consent, the best expedition, the
names on publication only, the medals reported to Central), § 6 says what
the duel's gateway and the other players receive, § 7 how long. The
website's privacy section "tower" described the earlier Central expedition,
which is not offered, and now describes Tower Echoes in its eleven
languages, the nine beside German and English machine translations. The
deletion at a season's end must exist before the first season ends. Written
by the implementing agent; the owner's review of the German sentences is
still to come.

**Privacy policy 2026-12-02: backups to Google Drive.** The owner decided
on 25.11.2026 that the server's databases are backed up, encrypted on the
server with restic, to a Google Drive of his own private Google account at
Google Ireland Limited, without a processing agreement (the private
repository `AceVik/baylee-backup`, Baylee's `docs/privacy.md` §"Backups").
On 02.12.2026 he had the program's Google sign-in brand-verified, which asks
the privacy policy to say how the program uses Google user data. So § 6
gains a recipient "Sicherungen"/"Backups" (Google Ireland, encrypted before
upload, the key with the operator only, never sessions, logs or games in
progress, 14 days hourly and 12 months nightly, drive.file only, the Google
API Services User Data Policy with Limited Use, Art. 6(1)(f) GDPR), and the
transfer paragraph names Google's data centres outside the EEA under the
EU-US Data Privacy Framework. The website's privacy page gains the section
"backups" and a sentence in "recipients", and the security page a band
"Baylee Backup", which the consent screen names as the program's homepage,
in eleven languages, the nine beside German and English machine
translations. A new privacy policy is shown, not accepted. Written by the
implementing agent; the owner's review of the German sentences is still to
come; the version is to be deployed once he has read them and the first
backup to Google Drive has run, since every statement must hold for the
deployed service.
