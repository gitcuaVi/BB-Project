<?php

declare(strict_types=1);

namespace App\Http\Errors;

/**
 * Error code ổn định theo contracts/json-schema/cloud-api-error.v1. Mỗi code thuộc đúng một
 * category và một HTTP status; logic client chỉ dựa vào code.
 */
enum CloudErrorCode: string
{
    case InvalidRequest = 'invalid_request';
    case UnsupportedSchemaVersion = 'unsupported_schema_version';
    case InvalidToken = 'invalid_token';
    case TokenExpired = 'token_expired';
    case DeviceRevoked = 'device_revoked';
    case ActivationCodeInvalid = 'activation_code_invalid';
    case InvalidCredentials = 'invalid_credentials';
    case InsufficientScope = 'insufficient_scope';
    case DeviceNotFound = 'device_not_found';
    case StudioVersionUnsupported = 'studio_version_unsupported';
    case RateLimited = 'rate_limited';
    case ServiceUnavailable = 'service_unavailable';
    case InternalError = 'internal_error';
    case QuestionInvalid = 'question_invalid';
    case AssetInvalid = 'asset_invalid';
    case CatalogItemNotFound = 'catalog_item_not_found';
    case GamePackArchived = 'game_pack_archived';
    case GamePackNotPublishable = 'game_pack_not_publishable';
    case PackageNotFound = 'package_not_found';
    case PackageFileNotFound = 'package_file_not_found';
    case SyncCursorExpired = 'sync_cursor_expired';
    case RangeNotSatisfiable = 'range_not_satisfiable';
    case SummaryInconsistent = 'summary_inconsistent';
    case SummaryConflict = 'summary_conflict';
    case EntitlementRequired = 'entitlement_required';
    case UserNotFound = 'user_not_found';

    public function category(): string
    {
        return match ($this) {
            self::InvalidRequest, self::UnsupportedSchemaVersion, self::QuestionInvalid, self::AssetInvalid,
            self::SummaryInconsistent => 'validation',
            self::InvalidToken, self::TokenExpired, self::DeviceRevoked, self::ActivationCodeInvalid,
            self::InvalidCredentials, self::InsufficientScope, self::EntitlementRequired => 'unauthorized',
            self::DeviceNotFound, self::CatalogItemNotFound, self::PackageNotFound, self::PackageFileNotFound,
            self::UserNotFound => 'not_found',
            self::StudioVersionUnsupported, self::GamePackArchived, self::GamePackNotPublishable,
            self::SyncCursorExpired, self::RangeNotSatisfiable, self::SummaryConflict => 'conflict',
            self::RateLimited, self::ServiceUnavailable => 'unavailable',
            self::InternalError => 'internal',
        };
    }

    public function httpStatus(): int
    {
        return match ($this) {
            self::InvalidRequest, self::UnsupportedSchemaVersion => 400,
            self::InsufficientScope, self::EntitlementRequired => 403,
            self::InvalidToken, self::TokenExpired, self::DeviceRevoked, self::ActivationCodeInvalid,
            self::InvalidCredentials => 401,
            self::QuestionInvalid, self::AssetInvalid, self::SummaryInconsistent => 422,
            self::DeviceNotFound, self::CatalogItemNotFound, self::PackageNotFound, self::PackageFileNotFound,
            self::UserNotFound => 404,
            self::StudioVersionUnsupported, self::GamePackArchived, self::GamePackNotPublishable, self::SummaryConflict => 409,
            self::SyncCursorExpired => 410,
            self::RangeNotSatisfiable => 416,
            self::RateLimited => 429,
            self::ServiceUnavailable => 503,
            self::InternalError => 500,
        };
    }

    public function isRetryable(): bool
    {
        return in_array($this->category(), ['unavailable', 'timeout', 'internal'], true);
    }
}
