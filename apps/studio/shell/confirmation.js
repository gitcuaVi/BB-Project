// Asks before something that cannot be undone. Everything behind the dialog is inert while it is open.
const dialog = document.querySelector("#confirmation");
const question = document.querySelector("#confirmation-question");
const consequence = document.querySelector("#confirmation-consequence");
const keep = document.querySelector("#confirmation-keep");
const proceed = document.querySelector("#confirmation-proceed");
const PROCEED = "proceed";

/** Resolves to true only when the button that names the action was pressed; Escape and "back" keep things as they are. */
window.askConfirmation = (request) => {
  if (dialog.open) return Promise.resolve(false);
  question.textContent = request.question;
  consequence.textContent = request.consequence;
  proceed.textContent = request.action;
  // Escape closes without a value, so the answer to the previous question must not be left behind.
  dialog.returnValue = "";
  const answer = new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue === PROCEED), { once: true });
  });
  dialog.showModal();
  return answer;
};

keep.addEventListener("click", () => dialog.close());
proceed.addEventListener("click", () => dialog.close(PROCEED));
