// GENERATED from crates/central-web/ts/boot.ts via TypeScript 7.1 — do not edit directly.
"use strict";
(() => {
    "use strict";
    const root = document.documentElement;
    // A gateway's page sends the browser to `/authorize#gateway=…&challenge=…&state=…`
    // to sign in (docs/accounts/pairing.md, "Signing in at a gateway from the browser"), and
    // Baylee's own page to `/authorize-page?request=…#key=…&challenge=…&state=…`
    // (docs/accounts/page-sign-in.md).
    // The fragment leaves the address here, in the first script the page runs: before
    // anything else of the page is there that could read, log or pass on an address.
    // It is kept for this tab alone, unread, until the page's island (`authorize.rs`, `authorize_page.rs`)
    // checks it; signing in first leads to other pages and back. One that is too long
    // to be a request is kept as none, so an older one never stands in for it.
    //
    // The request is the one this page was opened with, and the newest opening is the one
    // that counts. What comes by a move within the page or by loading it again is kept as
    // nothing but the note that it came: the page then says so and passes nothing on. The
    // browser keeps the address of the navigation that opened the page, and a gateway's
    // fragment must be that one's; the game's page brings a mark of its fragment in the
    // query, which the island compares. Beside the request stands where the browser came
    // from: the page that names itself, and for a gateway's also which site it was, as the
    // server heard it (`central-web-server`, `Server-Timing`).
    const PAGE = "authorize-page";
    const opening = () => performance.getEntriesByType?.("navigation")[0];
    const openedWith = (asked) => {
        const entry = opening();
        // Every browser that can run the client keeps this note. Another one has no word on it.
        if (!entry)
            return true;
        try {
            return entry.type === "navigate" && new URL(entry.name).hash === asked;
        }
        catch {
            return true;
        }
    };
    const cameFrom = () => {
        try {
            return new URL(document.referrer).origin;
        }
        catch {
            return "";
        }
    };
    const takeRequest = (moved) => {
        const [, lang, page] = /^\/(?:([A-Za-z-]+)\/)?(authorize|authorize-page)\/?$/.exec(location.pathname) ?? [];
        if (page === undefined)
            return false;
        const key = `baylee-${page}`;
        const asked = location.hash;
        const brought = location.href.indexOf("#") >= 0;
        const mark = new URLSearchParams(location.search).get("request") ?? "";
        // `/authorize` answers in the visitor's language: from here on its address says which.
        const path = lang === undefined ? `/${root.lang.toLowerCase()}/${page}` : location.pathname;
        if (brought || lang === undefined)
            history.replaceState(history.state, "", page === PAGE ? path : path + location.search);
        // An anchor of the page's own, as "skip to the content" is, asks for nothing.
        if (!brought || (moved && document.getElementById(asked.slice(1))))
            return false;
        const at = Date.now();
        const taken = !moved && (page === PAGE || openedWith(asked));
        const beside = page === PAGE ? { mark: mark.slice(0, 64) } : { came: opening()?.serverTiming?.find((said) => said.name === "came")?.description ?? "" };
        try {
            sessionStorage.setItem(key, JSON.stringify(taken ? { at, asked: asked.length <= 1024 ? asked : "#", from: cameFrom(), ...beside } : { at, changed: true }));
        }
        catch {
            // No storage for this site: the page says that the link does not work.
        }
        return true;
    };
    takeRequest(false);
    // Whatever comes into the address of the page already open: it begins again and says so.
    window.addEventListener("hashchange", () => {
        if (takeRequest(true))
            location.reload();
    });
    const KEY = "baylee-site-theme";
    const read = (key) => {
        try {
            return localStorage.getItem(key);
        }
        catch {
            return null;
        }
    };
    const stored = read(KEY);
    if (stored === "light" || stored === "dark")
        root.dataset.theme = stored;
    const NAV_KEY = "baylee-nav-collapsed";
    if (read(NAV_KEY) === "1")
        root.dataset.navCollapsed = "";
    const syncNavToggle = () => {
        const collapsed = "navCollapsed" in root.dataset;
        for (const button of document.querySelectorAll("[data-nav-toggle]")) {
            const text = collapsed ? button.dataset.expand : button.dataset.collapse;
            button.setAttribute("aria-expanded", collapsed ? "false" : "true");
            if (text) {
                button.setAttribute("aria-label", text);
                button.setAttribute("title", text);
            }
        }
    };
    const light = matchMedia("(prefers-color-scheme: light)");
    const device = () => (light.matches ? "light" : "dark");
    const shown = () => root.dataset.theme ?? device();
    const label = (button) => {
        const name = shown();
        button.dataset.state = name;
        button.setAttribute("aria-label", button.dataset[name] ?? name);
    };
    const relabel = () => {
        for (const button of document.querySelectorAll("[data-theme-switch]"))
            label(button);
    };
    light.addEventListener("change", relabel);
    const turn = (event) => {
        const next = shown() === "dark" ? "light" : "dark";
        const follow = next === device();
        try {
            if (follow)
                localStorage.removeItem(KEY);
            else
                localStorage.setItem(KEY, next);
        }
        catch {
            // Private windows may refuse storage; the choice then lasts this page.
        }
        const pressed = event.currentTarget instanceof HTMLElement ? event.currentTarget : null;
        const apply = () => {
            if (follow)
                delete root.dataset.theme;
            else
                root.dataset.theme = next;
            relabel();
        };
        if (pressed && typeof document.startViewTransition === "function" && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
            const box = pressed.getBoundingClientRect();
            root.style.setProperty("--switch-x", `${box.left + box.width / 2}px`);
            root.style.setProperty("--switch-y", `${box.top + box.height / 2}px`);
            root.dataset.switching = "";
            const vt = document.startViewTransition(apply);
            vt.ready.catch(() => { });
            vt.finished
                .catch(() => { })
                .finally(() => {
                delete root.dataset.switching;
            });
        }
        else {
            apply();
        }
        pressed?.focus();
    };
    const REFRESH_GRACE_MS = (3 * 86400 - 900) * 1000;
    const signedIn = () => {
        try {
            const session = JSON.parse(read("baylee-central-session") ?? "null");
            return typeof session?.expiresAt === "number" && session.expiresAt * 1000 + REFRESH_GRACE_MS > Date.now();
        }
        catch {
            return false;
        }
    };
    // Which rubrics the navigation shows on the administration's pages
    // (`html[data-admin]`, app.css) before Central has said who is signed in:
    // the administration's island noted it ("baylee-central-admin") and
    // corrects it. It opens nothing; Central decides every read.
    if (signedIn() && read("baylee-central-admin") === "1")
        root.dataset.admin = "";
    if (!signedIn()) {
        try {
            if (typeof indexedDB.databases === "function") {
                indexedDB
                    .databases()
                    .then((all) => {
                    if (all.some((db) => db.name === "baylee-chat"))
                        indexedDB.deleteDatabase("baylee-chat");
                })
                    .catch(() => { });
            }
            else {
                indexedDB.deleteDatabase("baylee-chat");
            }
            localStorage.removeItem("baylee-central-own");
            localStorage.removeItem("baylee-central-admin");
            sessionStorage.removeItem("baylee-central-own-picture");
        }
        catch {
            // no storage here, nothing kept
        }
    }
    const own = () => {
        try {
            const held = JSON.parse(read("baylee-central-own") ?? "null");
            const session = read("baylee-central-session");
            return held && typeof held === "object" && session !== null && held.of === session ? held : null;
        }
        catch {
            return null;
        }
    };
    const ownFace = (link, held) => {
        const face = document.createElement("span");
        face.className = "nav-face";
        face.setAttribute("aria-hidden", "true");
        if (typeof held?.key === "string" && /^[0-9a-f]{32}$/.test(held.key)) {
            const base = `/api/v1/pictures/${held.key}`;
            const picture = document.createElement("picture");
            if (held.moving) {
                const moving = document.createElement("source");
                moving.type = "image/avif";
                moving.media = "(prefers-reduced-motion: no-preference)";
                moving.srcset = `${base}.sequence.avif`;
                picture.append(moving);
            }
            const still = document.createElement("source");
            still.type = "image/avif";
            still.srcset = `${base}.avif`;
            const image = document.createElement("img");
            image.src = `${base}.png`;
            image.alt = "";
            image.width = 24;
            image.height = 24;
            image.decoding = "async";
            picture.append(still, image);
            face.append(picture);
        }
        else {
            face.dataset.none = "";
        }
        if (held?.rank && typeof held.rank.tier === "number") {
            const tier = Math.max(0, Math.min(11, Number(held.rank.tier) || 0));
            const scaleCls = tier <= 1
                ? "rank-scale-p"
                : tier <= 4
                    ? "rank-scale-i"
                    : tier <= 7
                        ? "rank-scale-g"
                        : tier <= 10
                            ? "rank-scale-m"
                            : "rank-scale-u";
            face.classList.add("has-rank", scaleCls);
            const frame = document.createElement("canvas");
            frame.className = "rank-frame-overlay";
            frame.width = 48;
            frame.height = 48;
            frame.dataset.rankKind = "frame";
            frame.dataset.rankTier = String(tier);
            frame.dataset.rankDiv = String(Number(held.rank.div) || 0);
            frame.dataset.rankPodium = String(Number(held.rank.podium) || 0);
            frame.dataset.rankTrack = "0";
            face.append(frame);
        }
        link.prepend(face);
    };
    const account = () => {
        const live = signedIn();
        const held = live ? own() : null;
        for (const link of document.querySelectorAll("a[data-account-href]")) {
            link.querySelector(".nav-face")?.remove();
            if (!live)
                continue;
            link.href = link.dataset.accountHref ?? "";
            const text = link.querySelector(":scope > span");
            if (text) {
                const tagStr = typeof held?.tag === "string" ? held.tag : "";
                const named = typeof held?.name === "string" && held.name !== "" && /^[0-9a-f]{4,8}$/.test(tagStr);
                if (named && typeof held?.name === "string") {
                    const whose = document.createElement("span");
                    whose.className = "visually-hidden";
                    whose.textContent = `${link.dataset.account ?? ""}: `;
                    const name = document.createElement("bdi");
                    name.className = "nav-name";
                    name.textContent = held.name;
                    const tag = document.createElement("span");
                    tag.className = "nav-tag";
                    tag.textContent = `#${tagStr}`;
                    text.replaceChildren(whose, name, tag);
                    text.translate = false;
                }
                else {
                    text.textContent = link.dataset.account ?? "";
                    text.translate = true;
                }
            }
            ownFace(link, held);
        }
        window.dispatchEvent(new Event("baylee:badges"));
    };
    window.addEventListener("baylee:own", account);
    const ready = () => {
        for (const button of document.querySelectorAll("[data-theme-switch]")) {
            button.hidden = false;
            label(button);
            button.addEventListener("click", turn);
        }
        account();
        syncNavToggle();
        if (signedIn()) {
            for (const line of document.querySelectorAll("[data-signed-out]"))
                line.hidden = true;
        }
        const hero = document.querySelector(".hero");
        if (hero && typeof IntersectionObserver === "function") {
            new IntersectionObserver(([entry]) => {
                if (entry?.isIntersecting)
                    delete hero.dataset.away;
                else
                    hero.dataset.away = "";
            }).observe(hero);
        }
        if (window.isSecureContext && typeof navigator.clipboard?.writeText === "function") {
            let live = null;
            const say = (words) => {
                if (!live) {
                    live = document.createElement("p");
                    live.className = "visually-hidden";
                    live.setAttribute("role", "status");
                    document.body.append(live);
                }
                live.textContent = live.textContent === words ? `${words}\u00a0` : (words ?? "");
            };
            for (const button of document.querySelectorAll("button[data-copy]")) {
                let back = 0;
                const copyLabel = button.querySelector("span");
                const words = copyLabel?.textContent ?? "";
                button.hidden = false;
                button.addEventListener("click", () => {
                    navigator.clipboard.writeText(button.dataset.copy ?? "").then(() => {
                        button.dataset.copied = "";
                        if (copyLabel)
                            copyLabel.textContent = button.dataset.copiedLabel ?? words;
                        say(button.dataset.copiedSaid);
                        clearTimeout(back);
                        back = window.setTimeout(() => {
                            delete button.dataset.copied;
                            if (copyLabel)
                                copyLabel.textContent = words;
                        }, 1600);
                    }, () => say(button.dataset.copyFailed));
                });
            }
        }
        // What stands on the first screen is already there (home.css). A part
        // is asked where it stands only when its band reaches that screen:
        // asking one further down would lay its band out at once, which on the
        // start page waits until the band comes near (`content-visibility`).
        // The answer is read from the first frame's own layout, which a
        // `ResizeObserver` sees before that frame is painted. Asked here, the
        // page would be laid out once for this alone, before its first picture.
        const standing = new ResizeObserver(() => {
            standing.disconnect();
            const fold = window.innerHeight + 80;
            for (const part of document.querySelectorAll(".reveal, .band > .wrap > .eyebrow, .band > .wrap > h2, .share-bar")) {
                const band = part.closest(".band");
                if (band && band.getBoundingClientRect().top >= fold)
                    continue;
                if (part.getBoundingClientRect().top < fold)
                    part.dataset.seen = "";
            }
        });
        standing.observe(document.documentElement);
    };
    if (document.readyState === "loading")
        document.addEventListener("DOMContentLoaded", ready, { once: true });
    else
        ready();
    document.addEventListener("baylee:page", ready);
    if (!("command" in HTMLButtonElement.prototype)) {
        document.addEventListener("click", (event) => {
            const button = event.target instanceof Element ? event.target.closest("button[commandfor]") : null;
            const dialog = button ? document.getElementById(button.getAttribute("commandfor") ?? "") : null;
            if (!(dialog instanceof HTMLDialogElement))
                return;
            const command = button?.getAttribute("command");
            if (command === "show-modal" && !dialog.open)
                dialog.showModal();
            else if (command === "close")
                dialog.close();
        });
    }
    const calm = matchMedia("(prefers-reduced-motion: reduce)");
    const menus = () => document.querySelectorAll("details[data-menu][open]");
    const gone = (menu) => {
        if (!("closing" in menu.dataset))
            return;
        delete menu.dataset.closing;
        menu.open = false;
    };
    const close = (menu) => {
        if (!menu.open || "closing" in menu.dataset)
            return;
        if (calm.matches || !menu.querySelector(":scope > .menu")) {
            menu.open = false;
            return;
        }
        menu.dataset.closing = "";
        window.setTimeout(gone, 240, menu);
    };
    document.addEventListener("animationend", (event) => {
        const menu = event.target instanceof Element && event.target.matches(".menu") ? event.target.parentElement : null;
        if (menu instanceof HTMLDetailsElement)
            gone(menu);
    });
    document.addEventListener("toggle", (event) => {
        const opened = event.target;
        if (!(opened instanceof HTMLDetailsElement) || !opened.open || !opened.matches("[data-menu]"))
            return;
        for (const other of menus())
            if (other !== opened)
                close(other);
    }, true);
    document.addEventListener("click", (event) => {
        const summary = event.target instanceof Element ? event.target.closest("details[data-menu] > summary") : null;
        const menu = summary?.parentElement;
        if (!(menu instanceof HTMLDetailsElement) || !menu.open)
            return;
        event.preventDefault();
        close(menu);
    });
    document.addEventListener("pointerdown", (event) => {
        for (const menu of menus())
            if (!(event.target instanceof Node && menu.contains(event.target)))
                close(menu);
    });
    document.addEventListener("keydown", (event) => {
        if (event.key !== "Escape")
            return;
        for (const menu of menus()) {
            menu.querySelector("summary")?.focus();
            close(menu);
        }
    });
    document.addEventListener("focusout", (event) => {
        const menu = event.target instanceof Element ? event.target.closest("details[data-menu][open]") : null;
        if (menu && !(event.relatedTarget instanceof Node && menu.contains(event.relatedTarget)))
            close(menu);
    });
    const AUTH = /^\/([A-Za-z-]+)\/(signin|register|reset)\/?$/;
    const authDialog = (which) => {
        const dialog = which ? document.getElementById(`auth-${which}`) : null;
        return dialog instanceof HTMLDialogElement && typeof dialog.showModal === "function" ? dialog : null;
    };
    const shutAll = () => {
        for (const other of document.querySelectorAll("dialog.auth-dialog[open]")) {
            other.dataset.changing = "";
            other.close();
        }
    };
    // Server-rendered controls must not take a press until their own
    // island has attached the handler. Leave inputs open to early typing.
    function holdControls(scope, selector) {
        for (const control of scope.querySelectorAll(selector)) {
            if (!control.closest("leptos-island:not([data-hydrated])"))
                continue;
            control.dataset.awaitHydration = "";
            control.disabled = true;
        }
    }
    let beneath = document.title;
    const show = (dialog) => {
        shutAll();
        const nav = document.getElementById("nav");
        if (nav?.matches(":popover-open"))
            nav.hidePopover();
        const title = dialog.querySelector("h2")?.textContent;
        if (title)
            document.title = `${title} – Baylee`;
        holdControls(dialog, "button[type=submit]:enabled");
        dialog.showModal();
    };
    document.addEventListener("close", (event) => {
        const closed = event.target;
        if (!(closed instanceof HTMLDialogElement) || !closed.matches(".auth-dialog"))
            return;
        if ("changing" in closed.dataset) {
            delete closed.dataset.changing;
            return;
        }
        // close is queued. A new gateway may already own the same dialog.
        if (closed.open)
            return;
        if (closed.id === "auth-pair") {
            delete closed.dataset.origin;
            document.title = beneath;
            window.dispatchEvent(new Event("baylee:pair-close"));
            return;
        }
        const at = AUTH.exec(location.pathname);
        if (!at)
            return;
        document.title = beneath;
        const state = history.state;
        if (state?.auth === true)
            history.back();
        else
            location.replace(`/${at[1]}/`);
    }, true);
    const match = () => {
        const dialog = authDialog(AUTH.exec(location.pathname)?.[2]);
        if (dialog?.open)
            return;
        if (dialog) {
            show(dialog);
        }
        else if (document.querySelector("dialog.auth-dialog[open]")) {
            shutAll();
            document.title = beneath;
        }
    };
    const scrollActiveNav = () => {
        const active = document.querySelector(".frame-nav [aria-current]");
        const box = active?.closest(".frame-groups");
        if (active && box && box.scrollWidth > box.clientWidth) {
            active.scrollIntoView({ block: "nearest", inline: "center" });
        }
    };
    window.addEventListener("popstate", match);
    const syncPage = () => {
        holdControls(document, ".ladder-page button:enabled, .ladder-page select:enabled");
        match();
        scrollActiveNav();
        syncNavToggle();
    };
    document.addEventListener("baylee:page", () => {
        beneath = document.title;
        syncPage();
    });
    if (document.readyState === "loading")
        document.addEventListener("DOMContentLoaded", syncPage, { once: true });
    else
        syncPage();
    let pressed = null;
    document.addEventListener("pointerdown", (event) => {
        pressed = event.target;
    });
    document.addEventListener("click", (event) => {
        const target = event.target instanceof Element ? event.target : null;
        if (!target || event.defaultPrevented)
            return;
        const navToggle = target.closest("[data-nav-toggle]");
        if (navToggle) {
            const collapse = !("navCollapsed" in root.dataset);
            if (collapse)
                root.dataset.navCollapsed = "";
            else
                delete root.dataset.navCollapsed;
            try {
                if (collapse)
                    localStorage.setItem(NAV_KEY, "1");
                else
                    localStorage.removeItem(NAV_KEY);
            }
            catch {
                // Private windows may refuse storage; the choice then lasts this page.
            }
            syncNavToggle();
            return;
        }
        const shut = target.closest("[data-auth-close]");
        if (shut) {
            shut.closest("dialog")?.close();
            return;
        }
        if (target instanceof HTMLDialogElement && target.matches(".auth-dialog")) {
            if (pressed === target)
                target.close();
            return;
        }
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
            return;
        const gwOpen = target.closest("a[data-gw-open]");
        if (gwOpen instanceof HTMLAnchorElement && signedIn()) {
            const origin = gwOpen.dataset.gwOpen ?? "";
            const pairDialog = authDialog("pair");
            if (origin !== "" && pairDialog) {
                event.preventDefault();
                pairDialog.dataset.origin = origin;
                show(pairDialog);
                window.dispatchEvent(new Event("baylee:pair-open"));
                return;
            }
        }
        const link = target.closest("a[href]");
        if (!(link instanceof HTMLAnchorElement) || link.origin !== location.origin || link.target === "_blank")
            return;
        const dialog = authDialog(AUTH.exec(link.pathname)?.[2]);
        if (!dialog || link.search)
            return;
        event.preventDefault();
        const address = link.pathname + link.hash;
        const state = history.state;
        if (AUTH.test(location.pathname))
            history.replaceState(history.state, "", address);
        else
            history.pushState({ auth: true, page: state?.page ?? location.pathname + location.search }, "", address);
        show(dialog);
    });
    document.addEventListener("submit", (event) => {
        const island = event.target instanceof Element ? event.target.closest("leptos-island") : null;
        if (island && !("hydrated" in island.dataset))
            event.preventDefault();
    }, true);
})();
