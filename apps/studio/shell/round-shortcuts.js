// Keyboard shortcuts for the actions an operator needs mid-live. They work only while the Studio
// window has focus and press the real button, so its availability and confirmation still apply.
const view = document.querySelector("#live-view");
const feedback = document.querySelector("#round-control-feedback");
const confirmation = document.querySelector("#confirmation");
const shortcuts = new Map([
  ["Digit1", "prepare"],
  ["Digit2", "start"],
  ["Digit3", "close"],
  ["Digit4", "skip"],
  ["Digit5", "replay_voice"],
  ["Digit6", "cancel_voice"],
  ["KeyM", "mute"],
].map(([code, action]) => [code, document.querySelector(`#round-control-${action}`)]));
let watcher = null;

function explain(button) {
  const explanation = `Chưa thể dùng: ${button.textContent}.`;
  feedback.textContent = explanation;
  feedback.hidden = false;
  feedback.scrollIntoView({ block: "nearest" });
  // "Not yet" would be wrong beside a key that has lit up since.
  watcher?.disconnect();
  watcher = new MutationObserver(() => {
    if (button.disabled) return;
    watcher.disconnect();
    if (feedback.textContent === explanation) feedback.hidden = true;
  });
  watcher.observe(button, { attributeFilter: ["disabled"] });
}

document.addEventListener("keydown", (event) => {
  // AltGr arrives as Ctrl+Alt on Windows, so Alt must not match.
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
  const button = shortcuts.get(event.code.replace("Numpad", "Digit"));
  if (button === undefined) return;
  event.preventDefault();
  // Holding the keys must not run the next step of the round by itself.
  if (event.repeat) return;
  // A question is open: the page behind it is inert, and the shortcuts are part of that page.
  if (confirmation.open) return;
  // The keys work on every screen, but their result shows on the control screen only.
  if (view.hidden) window.location.hash = "#round-control-status";
  if (button.disabled) explain(button);
  else button.click();
});
