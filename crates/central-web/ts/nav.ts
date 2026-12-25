// Going from page to page without loading the document anew: a link to
// another page of the site is fetched, and the page's own part of the
// document (its head's words, its body) takes the place of the one on
// screen. The style sheet, the fonts, the scripts and the WebAssembly stay
// as they are, so the next page is there as fast as its HTML. Every page is
// still a complete document at its own address: a first visit, a search
// engine, a browser without script or without what this needs, and every
// case below that is not plainly safe get that document from the server,
// as before.
interface NavState {
  readonly page?: string;
  readonly top?: number;
}

interface FetchedPage {
  readonly doc: Document;
  readonly url: URL;
}

const root = document.documentElement;
const PAGE = /^\/([a-z]{2}(?:-[a-z]+)?)(?:\/(.*))?$/;
const OWN = [
  'meta[name="description"]',
  'meta[name="robots"]',
  'link[rel="canonical"]',
  'link[rel="alternate"]',
  'meta[property^="og:"]',
  'meta[name^="twitter:"]',
].join(",");
const DATA = 'script[type="application/ld+json"]';
const key = (url: URL | Location): string => url.pathname + url.search;
const chat = (path: string): boolean => /^\/[a-z]{2}(?:-[a-z]+)?\/account\/chat(\/|$)/.test(path);

const SCRIPT = /^\/assets\/[A-Za-z0-9._-]+\.js$/;
const ours = (address: string): string => {
  if (!SCRIPT.test(address)) throw new TypeError("not a script of this site");
  return address;
};
let parse: ((text: string) => Document) | null = null;
let vouch: (address: string) => string = ours;
try {
  const types = window.trustedTypes;
  if (types?.createPolicy) {
    const policy = types.createPolicy("baylee-nav", { createHTML: (htmlText) => htmlText, createScriptURL: ours });
    parse = (htmlText: string): Document =>
      new DOMParser().parseFromString(policy.createHTML(htmlText) as unknown as string, "text/html");
    vouch = (address: string): string => policy.createScriptURL(address) as unknown as string;
  } else {
    parse = (htmlText: string): Document => new DOMParser().parseFromString(htmlText, "text/html");
  }
} catch {
  // a policy the page may not make: every link loads its document
}

function reach(link: Element | null): URL | null {
  if (!(link instanceof HTMLAnchorElement) || link.origin !== location.origin) return null;
  if (link.hasAttribute("download") || (link.target !== "" && link.target !== "_self")) return null;
  const to = PAGE.exec(link.pathname);
  const from = PAGE.exec(location.pathname);
  if (!to || !from || to[1] !== from[1]) return null;
  if (chat(link.pathname) || chat(location.pathname)) return null;
  return new URL(link.href);
}

const KEEP = 20_000;
const held = new Map<string, { readonly at: number; readonly page: Promise<FetchedPage | null> }>();
function fetched(url: URL): Promise<FetchedPage | null> {
  const parser = parse;
  if (!parser) return Promise.resolve(null);
  const name = key(url);
  const have = held.get(name);
  if (have && Date.now() - have.at < KEEP) return have.page;
  const page = fetch(url.origin + name, { credentials: "same-origin", headers: { accept: "text/html" } })
    .then(async (response) => {
      const kind = response.headers.get("content-type") ?? "";
      if (!response.ok || !kind.startsWith("text/html")) return null;
      const landed = new URL(response.url);
      if (landed.origin !== location.origin) return null;
      return { doc: parser(await response.text()), url: landed };
    })
    .catch(() => null);
  held.set(name, { at: Date.now(), page });
  if (held.size > 8) {
    const oldest = held.keys().next().value;
    if (oldest !== undefined) held.delete(oldest);
  }
  return page;
}

const sparing = (): boolean => navigator.connection?.saveData === true;
let warming = 0;
const warm = (target: EventTarget | null, wait: number): void => {
  clearTimeout(warming);
  const link = target instanceof Element ? target.closest("a[href]") : null;
  const url = link ? reach(link) : null;
  if (!url || key(url) === key(location) || sparing()) return;
  warming = window.setTimeout(() => void fetched(url), wait);
};

// A page's style sheets in their order: the site's own, which every page
// has, and those of the page's own parts (`Page::sheets`).
const sheets = (doc: Document): HTMLLinkElement[] => [
  ...doc.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]'),
];
const address = (link: HTMLLinkElement): string => link.getAttribute("href") ?? "";
const sheet = (doc: Document): string => sheets(doc).map(address)[0] ?? "";
const SHEET = /^\/assets\/[A-Za-z0-9._-]+\.css$/;
const modules = (doc: Document): string[] =>
  [...doc.querySelectorAll('script[type="module"][src]')].map((script) => script.getAttribute("src") ?? "");
const islands = (doc: Document): string => modules(doc).find((src) => /islands\.[^/]*js$/.test(src)) ?? "";

function fits(doc: Document): boolean {
  if (!doc.getElementById("main") || doc.documentElement.lang !== root.lang) return false;
  if (sheet(doc) !== sheet(document)) return false;
  const [mine, theirs] = [islands(document), islands(doc)];
  return mine === "" || theirs === "" || mine === theirs;
}

// The next page's own style sheets, each at its place in the order, before
// that page is shown: its first frame is styled. False when one of them is
// not the site's or does not come; the page is then loaded as a document.
async function dress(doc: Document): Promise<boolean> {
  const coming: Promise<boolean>[] = [];
  let before: Element | null = null;
  for (const theirs of sheets(doc)) {
    const href = address(theirs);
    if (!SHEET.test(href)) return false;
    let mine = sheets(document).find((link) => address(link) === href);
    if (!mine) {
      mine = document.createElement("link");
      mine.rel = "stylesheet";
      mine.integrity = theirs.integrity;
      mine.setAttribute("href", href);
      if (before) before.after(mine);
      else document.head.append(mine);
    }
    if (!mine.sheet) {
      const link = mine;
      coming.push(
        new Promise((done) => {
          link.addEventListener("load", () => done(true), { once: true });
          link.addEventListener("error", () => done(false), { once: true });
        }),
      );
    }
    before = mine;
  }
  return (await Promise.all(coming)).every(Boolean);
}

let shown = key(location);
let turn = 0;
let said: HTMLParagraphElement | null = null;

function say(words: string): void {
  if (!said?.isConnected) {
    said = document.createElement("p");
    said.className = "visually-hidden";
    said.setAttribute("role", "status");
    document.body.append(said);
  }
  said.textContent = words;
}

// An island that asked to stay (`data-keep`, which it sets on itself once it
// runs) goes on into the next page where that page has the same island: it
// takes the place of the one the server rendered, as it stands, with what it
// read and what was typed in it. The island hears of the new address by
// `baylee:page` and shows what belongs there. So the administration's pages
// follow one another without being read and drawn from nothing each time.
function stay(next: DocumentFragment): void {
  for (const live of document.body.querySelectorAll<HTMLElement>("leptos-island[data-keep][data-hydrated]")) {
    const name = live.dataset.component ?? "";
    const fresh = [...next.querySelectorAll<HTMLElement>("leptos-island:not([data-hydrated])")].find(
      (island) => island.dataset.component === name,
    );
    fresh?.replaceWith(live);
  }
}

// One of the site's module scripts, by its address and integrity value.
function start(src: string, integrity: string): void {
  try {
    const mine = document.createElement("script");
    mine.type = "module";
    mine.integrity = integrity;
    mine.src = vouch(src);
    document.head.append(mine);
  } catch {
    // not one of the site's scripts: the page stands without it
  }
}

function place(doc: Document): void {
  document.dispatchEvent(new Event("baylee:leave"));
  const worn = new Set(sheets(doc).map(address));
  for (const old of sheets(document)) if (!worn.has(address(old))) old.remove();
  document.title = doc.title;
  for (const old of document.head.querySelectorAll(`${OWN},${DATA}`)) old.remove();
  for (const fresh of doc.head.querySelectorAll(OWN)) document.head.append(document.importNode(fresh, true));
  const form = doc.documentElement.dataset.auth;
  if (form) root.dataset.auth = form;
  else delete root.dataset.auth;
  root.dataset.swapped = "";
  const next = document.createDocumentFragment();
  next.append(...[...doc.body.childNodes].map((node) => document.importNode(node, true)));
  stay(next);
  document.body.replaceChildren(next);
  const have = new Set(modules(document));
  for (const script of doc.querySelectorAll('script[type="module"][src]')) {
    const src = script.getAttribute("src") ?? "";
    if (!have.has(src)) start(src, script.getAttribute("integrity") ?? "");
  }
}

// The renderer of badges and frames is by far the largest script, and most
// pages show neither. It comes with the first canvas that asks for it: an
// island may draw one on any page (the bar's picture of a ranked player).
const RANKS = "canvas[data-rank-kind], canvas[data-card-finish]";
function badges(): boolean {
  if (modules(document).some((src) => /\/badges\.[^/]*js$/.test(src))) return true;
  const told = document.querySelector('meta[name="baylee-badges"]')?.getAttribute("content") ?? "";
  const [src, integrity] = told.split(" ");
  if (!src) return true;
  if (!document.querySelector(RANKS)) return false;
  start(src, integrity ?? "");
  return true;
}
if (!badges()) {
  const waiting = new MutationObserver(() => {
    if (badges()) waiting.disconnect();
  });
  waiting.observe(root, { childList: true, subtree: true });
}

// Whether somebody on this page still has something typed that would go with
// it. The next page is then loaded as a document, and the browser asks first.
const typed = (): boolean => !document.dispatchEvent(new Event("baylee:leaving", { bubbles: true, cancelable: true }));

function settle(url: URL, top?: number): void {
  const mark = url.hash.length > 1 ? document.getElementById(decodeURIComponent(url.hash.slice(1))) : null;
  if (mark && top === undefined) mark.scrollIntoView();
  else scrollTo({ top: top ?? 0, behavior: "instant" });
  document.getElementById("main")?.focus({ preventScroll: true });
  say(document.title);
}

async function go(url: URL, { push, top }: { push: boolean; top?: number }): Promise<void> {
  const mine = ++turn;
  const slow = window.setTimeout(() => {
    root.dataset.loading = "";
  }, 60);
  const page = parse ? await fetched(url) : null;
  clearTimeout(slow);
  if (mine !== turn) return;
  delete root.dataset.loading;
  held.delete(key(url));
  if (!page || !fits(page.doc) || !(await dress(page.doc))) {
    if (push) location.assign(url.href);
    else location.reload();
    return;
  }
  if (mine !== turn) return;
  const landed = page.url;
  landed.hash = url.hash;
  const apply = (): void => {
    if (push) {
      history.replaceState({ ...(history.state as Record<string, unknown> | null), page: shown, top: scrollY }, "");
      history.pushState({ page: key(landed) }, "", landed.href);
    }
    place(page.doc);
    shown = key(landed);
    settle(landed, top);
    // it bubbles: an island that stayed listens at the window
    document.dispatchEvent(new Event("baylee:page", { bubbles: true }));
  };
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (typeof document.startViewTransition === "function" && !calm) {
    await document.startViewTransition(apply).updateCallbackDone.catch(() => {});
  } else {
    apply();
  }
}

if (parse && typeof history.pushState === "function") {
  history.scrollRestoration = "manual";
  const initialState = history.state as NavState | null;
  const stood = initialState?.top;
  if (typeof stood === "number" && stood > 0) scrollTo({ top: stood, behavior: "instant" });
  history.replaceState({ ...(history.state as Record<string, unknown> | null), page: shown }, "");
  addEventListener("pagehide", () => {
    history.replaceState({ ...(history.state as Record<string, unknown> | null), page: shown, top: scrollY }, "");
  });

  document.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
    const url = reach(link);
    if (!url) return;
    if (key(url) === key(location)) {
      if (url.hash) return;
      event.preventDefault();
      scrollTo({ top: 0 });
      return;
    }
    if (typed()) return;
    event.preventDefault();
    void go(url, { push: true });
  });

  addEventListener("popstate", () => {
    const currentState = history.state as NavState | null;
    const want = currentState?.page ?? key(location);
    if (want === shown) return;
    let url: URL | null = null;
    try {
      url = typeof want === "string" ? new URL(want + location.hash, location.origin) : null;
    } catch {
      // not an address
    }
    if (!url || url.origin !== location.origin || !PAGE.test(url.pathname) || chat(url.pathname) || chat(location.pathname) || typed()) {
      location.reload();
      return;
    }
    void go(url, { push: false, top: currentState?.top ?? 0 });
  });

  document.addEventListener("pointerover", (event) => warm(event.target, 70));
  document.addEventListener("focusin", (event) => warm(event.target, 70));
  document.addEventListener("touchstart", (event) => warm(event.target, 0), { passive: true });
}
