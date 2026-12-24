import type { Participant } from "../contract/types.ts";

/** Ngoài khoảng trắng còn các ký tự không vẽ ra gì mà người xem hay dùng làm "tên trống". */
const VISIBLE_CHARACTER = /[^\s\p{Cc}\p{Cf}\p{M}\u115F\u1160\u2800\u3164\uFFA0]/u;

/** Tên để hiện trên màn hình. Contract cho phép tên rỗng, nhưng người thắng không thể là một dòng trống. */
export function displayName(participant: Participant): string {
  return VISIBLE_CHARACTER.test(participant.display_name) ? participant.display_name : "Người xem";
}
