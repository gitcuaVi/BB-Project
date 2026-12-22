// Keyboard shortcuts for the actions an operator needs mid-live. They work only while the Studio
// window has focus and press the real button, so its availability and confirmation still apply.
const feedback = document.querySelector("#round-control-feedback");
const shortcuts = new Map([
  ["Digit1", "prepare"],
  ["Digit2", "start"],
  ["Digit3", "close"],
  ["Digit4", "skip"],
  ["Digit5", "replay_voice"],
  ["Digit6", "cancel_voice"],
  ["KeyM", "mute"],
].map(([code, action]) => [code, document.querySelector(`#round-control-${action}`)]));

document.addEventListener("keydown", (event) => {
  // AltGr arrives as Ctrl+Alt on Windows, so Alt must not match.
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
  const button = shortcuts.get(event.code.replace("Numpad", "Digit"));
  if (button === undefined) return;
  event.preventDefault();
  // Holding the keys must not run the next step of the round by itself.
  if (event.repeat) return;
  if (button.disabled) {
    feedback.textContent = `Chưa thể dùng: ${button.textContent}.`;
    feedback.hidden = false;
    return;
  }
  button.click();
});
