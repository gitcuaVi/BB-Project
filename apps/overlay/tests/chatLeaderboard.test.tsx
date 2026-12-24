import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Avatar, avatarProxyUrl, initialOf } from "../src/components/Avatar.tsx";
import { ChatFeed, VISIBLE_COMMENTS } from "../src/components/ChatFeed.tsx";
import { LeaderboardPanel, hasMovedUp } from "../src/components/LeaderboardPanel.tsx";
import type { CommentView, LeaderboardView, Participant, StreamMessage } from "../src/contract/types.ts";
import { parseStreamMessage } from "../src/contract/validate.ts";
import { MAX_RECENT_COMMENTS, applyStreamMessage, initialOverlayState } from "../src/sync/overlayState.ts";
import { validSnapshot } from "./fixtures.ts";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const kyn: Participant = { platform: "youtube", platform_user_id: "UC-kyn", display_name: "Kyn" };

function comment(index: number, overrides: Partial<CommentView> = {}): CommentView {
  return {
    comment_id: `c-${index}`,
    participant: { ...kyn, platform_user_id: `UC-${index}`, display_name: `User ${index}` },
    text_visibility: "visible",
    text: `comment ${index}`,
    ...overrides,
  };
}

function parse(message: unknown): StreamMessage {
  const result = parseStreamMessage(JSON.stringify(message));
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

describe("chat feed", () => {
  it("renders only the newest comments, newest first", () => {
    const comments = Array.from({ length: 20 }, (_, index) => comment(index));
    render(<ChatFeed comments={comments} />);
    const lines = screen.getAllByRole("listitem");
    expect(lines).toHaveLength(VISIBLE_COMMENTS);
    expect(lines[0]?.textContent).toContain("comment 19");
    expect(lines.at(-1)?.textContent).toContain("comment 14");
  });

  it("masks answer text until the engine reveals it", () => {
    render(<ChatFeed comments={[comment(1, { text_visibility: "masked", verdict: "correct", text: undefined as never })]} />);
    expect(screen.getByText("đã trả lời ✓")).toBeTruthy();
  });

  it("renders names and text containing HTML as plain text", () => {
    const hostile = comment(1, {
      participant: { ...kyn, display_name: "<script>alert(1)</script>" },
      text: "<img src=x onerror=alert(1)>",
    });
    const { container } = render(<ChatFeed comments={[hostile]} />);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelectorAll("img")).toHaveLength(0);
    expect(screen.getByText("<script>alert(1)</script>")).toBeTruthy();
    expect(screen.getByText("<img src=x onerror=alert(1)>")).toBeTruthy();
  });

  it("keeps state and DOM bounded during a 1,000 comment burst", () => {
    const snapshot = parse(validSnapshot("round-accepting-answers"));
    let state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    for (let index = 1; index <= 1_000; index += 1) {
      const delta = parse({
        schema_version: 1,
        message_type: "delta",
        stream_id: snapshot.stream_id,
        sequence_number: snapshot.sequence_number + index,
        emitted_at: "2026-11-14T12:10:01.000Z",
        server_monotonic_ms: snapshot.server_monotonic_ms + index,
        delta_type: "comment_added",
        payload: { comment: comment(index) },
      });
      state = applyStreamMessage(state, delta, index).state;
    }
    const comments = state.view?.recentComments ?? [];
    expect(comments).toHaveLength(MAX_RECENT_COMMENTS);
    expect(comments.at(-1)?.comment_id).toBe("c-1000");
    render(<ChatFeed comments={comments} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(VISIBLE_COMMENTS);
  });
});

describe("leaderboard panel", () => {
  const leaderboard: LeaderboardView = {
    ranked_participants_count: 7,
    entries: Array.from({ length: 7 }, (_, index) => ({
      rank: index + 1,
      ...(index === 1 ? { previous_rank: 4 } : index === 0 ? { previous_rank: 1 } : {}),
      participant: { ...kyn, platform_user_id: `UC-${index}`, display_name: `Player ${index}` },
      total_score: 1_000 - index * 100,
      correct_answers_count: 3,
      total_correct_response_time_ms: 9_000,
    })),
  };

  it("shows the top entries in the engine's order without re-sorting", () => {
    render(<LeaderboardPanel leaderboard={leaderboard} roundWinner={null} />);
    expect(screen.getAllByRole("listitem").map((row) => row.querySelector(".leaderboard__name")?.textContent)).toEqual([
      "Player 0",
      "Player 1",
      "Player 2",
      "Player 3",
      "Player 4",
    ]);
  });

  it("highlights the round winner and players who moved up", () => {
    const winner = leaderboard.entries[2]?.participant ?? null;
    render(<LeaderboardPanel leaderboard={leaderboard} roundWinner={winner} />);
    const rows = screen.getAllByRole("listitem");
    expect(rows[2]?.className).toContain("leaderboard__row--winner");
    expect(rows[1]?.className).toContain("leaderboard__row--up");
    expect(rows[0]?.className).not.toContain("leaderboard__row--up");
    expect(hasMovedUp({ rank: 3, participant: kyn, total_score: 1, correct_answers_count: 1, total_correct_response_time_ms: 1 })).toBe(false);
  });
});

describe("avatar policy", () => {
  it("loads avatars only through the local proxy", () => {
    const { container } = render(<Avatar participant={{ ...kyn, avatar_url: "https://cdn.example.com/a.png?x=1&y=2" }} size={56} />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe(avatarProxyUrl("https://cdn.example.com/a.png?x=1&y=2"));
    expect(avatarProxyUrl("https://a/b?c=d")).toBe("../avatar?src=https%3A%2F%2Fa%2Fb%3Fc%3Dd");
    expect(container.querySelector("img")?.getAttribute("referrerpolicy")).toBe("no-referrer");
  });

  it("falls back to the initial on error or timeout", () => {
    vi.useFakeTimers();
    const { container, rerender } = render(<Avatar participant={{ ...kyn, avatar_url: "https://cdn.example.com/a.png" }} size={56} timeoutMs={3_000} />);
    act(() => vi.advanceTimersByTime(3_001));
    expect(container.querySelector("img")).toBeNull();
    expect(container.textContent).toBe("K");

    rerender(<Avatar participant={{ ...kyn, avatar_url: "https://cdn.example.com/b.png" }} size={56} />);
    const image = container.querySelector("img");
    if (image === null) throw new Error("new avatar should be tried");
    fireEvent.error(image);
    expect(container.querySelector("img")).toBeNull();
  });

  it("uses a grapheme-aware initial", () => {
    expect(initialOf("  ánh")).toBe("Á");
    expect(initialOf("ận")).toBe("Ậ");
    expect(initialOf("")).toBe("?");
  });
});
