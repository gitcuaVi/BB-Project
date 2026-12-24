import { useEffect, useState } from "react";
import type { Participant } from "../contract/types.ts";
import { graphemes } from "../text/graphemes.ts";

interface AvatarProps {
  readonly participant: Participant;
  readonly size: number;
  readonly timeoutMs?: number;
}

export const AVATAR_TIMEOUT_MS = 3_000;
/** Số màu nền trong theme cho người chơi không có ảnh (`.avatar--tone-0`…). */
const AVATAR_TONES = 5;

/**
 * Avatar chỉ tải qua proxy của Local API (`../avatar?src=`): Overlay không gửi request trực tiếp
 * tới máy chủ bên thứ ba (không lộ IP/referrer, CSP chỉ cho `img-src 'self'`), và Local API áp
 * giới hạn kích thước/định dạng. Contract đã bảo đảm `avatar_url` là https.
 */
export function avatarProxyUrl(avatarUrl: string): string {
  return `../avatar?src=${encodeURIComponent(avatarUrl)}`;
}

/** Chữ cái đầu (theo grapheme) làm fallback; tên rỗng → "?". */
export function initialOf(displayName: string): string {
  return graphemes(displayName.trim())[0]?.toLocaleUpperCase("vi") ?? "?";
}

/** Mỗi người chơi giữ một màu nền trong cả phiên, để nhận ra họ giữa chat và bảng xếp hạng. */
export function avatarTone(participant: Participant): number {
  const key = `${participant.platform}:${participant.platform_user_id}`;
  return Array.from(key).reduce((hash, character) => (hash * 31 + (character.codePointAt(0) ?? 0)) % 9_973, 7) % AVATAR_TONES;
}

export function Avatar({ participant, size, timeoutMs = AVATAR_TIMEOUT_MS }: AvatarProps) {
  const source = participant.avatar_url;
  const [failedSource, setFailedSource] = useState<string | null>(null);
  const [loadedSource, setLoadedSource] = useState<string | null>(null);

  useEffect(() => {
    if (source === undefined || loadedSource === source) return;
    const timer = window.setTimeout(() => setFailedSource(source), timeoutMs);
    return () => window.clearTimeout(timer);
  }, [source, loadedSource, timeoutMs]);

  const showImage = source !== undefined && failedSource !== source;
  return (
    <span className={`avatar avatar--tone-${avatarTone(participant)}`} style={{ width: size, height: size, fontSize: size * 0.5 }} aria-hidden="true">
      {showImage ? (
        <img
          className={loadedSource === source ? "avatar__image avatar__image--loaded" : "avatar__image"}
          src={avatarProxyUrl(source)}
          alt=""
          width={size}
          height={size}
          decoding="async"
          referrerPolicy="no-referrer"
          draggable={false}
          onLoad={() => setLoadedSource(source)}
          onError={() => setFailedSource(source)}
        />
      ) : null}
      <span className="avatar__initial">{initialOf(participant.display_name)}</span>
    </span>
  );
}
