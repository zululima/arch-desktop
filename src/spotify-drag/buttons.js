// SPDX-License-Identifier: AGPL-3.0-or-later
// Runs in Spotify's page. A click reaches lib.rs as a console message, the one
// way out of the page that needs nothing from Spotify.
(maximised) => {
  const id = "spotify-drag-buttons";
  let bar = document.getElementById(id);
  if (!bar) {
    // The mini player is a page of its own, with neither of these.
    if (!document.querySelector("#global-nav-bar, .body-drag-top")) return;

    // 45 px a button and the 16 px gap are what Spotify leaves for them on Windows.
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(`
      #${id} { position: fixed; inset-block-start: 0; inset-inline-end: 0; z-index: 2147483647;
        display: flex; height: 45px; -webkit-app-region: no-drag; }
      :root:has(#global-nav-bar) #${id} { height: 64px; }
      :root.fullscreen #${id} { display: none; }
      #global-nav-bar > :last-child { margin-inline-end: 143px; }
      #${id} button { display: grid; place-items: center; width: 45px; padding: 0; border: 0;
        border-radius: 0; background: none; color: #b3b3b3; cursor: default; }
      #${id} .hover { background: #ffffff1a; color: #fff; }
      #${id} button:active { background: #ffffff33; }
      #${id} .hover:last-child { background: #e81123; }
      #${id} button:last-child:active { background: #e81123b3; }
      #${id} path { fill: none; stroke: currentColor; }
      #${id}:not(.maximised) .restore, #${id}.maximised .maximise { display: none; }
    `);
    document.adoptedStyleSheets.push(sheet);

    bar = document.createElement("div");
    bar.id = id;
    const add = (action, label, paths) => {
      const button = document.createElement("button");
      button.type = "button";
      button.tabIndex = -1;
      button.ariaLabel = label;
      const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      svg.setAttribute("width", 10);
      svg.setAttribute("height", 10);
      for (const [name, d] of Object.entries(paths)) {
        const path = document.createElementNS(svg.namespaceURI, "path");
        path.setAttribute("class", name);
        path.setAttribute("d", d);
        svg.append(path);
      }
      button.append(svg);
      button.addEventListener("mousedown", (event) => event.preventDefault());
      button.addEventListener("mousemove", () => button.classList.add("hover"));
      button.addEventListener("mouseleave", () => button.classList.remove("hover"));
      button.addEventListener("click", () => {
        // A minimised window hears of no pointer leaving it, so :hover would stay on.
        button.classList.remove("hover");
        console.debug(`spotify-drag ${action}`);
      });
      bar.append(button);
    };
    add("minimise", "Minimize", { line: "M0 5.5h10" });
    add("maximise", "Maximize", {
      maximise: "M.5.5h9v9h-9z",
      restore: "M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2",
    });
    add("close", "Close", { cross: "M0 0l10 10M10 0L0 10" });
    document.body.append(bar);
    addEventListener("resize", () => console.debug("spotify-drag resized"));
  }
  bar.classList.toggle("maximised", maximised);
}
