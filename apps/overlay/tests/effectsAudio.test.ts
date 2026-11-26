import { describe, expect, it } from "vitest";
import { initialPlaybackState, observeVoiceJob, playbackEnded, setMuted } from "../src/audio/voicePlayback.ts";
import type { EffectView, VoiceJob } from "../src/contract/types.ts";
import { EFFECT_COOLDOWN_MS, EFFECT_DURATION_MS, MAX_ACTIVE_EFFECTS, admitEffects, emptySchedule, nextExpiryMs, pruneEffects } from "../src/effects/effectScheduler.ts";

function effect(id: string, effectType: EffectView["effect_type"]): EffectView {
  return { effect_id: id, effect_type: effectType };
}

function job(id: string, status: VoiceJob["status"]): VoiceJob {
  return { voice_job_id: id, round_id: "round-1", status };
}

describe("effect scheduler", () => {
  it("applies a per-type cooldown to spammy effects", () => {
    let schedule = admitEffects(emptySchedule, [effect("e1", "correct_answer")], 0);
    schedule = admitEffects(schedule, [effect("e2", "correct_answer")], EFFECT_COOLDOWN_MS.correct_answer - 1);
    expect(schedule.active.map((item) => item.effect.effect_id)).toEqual(["e1"]);
    expect(schedule.droppedCount).toBe(1);
    schedule = admitEffects(schedule, [effect("e3", "correct_answer")], EFFECT_COOLDOWN_MS.correct_answer);
    expect(schedule.active.map((item) => item.effect.effect_id)).toEqual(["e1", "e3"]);
  });

  it("never blocks key moments like time up and winner reveal", () => {
    const schedule = admitEffects(emptySchedule, [effect("t1", "time_up"), effect("t2", "time_up"), effect("w1", "winner_revealed")], 0);
    expect(schedule.active).toHaveLength(3);
  });

  it("bounds the number of active effects, dropping the oldest", () => {
    const many = Array.from({ length: MAX_ACTIVE_EFFECTS + 2 }, (_, index) => effect(`w${index}`, "winner_revealed"));
    const schedule = admitEffects(emptySchedule, many, 0);
    expect(schedule.active.map((item) => item.effect.effect_id)).toEqual(many.slice(2).map((item) => item.effect_id));
    expect(schedule.droppedCount).toBe(2);
  });

  it("expires effects after their duration", () => {
    const schedule = admitEffects(emptySchedule, [effect("g1", "gift_received")], 100);
    expect(nextExpiryMs(schedule)).toBe(100 + EFFECT_DURATION_MS.gift_received);
    expect(pruneEffects(schedule, 100 + EFFECT_DURATION_MS.gift_received).active).toEqual([]);
    expect(nextExpiryMs(emptySchedule)).toBeNull();
  });
});

describe("voice playback decisions", () => {
  it("stops stale audio and clears queued jobs when a mute snapshot replaces missed deltas", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("old-round", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("queued-replay", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("latest-round", "cancelled"), "snapshot");
    expect(transition.commands).toEqual([{ kind: "stop", jobId: "old-round" }]);
    expect(transition.state.playingJobId).toBeNull();
    expect(transition.state.queue).toEqual([]);
    expect(observeVoiceJob(transition.state, job("latest-round", "playing"), "delta").commands).toEqual([]);
  });

  it("stops playback on a new runtime snapshot with no current voice job", () => {
    const started = observeVoiceJob(initialPlaybackState, job("old-runtime", "playing"), "delta");
    const reset = observeVoiceJob(started.state, null, "snapshot");
    expect(reset.commands).toEqual([{ kind: "stop", jobId: "old-runtime" }]);
    expect(reset.state.playingJobId).toBeNull();
  });

  it("allows a generating snapshot job to start on a later live playing delta", () => {
    const snapshot = observeVoiceJob(initialPlaybackState, job("new-job", "generating"), "snapshot");
    expect(snapshot.commands).toEqual([]);
    expect(observeVoiceJob(snapshot.state, job("new-job", "playing"), "delta").commands).toEqual([{ kind: "start", jobId: "new-job" }]);
  });
  it("plays a new replay ID for the same round once and ignores late terminal updates", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("round-1", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("round-1", "completed"), "delta");
    transition = observeVoiceJob(transition.state, job("replay-1", "playing"), "delta");
    expect(transition.commands).toEqual([{ kind: "start", jobId: "replay-1" }]);
    transition = observeVoiceJob(transition.state, job("round-1", "completed"), "delta");
    expect(transition.commands).toEqual([]);
    expect(transition.state.playingJobId).toBe("replay-1");
    expect(observeVoiceJob(transition.state, job("replay-1", "playing"), "delta").commands).toEqual([]);
    expect(observeVoiceJob(initialPlaybackState, job("replay-1", "playing"), "snapshot").commands).toEqual([]);
  });
  it("starts a job once when the engine reports it playing", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v1", "playing"), "delta");
    expect(transition.commands).toEqual([{ kind: "start", jobId: "v1" }]);
    transition = observeVoiceJob(transition.state, job("v1", "playing"), "delta");
    expect(transition.commands).toEqual([]);
  });

  it("plays jobs in order without overlapping", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v1", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("v2", "playing"), "delta");
    expect(transition.commands).toEqual([]);
    expect(transition.state.queue).toEqual(["v2"]);
    transition = playbackEnded(transition.state, "v1");
    expect(transition.commands).toEqual([{ kind: "start", jobId: "v2" }]);
  });

  it("does not replay a completed job after reconnect", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v1", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("v1", "completed"), "delta");
    expect(transition.commands).toEqual([{ kind: "stop", jobId: "v1" }]);
    // Reconnect: snapshot báo job đã completed, rồi một delta cũ được replay với status playing.
    transition = observeVoiceJob(transition.state, job("v1", "completed"), "snapshot");
    transition = observeVoiceJob(transition.state, job("v1", "playing"), "delta");
    expect(transition.commands).toEqual([]);
  });

  it("does not start a job that was already playing when the overlay connected", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v9", "playing"), "snapshot");
    expect(transition.commands).toEqual([]);
    transition = observeVoiceJob(transition.state, job("v9", "playing"), "delta");
    expect(transition.commands).toEqual([]);
  });

  it("drops a queued job that finished or was cancelled before its turn", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v1", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("v2", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("v2", "cancelled"), "delta");
    expect(transition.state.queue).toEqual([]);
    expect(playbackEnded(transition.state, "v1").commands).toEqual([]);
  });

  it("emergency mute stops playback, clears the queue and ignores new jobs", () => {
    let transition = observeVoiceJob(initialPlaybackState, job("v1", "playing"), "delta");
    transition = observeVoiceJob(transition.state, job("v2", "playing"), "delta");
    transition = setMuted(transition.state, true);
    expect(transition.commands).toEqual([{ kind: "stop", jobId: "v1" }]);
    expect(transition.state.queue).toEqual([]);
    expect(observeVoiceJob(transition.state, job("v3", "playing"), "delta").commands).toEqual([]);
    const unmuted = setMuted(transition.state, false).state;
    expect(observeVoiceJob(unmuted, job("v4", "playing"), "delta").commands).toEqual([{ kind: "start", jobId: "v4" }]);
  });

  it("ignores queued/generating statuses until the engine says playing", () => {
    expect(observeVoiceJob(initialPlaybackState, job("v1", "generating"), "delta").commands).toEqual([]);
    expect(observeVoiceJob(initialPlaybackState, null, "delta").commands).toEqual([]);
  });
});
