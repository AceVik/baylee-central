# The website security page · review

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Review (three passes, by the implementing agent; not an independent audit)

Design pass: every sentence was written from the table above, not the other
way round. Three traps were looked for on purpose. "Never": the legacy
gateway accounts (A8) are an exception in the client, so the sign-in section
says "in none of them" about OPAQUE's messages and names the exception in its
own note; the website itself refuses such accounts (A9). Memory: the browser
and the client differ, and what the browser cannot promise (B6, B8) is said in
the section, not in a footnote. Pairing: built and tested in Central and the
client library, but usable from neither this website nor a released client
(D11), so the section says so in one removable sentence.

Implementation pass: no `style` attribute and no script on the page
(`crates/central-web-server/tests/pages.rs` checks every listed page);
positions are SVG attributes, movement is classes; every word is a message in
both languages; external links only through `rich`, which adds the tab and
`rel`; no new dependency. The words the page must not use are refused by
`no_promises` in every language's file.

Adversarial pass: each sentence with "only", "never", "cannot" or "nobody"
was read against its source for a counterexample. Findings that changed the
text: Central does see the client's public key in pairing, so the page says
Central "cannot make one of its own" because of the secret, not because the
key is hidden (D7); the browser keeps the chat keys, so "nothing stays" would
be false and step 4 shows what stays (B7); a session cookie is "a cookie the
page itself cannot read", not "no cookie" (A4); the FAQ sentence points to
"the one exception" (F1).

## Verified on 2026-11-11

- `cargo test -p central-web -p central-web-server -p xtask --all-targets
  --all-features`, clippy `-D warnings` for the same crates, `cargo fmt --all
  -- --check`, `cargo xtask policy`, `cargo xtask site`.
- `crates/central-web/browser/e2e-site/security.spec.ts` (20 tests: desktop and phone; both
  languages and both colour schemes with axe-core for WCAG 2.2 A/AA and the
  44 px target check; the keyboard; reduced motion; no sentence in a
  diagram; 320 to 2560 px without sideways scrolling; the three links to the
  page), against a `central-web` on a port of its own with the synthetic
  data of `crates/central-web-server/tests/data`.
- Looked at in Chromium, dark and light, at 1440, 768, 390 and 320 px, and
  at rest with reduced motion.

## Not verified

- No lawyer has read the page; it makes no statement about legal
  compliance and should not start to.
- No independent cryptographer has reviewed the protocols or this page (E3).
- The deadline of the legacy exception (A8) is not a date on the page: the
  sources name a deadline, not its day.
- The claims about the client (B9, B10, E6) were read in the game
  repository's sources on 2026-11-11, not tested against a released client.
- RFC section numbers in A11 are from the published RFC, not re-read line by
  line for this page.
- Only Chromium rendered the page; Firefox and Safari were not tried. The
  stylesheet uses nothing newer than `transform-box` and custom properties
  inside keyframes.
- No screen reader was run; the structure was checked with axe-core and by
  reading the accessibility tree's roles and names in the tests.
- The words exist in English and German. A new language has to add its own
  words to the list in `no_promises`.
