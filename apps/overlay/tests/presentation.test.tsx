import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { LeaderboardPanel } from "../src/components/LeaderboardPanel.tsx";
import { OverlayRoot } from "../src/components/OverlayRoot.tsx";
import type { Participant } from "../src/contract/types.ts";
import { parseStreamMessage } from "../src/contract/validate.ts";
import { type GameView, applyStreamMessage, initialOverlayState } from "../src/sync/overlayState.ts";
import { displayName } from "../src/text/displayName.ts";
import { validSnapshot } from "./fixtures.ts";

afterEach(cleanup);

const stillFrames = { now: () => 0, requestFrame: () => 0, cancelFrame: () => {} };

function viewOf(fixtureName: string): GameView {
  const parsed = parseStreamMessage(JSON.stringify(validSnapshot(fixtureName)));
  if (!parsed.ok) throw new Error(parsed.reason);
  const view = applyStreamMessage(initialOverlayState, parsed.value, 0).state.view;
  if (view === null) throw new Error("view expected");
  return view;
}

function show(view: GameView): HTMLElement {
  return render(<OverlayRoot view={view} connection="connected" frameClock={stillFrames} />).container;
}

type Session = NonNullable<GameView["session"]>;

function withSession(view: GameView, change: Partial<Session>): GameView {
  if (view.session === null) throw new Error("session expected");
  return { ...view, session: { ...view.session, ...change } };
}

function withAnswerCount(view: GameView, accepted: number): GameView {
  if (view.round === null) throw new Error("round expected");
  return { ...view, round: { ...view.round, answer_stats: { ...view.round.answer_stats, accepted_comment_count: accepted } } };
}

/** Kết quả của một câu trắc nghiệm mà đáp án đúng là B. */
function announcedChoices(): GameView {
  const question = viewOf("multiple-choice-accepting").round?.question;
  const announcing = viewOf("round-announcing");
  if (question === undefined || announcing.round?.result === undefined) throw new Error("question and result expected");
  return { ...announcing, round: { ...announcing.round, question, result: { ...announcing.round.result, answer: "B" } } };
}

const keysWith = (container: HTMLElement, className: string) =>
  Array.from(container.querySelectorAll(`.choices__item--${className} .choices__key`), (key) => key.textContent);

describe("announcing the answer", () => {
  it("marks the correct choice and sets the others back", () => {
    const container = show(announcedChoices());
    expect(keysWith(container, "correct")).toEqual(["B"]);
    expect(keysWith(container, "wrong")).toEqual(["A", "C", "D"]);
  });

  it("marks no choice while answers are open", () => {
    const container = show(viewOf("multiple-choice-accepting"));
    expect(keysWith(container, "correct")).toEqual([]);
    expect(keysWith(container, "wrong")).toEqual([]);
  });

  it("turns the blank tiles into the answer", () => {
    expect(show(viewOf("round-announcing")).querySelector(".pattern")?.textContent).toBe("LIGHTER");
  });

  it("keeps the tiles blank while answers are open", () => {
    const container = show(viewOf("round-accepting-answers"));
    expect(container.querySelector(".pattern")?.textContent).toBe("LG");
    expect(container.querySelectorAll(".pattern__cell--blank")).toHaveLength(5);
  });
});

/** Domain chỉ nhận bình luận đúng bằng đáp án ("đáp án B" không tính), nên Overlay phải nói rõ cần gõ gì. */
describe("what to type", () => {
  it("lists the choice letters", () => {
    show(viewOf("multiple-choice-accepting"));
    expect(screen.getByText("Chỉ gõ A, B, C hoặc D")).toBeTruthy();
  });

  it("asks for the answer alone, or for a number", () => {
    const view = viewOf("round-accepting-answers");
    show(view);
    expect(screen.getByText("Chỉ gõ đáp án vào chat")).toBeTruthy();
    cleanup();
    if (view.round === null) throw new Error("round expected");
    show({ ...view, round: { ...view.round, question: { question_id: "q-number", question_type: "exact_number", prompt: "3 + 5 = ?" } } });
    expect(screen.getByText("Chỉ gõ con số vào chat")).toBeTruthy();
  });

  it("says during the countdown that answers do not count yet", () => {
    show(viewOf("round-countdown"));
    expect(screen.getByText("Chuẩn bị, chưa nhận đáp án")).toBeTruthy();
  });
});

describe("answers received", () => {
  it("counts answers while they are open", () => {
    show(withAnswerCount(viewOf("round-accepting-answers"), 1_421));
    expect(screen.getByText("1.421 câu trả lời")).toBeTruthy();
  });

  it("does not show a count of zero", () => {
    show(withAnswerCount(viewOf("round-accepting-answers"), 0));
    expect(screen.queryByText(/câu trả lời$/)).toBeNull();
  });

  it("does not count during the countdown", () => {
    show(withAnswerCount(viewOf("round-countdown"), 3));
    expect(screen.queryByText(/câu trả lời$/)).toBeNull();
  });
});

describe("between rounds", () => {
  it("says how to play before the first question", () => {
    show(withSession(viewOf("session-idle"), { completed_rounds_count: 0 }));
    expect(screen.getByText("Trò chơi sắp bắt đầu")).toBeTruthy();
    expect(screen.getByText("Trả lời bằng cách gõ vào khung chat")).toBeTruthy();
  });

  it("announces the next question once a round has been played", () => {
    show(viewOf("session-idle"));
    expect(screen.getByText("Câu tiếp theo sắp bắt đầu")).toBeTruthy();
  });

  it("shows that the session is paused", () => {
    show(viewOf("session-paused"));
    expect(screen.getByText("Tạm dừng")).toBeTruthy();
  });

  it("names the leader the engine ranked first when the session completes", () => {
    const view = viewOf("session-completed");
    const container = show(view);
    expect(screen.getByText("Kết thúc")).toBeTruthy();
    expect(container.querySelector(".finale__name")?.textContent).toBe(view.leaderboard.entries[0]?.participant.display_name);
  });

  it("names nobody when a session ends without scores", () => {
    const view = withSession(viewOf("session-completed"), { session_state: "aborted" });
    const container = show({ ...view, leaderboard: { entries: [], ranked_participants_count: 0 } });
    expect(screen.getByText("Kết thúc")).toBeTruthy();
    expect(container.querySelector(".finale__name")).toBeNull();
  });

  it("stays empty without a session so the live video is not covered", () => {
    const container = show(viewOf("no-session"));
    expect(container.querySelector(".region--header")?.textContent).toBe("");
    expect(container.querySelector(".region--question")?.textContent).toBe("");
  });
});

/** Contract cho phép tên rỗng, và có người đặt tên chỉ gồm ký tự không thấy được. */
describe("viewer names", () => {
  const named = (display_name: string): Participant => ({ platform: "youtube", platform_user_id: "UC-1", display_name });

  it.each([["empty", ""], ["spaces", "   "], ["an invisible letter", "\u3164"], ["a zero-width joiner", "\u200D"]])("never leave a blank line: %s", (_case, name) => {
    expect(displayName(named(name))).toBe("Người xem");
  });

  it.each(["Kyn", "🎉", "สวัสดี", "한국", "._."])("stay as the viewer wrote them: %s", (name) => {
    expect(displayName(named(name))).toBe(name);
  });

  it("name the winner even when the platform sent no name", () => {
    const view = viewOf("round-announcing");
    const winner = view.round?.result?.winner;
    if (view.round?.result === undefined || winner === undefined || winner === null) throw new Error("winner expected");
    const nameless = { ...winner, participant: { ...winner.participant, display_name: "" } };
    const container = show({ ...view, round: { ...view.round, result: { ...view.round.result, winner: nameless } } });
    expect(container.querySelector(".result__winner-name")?.textContent).toBe("Người xem");
  });
});

describe("leaderboard medals", () => {
  const participant = (id: string): Participant => ({ platform: "youtube", platform_user_id: id, display_name: id });

  it("follow the engine's rank, including ties", () => {
    const entries = [1, 1, 3, 4].map((rank, index) => ({
      rank, participant: participant(`viewer-${index}`), total_score: 500, correct_answers_count: 1, total_correct_response_time_ms: 1_000,
    }));
    const { container } = render(<LeaderboardPanel leaderboard={{ entries, ranked_participants_count: 4 }} roundWinner={null} />);
    const ranks = Array.from(container.querySelectorAll(".leaderboard__rank"), (rank) => rank.className.replace("leaderboard__rank", "").trim());
    expect(ranks).toEqual(["leaderboard__rank--gold", "leaderboard__rank--gold", "leaderboard__rank--bronze", ""]);
  });
});
