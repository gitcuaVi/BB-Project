import { memo } from "react";
import type { CommentView } from "../contract/types.ts";
import { displayName } from "../text/displayName.ts";
import { Avatar } from "./Avatar.tsx";

/** Số comment hiển thị cùng lúc; state giữ tối đa 50 (MAX_RECENT_COMMENTS). */
export const VISIBLE_COMMENTS = 6;

const ChatLine = memo(function ChatLine({ comment }: { readonly comment: CommentView }) {
  const verdictClass = comment.verdict === undefined ? "" : ` chat__line--${comment.verdict}`;
  return (
    <li className={`chat__line${verdictClass}`}>
      <Avatar participant={comment.participant} size={56} />
      <span className="chat__name">{displayName(comment.participant)}</span>
      {comment.text_visibility === "masked" ? (
        // Engine che đáp án đúng trước khi công bố; chỉ cho biết người này đã trả lời.
        <span className="chat__text chat__text--masked">đã trả lời ✓</span>
      ) : (
        <span className="chat__text">{comment.text}</span>
      )}
    </li>
  );
});

/**
 * Chỉ render vài comment mới nhất; mỗi dòng memo theo comment nên burst comment chỉ thêm/bớt vài
 * node DOM thay vì vẽ lại cả danh sách. Mới nhất đứng đầu trong DOM vì CSS xếp từ dưới lên.
 */
export function ChatFeed({ comments }: { readonly comments: readonly CommentView[] }) {
  const visible = comments.slice(-VISIBLE_COMMENTS).reverse();
  return (
    <ol className="chat" aria-label="Bình luận gần đây">
      {visible.map((comment) => (
        <ChatLine key={comment.comment_id} comment={comment} />
      ))}
    </ol>
  );
}
