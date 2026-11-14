/**
 * Phát audio của voice job trong OBS Browser Source.
 *
 * OBS Browser Source cho phép autoplay; trình duyệt thường thì chặn tới khi có tương tác. Khi
 * `play()` bị từ chối vì autoplay policy, output nhớ job và thử lại ở tương tác đầu tiên
 * (pointerdown/keydown), để preview trong trình duyệt vẫn nghe được sau một click.
 *
 * URL audio `../voice/<voice_job_id>` là quy ước tạm, chờ contract audio của Voice Runtime (10.04).
 */
export interface AudioOutput {
  start(jobId: string): void;
  stop(jobId: string): void;
  dispose(): void;
}

export function voiceAudioUrl(jobId: string): string {
  return `../voice/${encodeURIComponent(jobId)}`;
}

export function createAudioElementOutput(onEnded: (jobId: string) => void, target: Window = window): AudioOutput {
  const audio = new Audio();
  audio.preload = "auto";
  let currentJobId: string | null = null;
  let pendingUnlockJobId: string | null = null;

  const finish = () => {
    const jobId = currentJobId;
    currentJobId = null;
    if (jobId !== null) onEnded(jobId);
  };
  audio.addEventListener("ended", finish);
  audio.addEventListener("error", finish);

  const tryPlay = (jobId: string) => {
    audio.play().catch((error: unknown) => {
      if (error instanceof DOMException && error.name === "NotAllowedError") {
        pendingUnlockJobId = jobId;
        return;
      }
      // Lỗi khác (mạng, định dạng): coi như job kết thúc để hàng đợi chạy tiếp; Engine có timeout.
      if (currentJobId === jobId) finish();
    });
  };

  const unlock = () => {
    const jobId = pendingUnlockJobId;
    pendingUnlockJobId = null;
    if (jobId !== null && currentJobId === jobId) tryPlay(jobId);
  };
  target.addEventListener("pointerdown", unlock);
  target.addEventListener("keydown", unlock);

  return {
    start(jobId) {
      currentJobId = jobId;
      audio.src = voiceAudioUrl(jobId);
      tryPlay(jobId);
    },
    stop(jobId) {
      if (currentJobId !== jobId) return;
      currentJobId = null;
      pendingUnlockJobId = null;
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
    },
    dispose() {
      target.removeEventListener("pointerdown", unlock);
      target.removeEventListener("keydown", unlock);
      audio.pause();
      currentJobId = null;
    },
  };
}
