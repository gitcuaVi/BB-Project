// Repeats the status lines that matter during a live beside every screen, so trouble on a screen that
// is not open still shows. Each panel stays the only owner of its text and tone.
const announcement = document.querySelector("#overview-announcement");
const TROUBLE = "bad";

function mirror(item) {
  const source = document.querySelector(`#${item.dataset.mirrors}`);
  const panel = source.closest("section");
  const [link, name, text] = ["a", "b", "span"].map((part) => item.querySelector(part));
  let shownTone = null;

  function show() {
    const tone = source.dataset.tone ?? "idle";
    const isQuiet = tone === "good" || tone === "idle";
    item.hidden = panel.hidden || (item.dataset.only === "trouble" && isQuiet);
    link.dataset.tone = tone;
    text.textContent = source.textContent || (item.dataset.empty ?? "");
    text.title = text.textContent; // the column shows only as much as fits on its line
    // A hidden live region is silent, so trouble that starts or ends there is read out from here.
    const isNews = shownTone !== null && tone !== shownTone && [tone, shownTone].includes(TROUBLE);
    if (isNews && source.closest(".view").hidden) announcement.textContent = `${name.textContent}: ${text.textContent}`;
    shownTone = tone;
  }

  const observer = new MutationObserver(show);
  observer.observe(source, { attributes: true, attributeFilter: ["data-tone"], childList: true, characterData: true, subtree: true });
  observer.observe(panel, { attributes: true, attributeFilter: ["hidden"] });
  show();
}

for (const item of document.querySelectorAll("[data-mirrors]")) mirror(item);
