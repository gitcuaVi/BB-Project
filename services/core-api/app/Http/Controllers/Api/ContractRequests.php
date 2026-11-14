<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api;

use App\Contracts\ContractValidator;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use Illuminate\Http\Request;
use stdClass;

/** Validate request body bằng JSON Schema của contract trước khi controller dùng. */
trait ContractRequests
{
    protected function contractBody(Request $request, ContractValidator $validator, string $contract): stdClass
    {
        $data = ContractValidator::decode($request->getContent());
        if (! $data instanceof stdClass) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest);
        }
        if (isset($data->schema_version) && $data->schema_version !== 1) {
            throw new CloudApiException(CloudErrorCode::UnsupportedSchemaVersion);
        }
        if (! $validator->isValid($contract, $data)) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest);
        }

        return $data;
    }
}
