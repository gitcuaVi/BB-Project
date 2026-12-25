// One screen shows at a time. The address hash names any element and the screen that holds it opens,
// so links, the skip link and the Back key work without knowing which panel is on which screen.
const views = [...document.querySelectorAll(".view")];
const links = [...document.querySelectorAll("nav a")];

const targetOf = (hash) => document.getElementById(hash.slice(1));
const viewOf = (hash) => targetOf(hash)?.closest(".view") ?? null;

function openView(shown) {
  for (const view of views) view.hidden = view !== shown;
  for (const link of links) {
    if (viewOf(link.hash) === shown) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
}

window.addEventListener("hashchange", () => {
  const target = targetOf(window.location.hash);
  openView(viewOf(window.location.hash) ?? views[0]);
  if (target === null) return;
  if (!target.hasAttribute("tabindex")) target.setAttribute("tabindex", "-1");
  target.focus({ preventScroll: true });
  // A status line has its title and its answers above it, so the panel shows from the heading down.
  (target.closest(".panel")?.querySelector("h2") ?? target).scrollIntoView();
});

openView(viewOf(window.location.hash) ?? views[0]);
