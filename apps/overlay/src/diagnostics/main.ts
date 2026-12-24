import { createTestTone } from "./tone";
import "../styles/theme.css";
import "./diagnostics.css";

const audio = document.querySelector<HTMLAudioElement>("#test-tone");
const button = document.querySelector<HTMLButtonElement>("#play-tone");
const status = document.querySelector<HTMLElement>("#tone-status");
if (!audio || !button || !status) throw new Error("Missing OBS diagnostics controls");

const tone = URL.createObjectURL(new Blob([createTestTone()], { type: "audio/wav" }));
audio.src = tone;

async function playTone(player: HTMLAudioElement, control: HTMLButtonElement, message: HTMLElement) {
  if (control.disabled) return;
  control.disabled = true;
  message.textContent = "Đang phát âm thử…";
  try {
    player.currentTime = 0;
    await player.play();
  } catch (error) {
    message.textContent = error instanceof DOMException && error.name === "NotAllowedError"
      ? "Mở Interact trong OBS rồi bấm Phát lại âm thử."
      : "Không thể phát âm thử. Hãy làm mới Browser Source.";
    control.disabled = false;
  }
}

audio.addEventListener("ended", () => {
  status.textContent = "Đã phát âm thử. Kiểm tra tín hiệu trên mixer OBS.";
  button.disabled = false;
});
audio.addEventListener("error", () => {
  status.textContent = "Không thể phát âm thử. Hãy làm mới Browser Source.";
  button.disabled = false;
});
button.addEventListener("click", () => { void playTone(audio, button, status); });
window.addEventListener("pagehide", (event) => {
  audio.pause();
  button.disabled = false;
  if (!event.persisted) URL.revokeObjectURL(tone);
});
void playTone(audio, button, status);
