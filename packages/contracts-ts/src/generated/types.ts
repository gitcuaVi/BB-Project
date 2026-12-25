// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.
/* eslint-disable */

// ---- cloud-vocabulary.v1.schema.json

/** SHA-256 của đúng chuỗi byte được phục vụ, viết hex chữ thường. */
export type Sha256Hex = string;

/** Đường dẫn tương đối dạng POSIX trong package. Mỗi segment chỉ gồm [a-z0-9] nối bằng '.', '_' hoặc '-', nên không thể có '..', '/' đầu, '\' hay segment rỗng. Không dùng lookahead để Rust/PHP dùng cùng pattern. */
export type PackageFilePath = string;

/** Kích thước một file trong package; tối đa 100 MiB. */
export type PackageFileSizeBytes = number;

/** Chữ ký Ed25519 trên bản canonical (RFC 8785 JCS) của manifest sau khi bỏ field `signature`. Studio chỉ tin `key_id` có trong danh sách public key đóng gói sẵn. */
export type PackageSignature = {
  readonly algorithm: "ed25519";
  readonly key_id: string;
  readonly canonicalization: "jcs-rfc8785";
  /** 64 byte chữ ký, base64url không padding. */
  readonly value: string;
};

export type DeviceId = OpaqueId;

/** Token opaque. Chỉ lưu trong credential vault; không log, không đưa vào SQLite plaintext hay frontend bundle. */
export type BearerToken = string;

// ---- game-view.v1.schema.json

/** Định danh người chơi là cặp (platform, platform_user_id); display_name chỉ để hiển thị. */
export type Participant = {
  readonly platform: Platform;
  readonly platform_user_id: OpaqueId;
  readonly display_name: DisplayName;
  readonly avatar_url?: HttpsUrl;
};

export type Count = number;

export type DurationMs = number;

/** Monotonic clock (ms) của Game Engine. Client chỉ dùng hiệu số với server_monotonic_ms trong cùng message. */
export type MonotonicMs = number;

export type Session = {
  readonly session_id: OpaqueId;
  readonly session_state: SessionState;
  readonly game_pack: {
    readonly game_pack_id: OpaqueId;
    readonly game_pack_version: SemanticVersion;
    readonly title: string;
  };
  readonly completed_rounds_count: Count;
  /** Optional: số câu trong game pack nếu Engine biết trước. */
  readonly total_questions_count?: Count;
};

/** Vòng hiện tại. Không bao giờ ở state 'idle' (khi idle thì round = null). result chỉ có ở announcing/showing_result để không lộ đáp án sớm. */
export type Round = {
  readonly round_id: OpaqueId;
  readonly round_number: number;
  readonly question: Question;
  readonly answer_stats: AnswerStats;
  readonly result?: RoundResult;
} & (
  | {
    readonly round_state: "preparing";
    /** Bắt buộc là object ở countdown/accepting_answers; null ở state khác. */
    readonly timer: Timer | null;
    }
  | {
    readonly round_state: "countdown";
    readonly timer: Timer;
    }
  | {
    readonly round_state: "accepting_answers";
    readonly timer: Timer;
    }
  | {
    readonly round_state: "scoring";
    /** Bắt buộc là object ở countdown/accepting_answers; null ở state khác. */
    readonly timer: Timer | null;
    }
  | {
    readonly round_state: "announcing";
    /** Bắt buộc là object ở countdown/accepting_answers; null ở state khác. */
    readonly timer: Timer | null;
    }
  | {
    readonly round_state: "showing_result";
    /** Bắt buộc là object ở countdown/accepting_answers; null ở state khác. */
    readonly timer: Timer | null;
    }
);

/** Câu hỏi để hiển thị. Không có field đáp án; đáp án chỉ xuất hiện trong round_result. */
export type Question = {
  readonly question_id: OpaqueId;
  readonly question_type: "exact_word" | "multiple_choice" | "exact_number" | "image_word";
  readonly topic?: string;
  readonly prompt: string;
  /** Gợi ý ô chữ, ví dụ 'L_G____'. '_' là ô trống. Bằng giới hạn của game-pack-content để gợi ý nào soạn được cũng hiện được. */
  readonly display_pattern?: string;
  readonly choices?: readonly {
    readonly choice_key: "A" | "B" | "C" | "D";
    readonly label: string;
  }[];
  /** Asset phục vụ qua Local API /assets/*; Overlay không tải URL bên ngoài cho ảnh câu hỏi. */
  readonly image_asset_id?: OpaqueId;
};

/** Mốc theo monotonic clock của Engine. Client tính remaining = ends_at_monotonic_ms - server_monotonic_ms của message rồi neo vào đồng hồ local; không đếm bằng interval tích lũy. */
export type Timer = {
  readonly phase: "countdown" | "accepting_answers";
  readonly starts_at_monotonic_ms: MonotonicMs;
  readonly ends_at_monotonic_ms: MonotonicMs;
};

export type AnswerStats = {
  readonly unique_participants_count: Count;
  readonly accepted_comment_count: Count;
  readonly correct_users_count: Count;
};

export type RoundResult = {
  readonly answer: string;
  readonly explanation?: string;
  /** Người được hệ thống ghi nhận trả lời đúng nhanh nhất; null nếu không ai đúng. */
  readonly winner: RoundWinner | null;
  readonly correct_users_count: Count;
  readonly unique_participants_count: Count;
  readonly accepted_comment_count: Count;
};

export type RoundWinner = {
  readonly participant: Participant;
  readonly response_time_ms: DurationMs;
  readonly round_score: Count;
};

/** Top N đã sắp xếp theo tie-break của domain. Client không sắp xếp lại. */
export type Leaderboard = {
  readonly entries: readonly LeaderboardEntry[];
  readonly ranked_participants_count: Count;
};

export type LeaderboardEntry = {
  readonly rank: number;
  /** Hạng trước lần cập nhật gần nhất; vắng mặt nếu mới vào bảng. */
  readonly previous_rank?: number;
  readonly participant: Participant;
  readonly total_score: Count;
  readonly correct_answers_count: Count;
  readonly total_correct_response_time_ms: number;
};

/** Comment chọn lọc để hiển thị. Engine che (masked) text của đáp án đúng khi vòng chưa công bố để không lộ đáp án. */
export type Comment = {
  /** Bằng event_id của PlatformEvent nguồn; dùng để dedup khi hiển thị. */
  readonly comment_id: OpaqueId;
  readonly participant: Participant;
  readonly text_visibility: "visible" | "masked";
  readonly text?: string;
  /** Kết quả chấm do Engine quyết định; vắng mặt nếu comment không thuộc vòng nào. */
  readonly verdict?: "correct" | "incorrect" | "ignored";
};

export type Voice = {
  /** true → Overlay phải hiển thị nhãn công bố giọng nói do AI tạo. */
  readonly is_ai_voice_enabled: boolean;
  readonly current_job: VoiceJob | null;
};

export type VoiceJob = {
  readonly voice_job_id: OpaqueId;
  readonly round_id: OpaqueId;
  readonly status: "queued" | "generating" | "playing" | "completed" | "failed" | "cancelled" | "timed_out";
  readonly voice_source?: "openai_realtime" | "local_tts" | "prerecorded_clip";
};

export type Connector = {
  readonly platform: Platform;
  readonly status: ConnectorHealth;
  readonly error_code?: string;
};

/** Hiệu ứng một lần. Client dedup theo effect_id; snapshot không chứa effect nên reconnect không phát lại. */
export type Effect = {
  readonly effect_id: OpaqueId;
  readonly effect_type: "round_started" | "time_up" | "correct_answer" | "winner_revealed" | "gift_received";
  readonly round_id?: OpaqueId;
  readonly participant?: Participant;
  readonly gift?: {
    readonly gift_name: string;
    readonly gift_count: number;
  };
};

// ---- game-vocabulary.v1.schema.json

export type OpaqueId = string;

/** UTC ISO-8601 với hậu tố Z. */
export type UtcTimestamp = string;

/** MAJOR.MINOR.PATCH, không có pre-release (chỉ version đã publish). */
export type SemanticVersion = string;

/** Nền tảng nguồn. 'simulator' chỉ dùng cho dev/test. */
export type Platform = "youtube" | "tiktok" | "simulator";

export type ConnectorHealth = "connected" | "degraded" | "reconnecting" | "unauthorized" | "unsupported" | "disconnected";

export type HttpsUrl = string;

/** Tên hiển thị do người dùng đặt; untrusted, phải escape khi render và sanitize trước khi đọc. */
export type DisplayName = string;

export type SessionState = "active" | "paused" | "completed" | "aborted";

/** State của vòng hiện tại. 'idle' nghĩa là chưa có vòng nào đang chạy trong session. */
export type RoundState = "idle" | "preparing" | "countdown" | "accepting_answers" | "scoring" | "announcing" | "showing_result";

/** Cặp state session + round tại một thời điểm. */
export type GameState = {
  readonly session_state: SessionState;
  readonly round_state: RoundState;
};

// ---- account-entitlements-response.v1.schema.json

/** Quyền hiện tại của một tài khoản (GET /v1/me/entitlements, /v1/admin/users/{id}/entitlements). Không ký; Studio dùng entitlement-snapshot. */
export type AccountEntitlementsResponse = {
  readonly schema_version: 1;
  readonly account_id: OpaqueId;
  readonly plan: "free" | "pro";
  readonly plan_expires_at?: UtcTimestamp;
  /** default: chưa có subscription. manual: admin cấp. billing: từ billing provider. */
  readonly plan_source: "default" | "manual" | "billing";
  readonly capabilities: EntitlementSnapshotCapabilities;
  readonly grants: readonly EntitlementSnapshotGrant[];
};

// ---- activation-code-response.v1.schema.json

/** Activation code dùng một lần, hết hạn ngắn, để người dùng nhập vào Studio (POST /v1/me/activation-codes). */
export type ActivationCodeResponse = {
  readonly schema_version: 1;
  readonly activation_code: string;
  readonly expires_at: UtcTimestamp;
};

// ---- catalog-asset-response.v1.schema.json

/** Ảnh đã upload và kiểm (POST /v1/catalog/game-packs/{id}/assets, multipart field `file`). Định dạng xác định từ nội dung file, không tin tên/Content-Type; file sai/hỏng/quá lớn bị từ chối với asset_invalid nên không bao giờ vào package. */
export type CatalogAssetResponse = {
  readonly schema_version: 1;
  readonly asset: CatalogAssetResponseAsset;
};

export type CatalogAssetResponseAsset = {
  readonly asset_id: OpaqueId;
  readonly game_pack_id: OpaqueId;
  readonly role: "image";
  readonly media_type: "image/png" | "image/jpeg" | "image/webp";
  readonly size_bytes: number;
  readonly sha256: Sha256Hex;
  readonly width: number;
  readonly height: number;
  readonly created_at: UtcTimestamp;
};

// ---- catalog-category-list-response.v1.schema.json

/** Mọi category, sắp theo title (GET /v1/catalog/categories). */
export type CatalogCategoryListResponse = {
  readonly schema_version: 1;
  readonly categories: readonly CatalogCategoryResponseCategory[];
};

// ---- catalog-category-response.v1.schema.json

/** Một category. */
export type CatalogCategoryResponse = {
  readonly schema_version: 1;
  readonly category: CatalogCategoryResponseCategory;
};

export type CatalogCategoryResponseCategory = {
  readonly category_id: OpaqueId;
  readonly title: string;
  readonly description?: string;
  readonly game_pack_count: number;
  readonly created_at: UtcTimestamp;
  readonly updated_at: UtcTimestamp;
};

// ---- catalog-category-write-request.v1.schema.json

/** Tạo/sửa category (POST /v1/catalog/categories, PUT /v1/catalog/categories/{category_id}). Cần scope catalog.write. */
export type CatalogCategoryWriteRequest = {
  readonly schema_version: 1;
  readonly title: string;
  readonly description?: string;
};

// ---- catalog-game-pack-list-response.v1.schema.json

/** Game pack, mới cập nhật trước (GET /v1/catalog/game-packs?category_id=). */
export type CatalogGamePackListResponse = {
  readonly schema_version: 1;
  readonly game_packs: readonly CatalogGamePackResponseGamePack[];
};

// ---- catalog-game-pack-preview-response.v1.schema.json

/** Kiểm tra bản nháp trước khi publish (GET /v1/catalog/game-packs/{id}/preview). Có issue blocking → is_publishable = false. */
export type CatalogGamePackPreviewResponse = {
  readonly schema_version: 1;
  readonly game_pack_id: OpaqueId;
  readonly question_count: number;
  readonly enabled_question_count: number;
  readonly is_publishable: boolean;
  readonly issues: readonly {
    readonly severity: "blocking" | "warning";
    readonly code: "no_enabled_questions" | "image_asset_missing" | "duplicate_prompt" | "duplicate_answer";
    readonly question_ids: readonly OpaqueId[];
  }[];
};

// ---- catalog-game-pack-response.v1.schema.json

/** Bản nháp game pack và trạng thái authoring. */
export type CatalogGamePackResponse = {
  readonly schema_version: 1;
  readonly game_pack: CatalogGamePackResponseGamePack;
};

export type CatalogGamePackResponseGamePack = {
  readonly game_pack_id: OpaqueId;
  readonly category_id: OpaqueId;
  readonly title: string;
  readonly description?: string;
  /** draft: đang soạn, sửa được. archived: ngừng soạn, không sửa được. */
  readonly status: "draft" | "archived";
  readonly question_count: number;
  /** Có từ 12.03 khi đã publish ít nhất một lần. */
  readonly latest_published_version?: SemanticVersion;
  readonly created_at: UtcTimestamp;
  readonly updated_at: UtcTimestamp;
  /** Không có = free. premium chỉ tài khoản Pro hoặc có grant game_pack mới tải được; đổi tier cần publish version mới. */
  readonly access_tier?: "free" | "premium";
};

// ---- catalog-game-pack-write-request.v1.schema.json

/** Tạo/sửa bản nháp game pack. Chỉ sửa được khi status = draft; nội dung đã publish là immutable (12.03). */
export type CatalogGamePackWriteRequest = {
  readonly schema_version: 1;
  readonly category_id: OpaqueId;
  readonly title: string;
  readonly description?: string;
  /** Không có = free. premium chỉ tài khoản Pro hoặc có grant game_pack mới tải được; đổi tier cần publish version mới. */
  readonly access_tier?: "free" | "premium";
};

// ---- catalog-publish-request.v1.schema.json

/** Body của POST /v1/catalog/game-packs/{id}/publish (publish bản nháp) và POST .../versions/{version}/republish (rollback: publish lại nội dung một version cũ thành version mới). Server tự tính version; client không chọn số version. */
export type CatalogPublishRequest = {
  readonly schema_version: 1;
  /** Studio cũ hơn không được activate. Bỏ trống = mức tối thiểu cấu hình của server; thấp hơn mức đó bị từ chối. */
  readonly minimum_studio_version?: SemanticVersion;
};

// ---- catalog-published-version-list-response.v1.schema.json

/** Các version đã publish của một game pack, mới nhất trước (GET /v1/catalog/game-packs/{id}/versions). */
export type CatalogPublishedVersionListResponse = {
  readonly schema_version: 1;
  readonly game_pack_id: OpaqueId;
  readonly versions: readonly CatalogPublishedVersionResponsePublishedVersion[];
};

// ---- catalog-published-version-response.v1.schema.json

/** Một version đã publish (immutable) kèm manifest đã ký. 201 khi publish tạo version mới; 200 khi nội dung trùng version mới nhất (publish idempotent) hoặc khi đọc. */
export type CatalogPublishedVersionResponse = {
  readonly schema_version: 1;
  readonly published_version: CatalogPublishedVersionResponsePublishedVersion;
  readonly manifest: ContentPackageManifest;
};

export type CatalogPublishedVersionResponsePublishedVersion = {
  readonly package_id: OpaqueId;
  readonly game_pack_id: OpaqueId;
  readonly game_pack_version: SemanticVersion;
  /** So với version mới nhất trước đó. initial: lần publish đầu (1.0.0). major: xóa câu hỏi, đổi loại/đáp án/choices. minor: chỉ thêm câu hỏi. patch: sửa chữ, thứ tự, thời gian, điểm, ảnh hoặc metadata mà không đổi đáp án. */
  readonly version_bump: "initial" | "major" | "minor" | "patch";
  /** Có khi version này là rollback: nội dung lấy từ version cũ này, version cũ không bị sửa. */
  readonly republished_from_version?: SemanticVersion;
  /** available: tải và chạy được. deprecated: vẫn tải và chạy được, không chọn mặc định. revoked: không dùng cho phiên mới, không phục vụ tải. Chỉ tiến, không lùi (POST .../deprecate, .../revoke). */
  readonly status: "available" | "deprecated" | "revoked";
  readonly published_at: UtcTimestamp;
  readonly minimum_studio_version: SemanticVersion;
  readonly question_count: number;
  readonly total_size_bytes: number;
  /** SHA-256 của đúng byte manifest đã lưu; là giá trị Studio nhận trong change package_published. */
  readonly manifest_sha256: Sha256Hex;
  readonly manifest_size_bytes: number;
};

// ---- catalog-question-list-response.v1.schema.json

/** Câu hỏi của bản nháp theo position. */
export type CatalogQuestionListResponse = {
  readonly schema_version: 1;
  readonly game_pack_id: OpaqueId;
  readonly entries: readonly CatalogQuestionResponseEntry[];
};

// ---- catalog-question-response.v1.schema.json

/** Một câu hỏi trong bản nháp, đúng định dạng sẽ vào game-pack-content khi publish. */
export type CatalogQuestionResponse = {
  readonly schema_version: 1;
  readonly entry: CatalogQuestionResponseEntry;
};

export type CatalogQuestionResponseEntry = {
  readonly game_pack_id: OpaqueId;
  readonly position: number;
  readonly updated_at: UtcTimestamp;
  readonly question: GamePackContentQuestion;
};

// ---- catalog-question-write-request.v1.schema.json

/** Tạo/sửa câu hỏi trong bản nháp (POST /v1/catalog/game-packs/{id}/questions, PUT /v1/catalog/questions/{question_id}). Ngoài schema còn kiểm: display_pattern khớp đáp án theo từng ký tự, choices chứa đáp án, image_asset_id thuộc cùng game pack. */
export type CatalogQuestionWriteRequest = {
  readonly schema_version: 1;
  /** Thứ tự trong game pack (1 = đầu). Bỏ qua → cuối danh sách. */
  readonly position?: number;
  readonly question: CatalogQuestionWriteRequestQuestionBody;
};

/** Giống game-pack-content.v1 $defs/question nhưng không có question_id (server cấp). Contract test bảo đảm hai định nghĩa không lệch nhau. */
export type CatalogQuestionWriteRequestQuestionBody = {
  readonly topic?: string;
  readonly prompt: string;
  /** Gợi ý hiển thị, ví dụ L_G____. Độ dài khớp đáp án được kiểm tra khi authoring (12.02). */
  readonly display_pattern?: string;
  readonly choices?: readonly {
    readonly choice_key: "A" | "B" | "C" | "D";
    readonly label: string;
  }[];
  /** Tham chiếu asset_id của một file role=image trong cùng manifest. */
  readonly image_asset_id?: OpaqueId;
  readonly duration_ms: number;
  readonly base_score: number;
  readonly difficulty: "easy" | "normal" | "hard";
  /** Bằng giới hạn round_result.explanation để công bố được nguyên văn. */
  readonly explanation?: string;
  readonly is_enabled: boolean;
} & (
  | {
    readonly question_type: "exact_word";
    readonly answer: GamePackContentTrimmedTextAnswer;
    }
  | {
    readonly question_type: "multiple_choice";
    readonly answer: "A" | "B" | "C" | "D";
    }
  | {
    readonly question_type: "exact_number";
    readonly answer: string;
    }
  | {
    readonly question_type: "image_word";
    readonly answer: GamePackContentTrimmedTextAnswer;
    }
);

// ---- cloud-api-error.v1.schema.json

/** Body của mọi phản hồi lỗi 4xx/5xx từ Cloud Core API. Logic client chỉ dựa vào error.code; message chỉ để hiển thị. Mỗi code thuộc đúng một category. */
export type CloudApiError = {
  readonly schema_version: 1;
  /** Correlation ID để tra log; không chứa thông tin người dùng. */
  readonly request_id: OpaqueId;
  readonly error: CloudApiErrorCloudError;
};

export type CloudApiErrorCloudError = {
  readonly category?: "validation";
  readonly code?: "invalid_request" | "unsupported_schema_version" | "summary_inconsistent" | "question_invalid" | "asset_invalid";
  readonly is_retryable?: false;
} | {
  readonly category?: "unauthorized";
  readonly code?: "invalid_token" | "token_expired" | "device_revoked" | "activation_code_invalid" | "invalid_credentials" | "insufficient_scope" | "entitlement_required";
  readonly is_retryable?: false;
} | {
  readonly category?: "not_found";
  readonly code?: "package_not_found" | "package_file_not_found" | "device_not_found" | "catalog_item_not_found" | "user_not_found";
  readonly is_retryable?: false;
} | {
  readonly category?: "conflict";
  readonly code?: "summary_conflict" | "sync_cursor_expired" | "studio_version_unsupported" | "range_not_satisfiable" | "game_pack_archived" | "game_pack_not_publishable";
  readonly is_retryable?: false;
} | {
  readonly category?: "unavailable";
  readonly code?: "rate_limited" | "service_unavailable";
  readonly is_retryable?: true;
  readonly retry_after_s: unknown;
} | {
  readonly category?: "timeout";
  readonly code?: "upstream_timeout";
  readonly is_retryable?: true;
} | {
  readonly category?: "internal";
  readonly code?: "internal_error";
  readonly is_retryable?: true;
};

// ---- content-package-manifest.v1.schema.json

/** Manifest đã ký của một version game pack đã publish (immutable). Studio chỉ activate package khi manifest khớp checksum từ sync, chữ ký hợp lệ và mọi file khớp size + sha256. */
export type ContentPackageManifest = {
  readonly schema_version: 1;
  /** Định danh của đúng một version đã publish. Republish (kể cả rollback) luôn tạo package_id mới. */
  readonly package_id: OpaqueId;
  readonly game_pack_id: OpaqueId;
  /** MAJOR: đổi/xóa đáp án hoặc câu hỏi; MINOR: thêm câu hỏi; PATCH: sửa chữ/asset không đổi đáp án. */
  readonly game_pack_version: SemanticVersion;
  readonly title: string;
  readonly category: {
    readonly category_id: OpaqueId;
    readonly title: string;
  };
  readonly published_at: UtcTimestamp;
  /** Studio cũ hơn version này phải từ chối activate (studio_version_too_old). */
  readonly minimum_studio_version: SemanticVersion;
  /** Major version của schema file role=questions (game-pack-content). */
  readonly content_schema_version: 1;
  readonly question_count: number;
  /** Tổng size_bytes của mọi file; tối đa 1 GiB. */
  readonly total_size_bytes: number;
  readonly files: readonly ContentPackageManifestPackageFile[];
  readonly signature: PackageSignature;
  /** Không có = free. premium cần capability all_premium_packs hoặc grant game_pack; nằm trong phần đã ký nên Studio tin được. */
  readonly access_tier?: "free" | "premium";
};

export type ContentPackageManifestPackageFile = {
  readonly path: PackageFilePath;
  readonly size_bytes: PackageFileSizeBytes;
  readonly sha256: Sha256Hex;
} & (
  | {
    readonly role: "questions";
    readonly media_type: "application/json";
    readonly asset_id?: never;
    }
  | {
    readonly role: "image";
    readonly media_type: "image/png" | "image/jpeg" | "image/webp";
    /** Bắt buộc với file không phải questions; question.image_asset_id tham chiếu tới đây. */
    readonly asset_id?: OpaqueId;
    }
  | {
    readonly role: "audio";
    readonly media_type: "audio/mpeg" | "audio/ogg";
    /** Bắt buộc với file không phải questions; question.image_asset_id tham chiếu tới đây. */
    readonly asset_id?: OpaqueId;
    }
  | {
    readonly role: "theme";
    readonly media_type: "application/json";
    /** Bắt buộc với file không phải questions; question.image_asset_id tham chiếu tới đây. */
    readonly asset_id?: OpaqueId;
    }
);

// ---- device-activation-request.v1.schema.json

/** Studio đổi activation code (người dùng lấy sau khi đăng nhập web) lấy device token (POST /v1/devices/activate). Code dùng một lần, hết hạn ngắn; Studio không bao giờ nhận mật khẩu người dùng. */
export type DeviceActivationRequest = {
  readonly schema_version: 1;
  /** 8 ký tự chữ hoa/số, nhóm 4-4, bỏ ký tự dễ nhầm (0, O, 1, I). */
  readonly activation_code: string;
  /** Tên do người dùng đặt để nhận diện máy trong trang quản lý thiết bị. */
  readonly device_name: string;
  readonly studio_version: SemanticVersion;
  readonly os_platform: "windows";
};

// ---- device-list-response.v1.schema.json

/** Thiết bị Studio của người dùng hiện tại (GET /v1/me/devices), mới activate trước. Không chứa token. */
export type DeviceListResponse = {
  readonly schema_version: 1;
  readonly devices: readonly DeviceListResponseDevice[];
};

export type DeviceListResponseDevice = {
  readonly device_id: DeviceId;
  readonly device_name: string;
  readonly os_platform: "windows";
  readonly studio_version: SemanticVersion;
  readonly activated_at: UtcTimestamp;
  readonly last_seen_at?: UtcTimestamp;
  readonly status: "active" | "revoked";
  readonly revoked_at?: UtcTimestamp;
};

// ---- device-token-response.v1.schema.json

/** Cặp token cho một device đã activate. Studio lưu cả hai token trong Windows Credential Manager; không log, không đưa vào SQLite plaintext hay frontend. */
export type DeviceTokenResponse = {
  readonly schema_version: 1;
  readonly device_id: DeviceId;
  readonly token_type: "Bearer";
  readonly access_token: BearerToken;
  readonly access_token_expires_in_s: number;
  readonly refresh_token: BearerToken;
  readonly refresh_token_expires_at: UtcTimestamp;
  /** Least privilege: device token chỉ có scope Studio, không có quyền authoring/admin. */
  readonly scopes: readonly ("studio.sync.read" | "studio.package.download" | "studio.summary.write")[];
};

// ---- entitlement-grant-request.v1.schema.json

/** Admin cấp hoặc gia hạn một grant (POST /v1/admin/users/{id}/grants). Idempotent theo (kind, item_id): gửi lại thay expires_at. */
export type EntitlementGrantRequest = {
  readonly schema_version: 1;
  readonly kind: "game_pack" | "theme" | "voice";
  readonly item_id: OpaqueId;
  readonly expires_at?: UtcTimestamp;
};

// ---- entitlement-snapshot.v1.schema.json

/** Quyền của tài khoản đã ký cho đúng một device (GET /v1/entitlements/snapshot). Studio dùng offline tới valid_until; sau đó, hoặc khi chữ ký/device không hợp lệ, áp dụng fallback_capabilities (Free). Phiên đang chạy giữ capability đã chốt lúc bắt đầu. Chữ ký giống content package: Ed25519 trên JCS của snapshot bỏ field signature. */
export type EntitlementSnapshot = {
  readonly schema_version: 1;
  readonly snapshot_id: OpaqueId;
  /** ID tài khoản (opaque, không phải email). */
  readonly account_id: OpaqueId;
  readonly device_id: DeviceId;
  readonly plan: "free" | "pro";
  /** Có khi plan có hạn. valid_until không bao giờ vượt quá giá trị này. */
  readonly plan_expires_at?: UtcTimestamp;
  readonly capabilities: EntitlementSnapshotCapabilities;
  /** Capability của Free, dùng khi snapshot hết hạn. */
  readonly fallback_capabilities: EntitlementSnapshotCapabilities;
  readonly grants: readonly EntitlementSnapshotGrant[];
  readonly issued_at: UtcTimestamp;
  /** Hết offline grace period: min(issued_at + grace, plan_expires_at). */
  readonly valid_until: UtcTimestamp;
  readonly signature: PackageSignature;
};

/** Giới hạn và quyền mà Studio áp dụng. Server suy ra từ plan + grant; Studio không bao giờ tự nâng. */
export type EntitlementSnapshotCapabilities = {
  /** Số nền tảng live kết nối cùng lúc trong một phiên. */
  readonly max_platforms: number;
  readonly max_questions_per_session: number;
  /** Được dùng giọng đọc AI (ngoài fallback cục bộ). */
  readonly ai_voice: boolean;
  readonly custom_themes: boolean;
  /** Mọi game pack access_tier = premium; không có thì cần grant game_pack riêng. */
  readonly all_premium_packs: boolean;
};

/** Quyền lẻ trên một mục cụ thể. Hết expires_at thì không còn hiệu lực. */
export type EntitlementSnapshotGrant = {
  readonly kind: "game_pack" | "theme" | "voice";
  /** game_pack_id, theme id hoặc voice id. */
  readonly item_id: OpaqueId;
  readonly expires_at?: UtcTimestamp;
};

// ---- game-command-result.v1.schema.json

/** Kết quả xử lý một GameCommand. 'duplicate' nghĩa là command_id đã xử lý trước đó: không có transition mới, và kết quả gốc (effect hoặc error) được trả lại nguyên vẹn. */
export type GameCommandResult = {
  readonly schema_version: 1;
  readonly command_id: OpaqueId;
  readonly outcome: "accepted" | "rejected" | "duplicate";
  /** Chỉ có khi outcome = duplicate: kết quả của lần xử lý đầu tiên. */
  readonly original_outcome?: "accepted" | "rejected";
  /** Thời điểm xử lý lần đầu (UTC). Với duplicate, giữ nguyên giá trị gốc. */
  readonly processed_at: UtcTimestamp;
  readonly effect?: GameCommandResultCommandEffect;
  readonly error?: GameCommandResultCommandError;
};

export type GameCommandResultCommandEffect = {
  readonly session_id: OpaqueId;
  /** Có khi command tạo hoặc tác động lên một vòng. */
  readonly round_id?: OpaqueId;
  readonly resulting_state: GameState;
};

/** Error code ổn định quyết định logic; message chỉ cho người đọc. Mỗi code thuộc đúng một category. */
export type GameCommandResultCommandError = {
  readonly category?: "validation";
  readonly code?: "invalid_command" | "unsupported_schema_version";
} | {
  readonly category?: "conflict";
  readonly code?: "invalid_transition" | "expected_state_mismatch" | "session_already_active" | "session_not_found" | "round_mismatch" | "question_not_found" | "no_remaining_questions" | "command_id_conflict";
} | {
  readonly category?: "unauthorized";
  readonly code?: "actor_not_authorized";
} | {
  readonly category?: "unavailable";
  readonly code?: "game_pack_unavailable" | "voice_unavailable";
} | {
  readonly category?: "timeout";
  readonly code?: "command_timeout";
} | {
  readonly category?: "internal";
  readonly code?: "internal_error";
};

// ---- game-command.v1.schema.json

/** Command từ Control UI tới Game Engine. Chỉ Game Engine quyết định transition; command chỉ là yêu cầu. Retry phải dùng lại cùng command_id và cùng nội dung. */
export type GameCommand = {
  readonly schema_version: 1;
  /** Khóa idempotency do client sinh (khuyến nghị UUID). Cùng command_id luôn trả lại cùng kết quả. */
  readonly command_id: OpaqueId;
  readonly actor: GameCommandActor;
  /** Thời điểm client tạo command; chỉ audit, không dùng cho timer hay xếp hạng. */
  readonly issued_at: UtcTimestamp;
} & (
  | {
    readonly command_type: "start_session";
    readonly session_id?: never;
    readonly expected_state?: never;
    readonly payload: GameCommandStartSessionPayload;
    }
  | {
    readonly command_type: "pause_session";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandEmptyPayload;
    }
  | {
    readonly command_type: "resume_session";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandEmptyPayload;
    }
  | {
    readonly command_type: "complete_session";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandEmptyPayload;
    }
  | {
    readonly command_type: "abort_session";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandAbortSessionPayload;
    }
  | {
    readonly command_type: "prepare_round";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandPrepareRoundPayload;
    }
  | {
    readonly command_type: "start_round";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandRoundTargetPayload;
    }
  | {
    readonly command_type: "close_round";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandRoundTargetPayload;
    }
  | {
    readonly command_type: "skip_round";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandRoundTargetPayload;
    }
  | {
    readonly command_type: "replay_voice";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandRoundTargetPayload;
    }
  | {
    readonly command_type: "cancel_voice";
    /** Bắt buộc với mọi command trừ start_session (session_id do Engine cấp trong kết quả). */
    readonly session_id?: OpaqueId;
    /** Optional optimistic check: Engine từ chối với expected_state_mismatch nếu state hiện tại khác. */
    readonly expected_state?: GameState;
    readonly payload: GameCommandRoundTargetPayload;
    }
);

export type GameCommandActor = {
  /** Chỉ client có role control được gửi command. Overlay không bao giờ gửi command. */
  readonly role: "control";
  /** ID của kết nối/cửa sổ điều khiển, phục vụ audit. */
  readonly client_id: OpaqueId;
};

export type GameCommandEmptyPayload = Record<string, never>;

export type GameCommandStartSessionPayload = {
  readonly game_pack_id: OpaqueId;
  /** Version được pin cho toàn bộ session; không đổi giữa phiên. */
  readonly game_pack_version: SemanticVersion;
};

export type GameCommandAbortSessionPayload = {
  readonly reason_code: "operator_requested" | "recovery_terminated";
};

export type GameCommandPrepareRoundPayload = {
  /** Optional: chọn câu cụ thể trong game pack đã pin. Bỏ trống để Engine chọn câu kế tiếp. */
  readonly question_id?: OpaqueId;
};

export type GameCommandRoundTargetPayload = {
  /** Vòng mà người điều khiển nhìn thấy khi bấm; Engine từ chối round_mismatch nếu không phải vòng hiện tại. */
  readonly round_id: OpaqueId;
};

// ---- game-pack-content.v1.schema.json

/** Nội dung file role=questions trong content package. Chứa đáp án nên chỉ được đọc bởi Rust runtime; không bao giờ gửi tới Overlay (Overlay nhận question view trong game-view, không có đáp án). */
export type GamePackContent = {
  readonly schema_version: 1;
  readonly game_pack_id: OpaqueId;
  readonly game_pack_version: SemanticVersion;
  readonly questions: readonly GamePackContentQuestion[];
};

/** Đáp án đã lưu ở dạng trim; khoảng trắng giữa được giữ nguyên vì exact-word không xóa khoảng trắng giữa. */
export type GamePackContentTrimmedTextAnswer = string;

export type GamePackContentQuestion = {
  readonly question_id: OpaqueId;
  readonly topic?: string;
  readonly prompt: string;
  /** Gợi ý hiển thị, ví dụ L_G____. Độ dài khớp đáp án được kiểm tra khi authoring (12.02). */
  readonly display_pattern?: string;
  readonly choices?: readonly {
    readonly choice_key: "A" | "B" | "C" | "D";
    readonly label: string;
  }[];
  /** Tham chiếu asset_id của một file role=image trong cùng manifest. */
  readonly image_asset_id?: OpaqueId;
  readonly duration_ms: number;
  readonly base_score: number;
  readonly difficulty: "easy" | "normal" | "hard";
  /** Bằng giới hạn round_result.explanation để công bố được nguyên văn. */
  readonly explanation?: string;
  readonly is_enabled: boolean;
} & (
  | {
    readonly question_type: "exact_word";
    readonly answer: GamePackContentTrimmedTextAnswer;
    }
  | {
    readonly question_type: "multiple_choice";
    readonly answer: "A" | "B" | "C" | "D";
    }
  | {
    readonly question_type: "exact_number";
    readonly answer: string;
    }
  | {
    readonly question_type: "image_word";
    readonly answer: GamePackContentTrimmedTextAnswer;
    }
);

// ---- game-snapshot.v1.schema.json

/** Toàn bộ state hiển thị tại một sequence. Client thay thế toàn bộ state cục bộ bằng snapshot (apply atomically) và chỉ chấp nhận delta có sequence_number = snapshot.sequence_number + 1 trở đi trong cùng stream_id. */
export type GameSnapshot = {
  readonly schema_version: 1;
  readonly message_type: "snapshot";
  /** Định danh luồng state của một lần chạy runtime. Đổi stream_id nghĩa là sequence bắt đầu lại; client phải bỏ state cũ. */
  readonly stream_id: OpaqueId;
  /** Sequence của delta cuối cùng đã được phản ánh trong snapshot (0 nếu chưa có delta nào). */
  readonly sequence_number: number;
  /** Số thứ tự snapshot do Engine dựng trong stream, tăng dần; dùng cho chẩn đoán và recovery, client không dùng để apply delta. */
  readonly snapshot_version: number;
  readonly generated_at: UtcTimestamp;
  readonly server_monotonic_ms: MonotonicMs;
  /** null khi chưa có session nào. */
  readonly session: Session | null;
  /** null khi round_state là idle hoặc không có session đang chạy. */
  readonly round: Round | null;
  readonly leaderboard: Leaderboard;
  /** Comment chọn lọc mới nhất, cũ → mới. */
  readonly recent_comments: readonly Comment[];
  readonly voice: Voice;
  readonly connectors: readonly Connector[];
};

// ---- overlay-delta.v1.schema.json

/** Thay đổi tăng dần sau snapshot. Client chỉ apply khi stream_id khớp và sequence_number = last_applied + 1; nhỏ hơn hoặc bằng → bỏ qua (trùng); lớn hơn → gửi resync_request. Entity được thay thế nguyên khối (không merge field). */
export type OverlayDelta = {
  readonly schema_version: 1;
  readonly message_type: "delta";
  readonly stream_id: OpaqueId;
  readonly sequence_number: number;
  readonly emitted_at: UtcTimestamp;
  readonly server_monotonic_ms: MonotonicMs;
} & (
  | {
    readonly delta_type: "session_updated";
    readonly payload: OverlayDeltaSessionUpdated;
    }
  | {
    readonly delta_type: "round_updated";
    readonly payload: OverlayDeltaRoundUpdated;
    }
  | {
    readonly delta_type: "round_timer_updated";
    readonly payload: OverlayDeltaRoundTimerUpdated;
    }
  | {
    readonly delta_type: "answer_stats_updated";
    readonly payload: OverlayDeltaAnswerStatsUpdated;
    }
  | {
    readonly delta_type: "comment_added";
    readonly payload: OverlayDeltaCommentAdded;
    }
  | {
    readonly delta_type: "leaderboard_updated";
    readonly payload: OverlayDeltaLeaderboardUpdated;
    }
  | {
    readonly delta_type: "effect_triggered";
    readonly payload: OverlayDeltaEffectTriggered;
    }
  | {
    readonly delta_type: "voice_updated";
    readonly payload: OverlayDeltaVoiceUpdated;
    }
  | {
    readonly delta_type: "connector_status_updated";
    readonly payload: OverlayDeltaConnectorStatusUpdated;
    }
);

export type OverlayDeltaSessionUpdated = {
  readonly session: Session | null;
};

/** Thay toàn bộ round; null khi về idle. */
export type OverlayDeltaRoundUpdated = {
  readonly round: Round | null;
};

/** Đổi deadline mà không gửi lại cả round (ví dụ đóng vòng thủ công). */
export type OverlayDeltaRoundTimerUpdated = {
  readonly round_id: OpaqueId;
  readonly timer: Timer | null;
};

export type OverlayDeltaAnswerStatsUpdated = {
  readonly round_id: OpaqueId;
  readonly answer_stats: AnswerStats;
};

export type OverlayDeltaCommentAdded = {
  readonly comment: Comment;
};

export type OverlayDeltaLeaderboardUpdated = {
  readonly leaderboard: Leaderboard;
};

export type OverlayDeltaEffectTriggered = {
  readonly effect: Effect;
};

export type OverlayDeltaVoiceUpdated = {
  readonly voice: Voice;
};

export type OverlayDeltaConnectorStatusUpdated = {
  readonly connector: Connector;
};

// ---- platform-event.v1.schema.json

/** Sự kiện chuẩn hóa từ connector nền tảng (comment, gift, follow, share, join, subscription, like_batch, connector_status). Connector chỉ chuyển raw event sang contract này; Game Engine không đọc raw event. */
export type PlatformEvent = {
  /** Major version của contract. Breaking change phải tăng số này. */
  readonly schema_version: 1;
  /** ID opaque do nền tảng cấp (hoặc connector sinh ổn định). Cặp (platform, event_id) là khóa dedup. */
  readonly event_id: PlatformEventOpaqueId;
  readonly platform: Platform;
  /** ID opaque của phòng LIVE / live chat. */
  readonly room_id: PlatformEventOpaqueId;
  /** Thời điểm nền tảng ghi nhận (UTC ISO-8601). Optional vì không phải nền tảng nào cũng cung cấp. Chỉ dùng cho audit, không dùng xếp hạng. */
  readonly platform_created_at?: PlatformEventUtcTimestamp;
  /** Đồng hồ hệ thống UTC lúc connector nhận event. Dùng cho lưu trữ/audit; có thể nhảy nên không dùng để xếp hạng. */
  readonly occurred_at: PlatformEventUtcTimestamp;
  /** Monotonic clock (ms) của runtime local lúc nhận event. Nguồn duy nhất để xét cửa sổ đáp án và người nhanh nhất. */
  readonly local_received_at_monotonic_ms: number;
  /** Field riêng của connector. Consumer phải bỏ qua được; Game Engine không dùng để chấm điểm. */
  readonly extensions?: Readonly<Record<string, unknown>>;
} & (
  | {
    readonly event_type: "comment";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventCommentContent;
    }
  | {
    readonly event_type: "gift";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventGiftContent;
    }
  | {
    readonly event_type: "like_batch";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventLikeBatchContent;
    }
  | {
    readonly event_type: "follow";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventEmptyContent;
    }
  | {
    readonly event_type: "share";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventEmptyContent;
    }
  | {
    readonly event_type: "join";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventEmptyContent;
    }
  | {
    readonly event_type: "subscription";
    /** Bắt buộc với mọi event_type trừ connector_status. Định danh người chơi là platform_user_id, không bao giờ là display_name. */
    readonly user?: PlatformEventPlatformUser;
    readonly content: PlatformEventSubscriptionContent;
    }
  | {
    readonly event_type: "connector_status";
    readonly user?: never;
    readonly content: PlatformEventConnectorStatusContent;
    }
);

export type PlatformEventOpaqueId = string;

/** UTC ISO-8601 với hậu tố Z. */
export type PlatformEventUtcTimestamp = string;

export type PlatformEventPlatformUser = {
  readonly platform_user_id: PlatformEventOpaqueId;
  readonly display_name: DisplayName;
  readonly avatar_url?: HttpsUrl;
};

export type PlatformEventCommentContent = {
  /** Raw comment text; không trim/chuẩn hóa ở connector. */
  readonly text: string;
};

export type PlatformEventGiftContent = {
  readonly gift_id: PlatformEventOpaqueId;
  readonly gift_name: string;
  readonly gift_count: number;
};

export type PlatformEventLikeBatchContent = {
  readonly like_count: number;
};

export type PlatformEventSubscriptionContent = {
  readonly tier_name?: string;
};

export type PlatformEventEmptyContent = Record<string, never>;

export type PlatformEventConnectorStatusContent = {
  readonly status: ConnectorHealth;
  /** Mã lỗi ổn định của connector (snake_case). Không chứa message tự do hay secret. */
  readonly error_code?: string;
};

// ---- session-report-response.v1.schema.json

/** Báo cáo tối thiểu cho admin (GET /v1/reports/sessions, scope reports.read): tổng và theo game pack. Summary cũ hơn retention_days đã bị xóa nên không còn trong báo cáo. */
export type SessionReportResponse = {
  readonly schema_version: 1;
  readonly from: UtcTimestamp;
  readonly to: UtcTimestamp;
  readonly retention_days: number;
  readonly totals: SessionReportResponseAggregate;
  /** Mỗi game pack có ít nhất một phiên trong khoảng; nhiều phiên trước. */
  readonly game_packs: readonly {
    readonly game_pack_id: OpaqueId;
    readonly aggregate: SessionReportResponseAggregate;
  }[];
};

/** Tổng hợp các phiên có started_at trong [from, to). Chỉ số liệu tổng hợp, không có dữ liệu người xem. */
export type SessionReportResponseAggregate = {
  readonly sessions_count: number;
  readonly completed_sessions_count: number;
  readonly aborted_sessions_count: number;
  readonly rounds_count: number;
  readonly scored_rounds_count: number;
  /** Tổng participants_count của từng phiên (một người chơi nhiều phiên được đếm nhiều lần). */
  readonly participants_count: number;
  readonly answers_count: number;
  readonly correct_answers_count: number;
  /** correct_answers_count * 1000 / answers_count, làm tròn xuống; số nguyên để mọi ngôn ngữ ra cùng giá trị. Không có khi answers_count = 0. */
  readonly correct_rate_permille?: number;
};

// ---- session-summary-receipt.v1.schema.json

/** Phản hồi khi Cloud đã lưu summary. 'duplicate' = cùng session_id và cùng nội dung đã nhận trước đó; received_at giữ giá trị lần đầu và không tạo báo cáo thứ hai. */
export type SessionSummaryReceipt = {
  readonly schema_version: 1;
  readonly session_id: OpaqueId;
  readonly outcome: "accepted" | "duplicate";
  readonly received_at: UtcTimestamp;
};

// ---- session-summary.v1.schema.json

/** Báo cáo tổng hợp một phiên đã kết thúc (POST /v1/session-summaries). Idempotency key là session_id: gửi lại cùng nội dung → duplicate; cùng session_id khác nội dung → summary_conflict. Mặc định không chứa raw chat, display name hay platform_user_id. */
export type SessionSummary = {
  readonly schema_version: 1;
  readonly session_id: OpaqueId;
  readonly device_id: DeviceId;
  readonly studio_version: SemanticVersion;
  readonly game_pack_id: OpaqueId;
  readonly game_pack_version: SemanticVersion;
  /** Version đã pin cho toàn phiên. */
  readonly package_id: OpaqueId;
  readonly final_session_state: "completed" | "aborted";
  readonly started_at: UtcTimestamp;
  readonly ended_at: UtcTimestamp;
  readonly platforms: readonly Platform[];
  /** Số người chơi khác nhau theo (platform, platform_user_id). */
  readonly participants_count: number;
  readonly total_answers_count: number;
  readonly total_correct_answers_count: number;
  readonly rounds: readonly SessionSummaryRoundSummary[];
};

export type SessionSummaryRoundSummary = {
  readonly round_number: number;
  readonly question_id: OpaqueId;
  readonly answers_count: number;
  /** Monotonic ms từ lúc mở nhận đáp án tới đáp án đúng đầu tiên. Có khi và chỉ khi has_winner = true. */
  readonly first_correct_answer_ms?: number;
} & (
  | {
    readonly round_outcome: "scored";
    readonly has_winner: boolean;
    readonly correct_answers_count: number;
    }
  | {
    readonly round_outcome: "skipped";
    readonly has_winner: false;
    readonly correct_answers_count: 0;
    }
);

// ---- state-sync-client-message.v1.schema.json

/** Message từ Overlay/Control UI lên WebSocket state stream. Không chứa command game; command đi qua GameCommand. */
export type StateSyncClientMessage = {
  readonly schema_version: 1;
  /** hello: stream_id client đang giữ (nếu có). */
  readonly last_stream_id?: OpaqueId;
  /** Sequence cuối cùng client đã apply. Server replay delta nếu còn trong buffer, ngược lại gửi snapshot. */
  readonly last_applied_sequence_number?: number;
} & (
  | {
    readonly message_type: "hello";
    readonly resync_reason?: never;
    }
  | {
    readonly message_type: "resync_request";
    readonly resync_reason?: "sequence_gap" | "stream_changed" | "apply_failed";
    }
);

// ---- subscription-write-request.v1.schema.json

/** Admin đặt plan cho tài khoản (PUT /v1/admin/users/{id}/subscription, source manual). free không có hạn; pro có thể có expires_at. */
export type SubscriptionWriteRequest = {
  readonly schema_version: 1;
} & (
  | {
    readonly plan: "free";
    readonly expires_at?: never;
    }
  | {
    readonly plan: "pro";
    readonly expires_at?: UtcTimestamp;
    }
);

// ---- sync-changes.v1.schema.json

/** Một trang thay đổi catalog sau cursor (GET /v1/sync/changes). Studio chỉ lưu next_cursor sau khi đã commit toàn bộ trang trong một transaction; áp dụng lại một change là no-op. */
export type SyncChanges = {
  readonly schema_version: 1;
  /** Opaque; client không suy luận cấu trúc. Gửi lại ở request kế tiếp. */
  readonly next_cursor: string;
  readonly has_more: boolean;
  /** Chỉ để chẩn đoán; không dùng để quyết định thứ tự thay đổi. */
  readonly server_time: UtcTimestamp;
  /** Theo thứ tự server áp dụng. Trang rỗng hợp lệ khi không có gì mới. */
  readonly changes: readonly SyncChangesCatalogChange[];
};

export type SyncChangesCatalogChange = {
  readonly change_id: OpaqueId;
  /** package_published: có version mới để tải. package_deprecated: vẫn chạy được, không chọn mặc định. package_revoked: không được dùng cho phiên mới (gỡ cả game pack = một package_revoked cho mỗi version). Trạng thái chỉ tiến (available < deprecated < revoked), không bao giờ lùi, nên áp dụng lại change là no-op. */
  readonly change_type: "package_published" | "package_deprecated" | "package_revoked";
  readonly game_pack_id: OpaqueId;
  readonly package_id: OpaqueId;
  readonly game_pack_version: SemanticVersion;
  readonly changed_at: UtcTimestamp;
  /** SHA-256 của đúng byte manifest do GET /v1/packages/{package_id}/manifest trả về. */
  readonly manifest_sha256?: Sha256Hex;
  readonly manifest_size_bytes?: number;
  readonly minimum_studio_version?: SemanticVersion;
};

// ---- token-refresh-request.v1.schema.json

/** Đổi refresh token lấy cặp token mới (POST /v1/auth/token/refresh). Refresh token xoay vòng: token cũ hết hiệu lực ngay khi đổi thành công; dùng lại token cũ → invalid_token và Cloud thu hồi cả chuỗi. */
export type TokenRefreshRequest = {
  readonly schema_version: 1;
  readonly device_id: DeviceId;
  readonly refresh_token: BearerToken;
};

// ---- user-login-request.v1.schema.json

/** Người dùng web (admin/editor/streamer) đăng nhập bằng email + mật khẩu (POST /v1/auth/login). Mật khẩu chỉ đi qua TLS, không log; Studio không dùng endpoint này. */
export type UserLoginRequest = {
  readonly schema_version: 1;
  readonly email: string;
  readonly password: string;
};

// ---- user-token-refresh-request.v1.schema.json

/** Đổi refresh token của người dùng web (POST /v1/auth/user-token/refresh). Dùng lại refresh token đã xoay → invalid_token và thu hồi cả chuỗi. */
export type UserTokenRefreshRequest = {
  readonly schema_version: 1;
  readonly refresh_token: BearerToken;
};

// ---- user-token-response.v1.schema.json

/** Cặp token của người dùng web. Scope suy ra từ role (least privilege); access token sống ngắn, refresh token xoay vòng. */
export type UserTokenResponse = {
  readonly schema_version: 1;
  readonly user_id: OpaqueId;
  readonly role: "admin" | "editor" | "streamer";
  readonly token_type: "Bearer";
  readonly access_token: BearerToken;
  readonly access_token_expires_in_s: number;
  readonly refresh_token: BearerToken;
  readonly refresh_token_expires_at: UtcTimestamp;
  readonly scopes: readonly ("account.read" | "devices.manage" | "catalog.read" | "catalog.write" | "catalog.publish" | "users.manage" | "reports.read")[];
};

// ---- voice-audio-manifest.v1.schema.json

/** Metadata của complete immutable WAV artifact đã ready; không phải lệnh phát. HTTP job key là canonical unpadded base64url của UTF-8 voice_job_id, không nhận arbitrary URL/path. Cross-field WAV/sample/duration/hash invariants tại events/voice-playback.v1.md. */
export type VoiceAudioManifest = {
  readonly schema_version: 1;
  readonly session_id: OpaqueId;
  readonly round_id: OpaqueId;
  readonly voice_job_id: OpaqueId;
  readonly format: "wav_pcm_s16le";
  readonly content_type: "audio/wav";
  readonly sample_rate_hz: 24000;
  readonly channels: 1;
  readonly bits_per_sample: 16;
  readonly sample_count: number;
  readonly duration_ms: number;
  readonly byte_length: number;
  readonly audio_sha256: string;
};

// ---- voice-mute-command.v1.schema.json

/** Absolute voice mute setting. Require the runtime ID and revision read from GET /control/voice-mute. Retry the same command unchanged. */
export type VoiceMuteCommand = {
  readonly schema_version: 1;
  readonly command_id: OpaqueId;
  readonly runtime_id: OpaqueId;
  readonly expected_revision: number;
  readonly is_muted: boolean;
};

// ---- voice-mute-result.v1.schema.json

/** Accepted/duplicate carry the original receipt state; rejected carries current state. Apply replies only in the same runtime and never replace a newer revision. */
export type VoiceMuteResult = {
  readonly schema_version: 1;
  readonly command_id: OpaqueId;
  readonly outcome: "accepted" | "duplicate" | "rejected";
  readonly state: VoiceMuteState;
  readonly error_code?: "runtime_mismatch" | "revision_mismatch" | "command_id_conflict" | "revision_exhausted";
};

// ---- voice-mute-state.v1.schema.json

/** Runtime-scoped voice mute. Reset to false/revision 0 on a new runtime; game recovery never resumes old audio. */
export type VoiceMuteState = {
  readonly schema_version: 1;
  readonly runtime_id: OpaqueId;
  readonly revision: number;
  readonly is_muted: boolean;
};

// ---- voice-playback-ack.v1.schema.json

/** Observation từ authenticated overlay playback owner, không phải GameCommand và không sửa RoundResult. Engine/Voice owner kiểm current session/round/job/client và dedup event_id; occurred_at/playback_elapsed_ms chỉ audit. */
export type VoicePlaybackAck = {
  readonly schema_version: 1;
  readonly event_id: OpaqueId;
  readonly session_id: OpaqueId;
  readonly round_id: OpaqueId;
  readonly voice_job_id: OpaqueId;
  readonly client_id: OpaqueId;
  readonly occurred_at: UtcTimestamp;
} & (
  | {
    readonly event_type: "playback_started";
    readonly failure_code?: "autoplay_blocked" | "media_error" | "decode_error" | "timeout" | "muted" | "interrupted";
    readonly playback_elapsed_ms: 0;
    }
  | {
    readonly event_type: "playback_completed";
    readonly failure_code?: "autoplay_blocked" | "media_error" | "decode_error" | "timeout" | "muted" | "interrupted";
    readonly playback_elapsed_ms: number;
    }
  | {
    readonly event_type: "playback_failed";
    readonly failure_code?: "autoplay_blocked" | "media_error" | "decode_error" | "timeout" | "muted" | "interrupted";
    readonly playback_elapsed_ms: number;
    }
);
