import { useEffect, useState } from "react";
import type { Participant } from "../contract/types.ts";

export const AVATAR_TIMEOUT_MS = 3_000;

/**
 * Avatar chỉ tải qua proxy của Local API (`../avatar?src=`): Overlay không gửi request trực tiếp
 * tới máy chủ bên thứ ba (không lộ IP/referrer, CSP chỉ cho `img-src 'self'`), và Local API áp
 * giới hạn kích thước/định dạng. Contract đã bảo đảm `avatar_url` là https.
 */
export function avatarProxyUrl(avatarUrl: string): string {
  return `../avatar?src=${encodeURIComponent(avatarUrl)}`;
}

const segmenter = new Intl.Segmenter("vi", { granularity: "grapheme" });

/** Chữ cái đầu (theo grapheme) làm fallback; tên rỗng → "?". */
export function initialOf(displayName: string): string {
  const first = segmenter.segment(displayName.trim())[Symbol.iterator]().next();
  return first.done === true ? "?" : first.value.segment.toLocaleUpperCase("vi");
}

export function Avatar({ participant, size, timeoutMs = AVATAR_TIMEOUT_MS }: {
  readonly participant: Participant;
  readonly size: number;
  readonly timeoutMs?: number;
}) {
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
    <span className="avatar" style={{ width: size, height: size, fontSize: size * 0.45 }} aria-hidden="true">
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
