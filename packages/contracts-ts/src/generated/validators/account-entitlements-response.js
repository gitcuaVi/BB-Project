// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.
/* eslint-disable */
// @ts-nocheck
/*
 * date-time và uri: trích từ ajv-formats (https://github.com/ajv-validator/ajv-formats),
 * MIT License, Copyright (c) 2020 Evgeny Poberezkin.
 */
function isLeapYear(year) {
    // https://tools.ietf.org/html/rfc3339#appendix-C
    return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}
const DATE = /^(\d\d\d\d)-(\d\d)-(\d\d)$/;
const DAYS = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
function date(str) {
    // full-date from http://tools.ietf.org/html/rfc3339#section-5.6
    const matches = DATE.exec(str);
    if (!matches)
        return false;
    const year = +matches[1];
    const month = +matches[2];
    const day = +matches[3];
    return (month >= 1 &&
        month <= 12 &&
        day >= 1 &&
        day <= (month === 2 && isLeapYear(year) ? 29 : DAYS[month]));
}
function compareDate(d1, d2) {
    if (!(d1 && d2))
        return undefined;
    if (d1 > d2)
        return 1;
    if (d1 < d2)
        return -1;
    return 0;
}
const TIME = /^(\d\d):(\d\d):(\d\d(?:\.\d+)?)(z|([+-])(\d\d)(?::?(\d\d))?)?$/i;
function getTime(strictTimeZone) {
    return function time(str) {
        const matches = TIME.exec(str);
        if (!matches)
            return false;
        const hr = +matches[1];
        const min = +matches[2];
        const sec = +matches[3];
        const tz = matches[4];
        const tzSign = matches[5] === "-" ? -1 : 1;
        const tzH = +(matches[6] || 0);
        const tzM = +(matches[7] || 0);
        if (tzH > 23 || tzM > 59 || (strictTimeZone && !tz))
            return false;
        if (hr <= 23 && min <= 59 && sec < 60)
            return true;
        // leap second
        const utcMin = min - tzM * tzSign;
        const utcHr = hr - tzH * tzSign - (utcMin < 0 ? 1 : 0);
        return (utcHr === 23 || utcHr === -1) && (utcMin === 59 || utcMin === -1) && sec < 61;
    };
}
function compareTime(s1, s2) {
    if (!(s1 && s2))
        return undefined;
    const t1 = new Date("2020-01-01T" + s1).valueOf();
    const t2 = new Date("2020-01-01T" + s2).valueOf();
    if (!(t1 && t2))
        return undefined;
    return t1 - t2;
}
function compareIsoTime(t1, t2) {
    if (!(t1 && t2))
        return undefined;
    const a1 = TIME.exec(t1);
    const a2 = TIME.exec(t2);
    if (!(a1 && a2))
        return undefined;
    t1 = a1[1] + a1[2] + a1[3];
    t2 = a2[1] + a2[2] + a2[3];
    if (t1 > t2)
        return 1;
    if (t1 < t2)
        return -1;
    return 0;
}
const DATE_TIME_SEPARATOR = /t|\s/i;
function getDateTime(strictTimeZone) {
    const time = getTime(strictTimeZone);
    return function date_time(str) {
        // http://tools.ietf.org/html/rfc3339#section-5.6
        const dateTime = str.split(DATE_TIME_SEPARATOR);
        return dateTime.length === 2 && date(dateTime[0]) && time(dateTime[1]);
    };
}
function compareDateTime(dt1, dt2) {
    if (!(dt1 && dt2))
        return undefined;
    const d1 = new Date(dt1).valueOf();
    const d2 = new Date(dt2).valueOf();
    if (!(d1 && d2))
        return undefined;
    return d1 - d2;
}
function compareIsoDateTime(dt1, dt2) {
    if (!(dt1 && dt2))
        return undefined;
    const [d1, t1] = dt1.split(DATE_TIME_SEPARATOR);
    const [d2, t2] = dt2.split(DATE_TIME_SEPARATOR);
    const res = compareDate(d1, d2);
    if (res === undefined)
        return undefined;
    return res || compareTime(t1, t2);
}
const NOT_URI_FRAGMENT = /\/|:/;
const URI = /^(?:[a-z][a-z0-9+\-.]*:)(?:\/?\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:]|%[0-9a-f]{2})*@)?(?:\[(?:(?:(?:(?:[0-9a-f]{1,4}:){6}|::(?:[0-9a-f]{1,4}:){5}|(?:[0-9a-f]{1,4})?::(?:[0-9a-f]{1,4}:){4}|(?:(?:[0-9a-f]{1,4}:){0,1}[0-9a-f]{1,4})?::(?:[0-9a-f]{1,4}:){3}|(?:(?:[0-9a-f]{1,4}:){0,2}[0-9a-f]{1,4})?::(?:[0-9a-f]{1,4}:){2}|(?:(?:[0-9a-f]{1,4}:){0,3}[0-9a-f]{1,4})?::[0-9a-f]{1,4}:|(?:(?:[0-9a-f]{1,4}:){0,4}[0-9a-f]{1,4})?::)(?:[0-9a-f]{1,4}:[0-9a-f]{1,4}|(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?))|(?:(?:[0-9a-f]{1,4}:){0,5}[0-9a-f]{1,4})?::[0-9a-f]{1,4}|(?:(?:[0-9a-f]{1,4}:){0,6}[0-9a-f]{1,4})?::)|[Vv][0-9a-f]+\.[a-z0-9\-._~!$&'()*+,;=:]+)\]|(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)|(?:[a-z0-9\-._~!$&'()*+,;=]|%[0-9a-f]{2})*)(?::\d*)?(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*|\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)?|(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)(?:\?(?:[a-z0-9\-._~!$&'()*+,;=:@/?]|%[0-9a-f]{2})*)?(?:#(?:[a-z0-9\-._~!$&'()*+,;=:@/?]|%[0-9a-f]{2})*)?$/i;
function uri(str) {
    // http://jmrware.com/articles/2009/uri_regexp/URI_regex.html + optional protocol + required "."
    return NOT_URI_FRAGMENT.test(str) && URI.test(str);
}
const fullFormats = { "date-time": { validate: getDateTime(true) }, uri };
function jsonEqual(left, right) {
  if (left === right) return true;
  if (typeof left !== "object" || typeof right !== "object" || left === null || right === null) return false;
  if (Array.isArray(left) !== Array.isArray(right)) return false;
  const leftKeys = Object.keys(left);
  if (leftKeys.length !== Object.keys(right).length) return false;
  return leftKeys.every((key) => Object.prototype.hasOwnProperty.call(right, key) && jsonEqual(left[key], right[key]));
}
"use strict";export const validateAccountEntitlementsResponse = validate20;const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:account-entitlements-response:v1","title":"AccountEntitlementsResponse","description":"Quyền hiện tại của một tài khoản (GET /v1/me/entitlements, /v1/admin/users/{id}/entitlements). Không ký; Studio dùng entitlement-snapshot.","type":"object","additionalProperties":false,"required":["schema_version","account_id","plan","plan_source","capabilities","grants"],"properties":{"schema_version":{"const":1},"account_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"plan":{"type":"string","enum":["free","pro"]},"plan_expires_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"plan_source":{"description":"default: chưa có subscription. manual: admin cấp. billing: từ billing provider.","type":"string","enum":["default","manual","billing"]},"capabilities":{"$ref":"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities"},"grants":{"type":"array","maxItems":1000,"items":{"$ref":"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/grant"}}}};const schema33 = {"type":"string","minLength":1,"maxLength":256};const schema34 = {"description":"UTC ISO-8601 với hậu tố Z.","type":"string","format":"date-time","pattern":"Z$"};const schema41 = {"description":"Giới hạn và quyền mà Studio áp dụng. Server suy ra từ plan + grant; Studio không bao giờ tự nâng.","type":"object","additionalProperties":false,"required":["max_platforms","max_questions_per_session","ai_voice","custom_themes","all_premium_packs"],"properties":{"max_platforms":{"description":"Số nền tảng live kết nối cùng lúc trong một phiên.","type":"integer","minimum":1,"maximum":3},"max_questions_per_session":{"type":"integer","minimum":1,"maximum":500},"ai_voice":{"description":"Được dùng giọng đọc AI (ngoài fallback cục bộ).","type":"boolean"},"custom_themes":{"type":"boolean"},"all_premium_packs":{"description":"Mọi game pack access_tier = premium; không có thì cần grant game_pack riêng.","type":"boolean"}}};const func1 = (value) => Array.from(value).length;const formats0 = fullFormats["date-time"];const pattern4 = new RegExp("Z$", "u");const schema43 = {"description":"Quyền lẻ trên một mục cụ thể. Hết expires_at thì không còn hiệu lực.","type":"object","additionalProperties":false,"required":["kind","item_id"],"properties":{"kind":{"type":"string","enum":["game_pack","theme","voice"]},"item_id":{"description":"game_pack_id, theme id hoặc voice id.","$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"expires_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"}}};function validate26(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){let vErrors = null;let errors = 0;const evaluated0 = validate26.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if(((data.kind === undefined) && (missing0 = "kind")) || ((data.item_id === undefined) && (missing0 = "item_id"))){validate26.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];return false;}else {const _errs1 = errors;for(const key0 in data){if(!(((key0 === "kind") || (key0 === "item_id")) || (key0 === "expires_at"))){validate26.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs1 === errors){if(data.kind !== undefined){let data0 = data.kind;const _errs2 = errors;if(typeof data0 !== "string"){validate26.errors = [{instancePath:instancePath+"/kind",schemaPath:"#/properties/kind/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(((data0 === "game_pack") || (data0 === "theme")) || (data0 === "voice"))){validate26.errors = [{instancePath:instancePath+"/kind",schemaPath:"#/properties/kind/enum",keyword:"enum",params:{allowedValues: schema43.properties.kind.enum},message:"must be equal to one of the allowed values"}];return false;}var valid0 = _errs2 === errors;}else {var valid0 = true;}if(valid0){if(data.item_id !== undefined){let data1 = data.item_id;const _errs4 = errors;const _errs5 = errors;if(errors === _errs5){if(typeof data1 === "string"){if(func1(data1) > 256){validate26.errors = [{instancePath:instancePath+"/item_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func1(data1) < 1){validate26.errors = [{instancePath:instancePath+"/item_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate26.errors = [{instancePath:instancePath+"/item_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs4 === errors;}else {var valid0 = true;}if(valid0){if(data.expires_at !== undefined){let data2 = data.expires_at;const _errs7 = errors;const _errs8 = errors;if(errors === _errs8){if(errors === _errs8){if(typeof data2 === "string"){if(!pattern4.test(data2)){validate26.errors = [{instancePath:instancePath+"/expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data2))){validate26.errors = [{instancePath:instancePath+"/expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate26.errors = [{instancePath:instancePath+"/expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid0 = _errs7 === errors;}else {var valid0 = true;}}}}}}else {validate26.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate26.errors = vErrors;return errors === 0;}validate26.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){/*# sourceURL="urn:live-quiz-studio:contracts:account-entitlements-response:v1" */;let vErrors = null;let errors = 0;const evaluated0 = validate20.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if(((((((data.schema_version === undefined) && (missing0 = "schema_version")) || ((data.account_id === undefined) && (missing0 = "account_id"))) || ((data.plan === undefined) && (missing0 = "plan"))) || ((data.plan_source === undefined) && (missing0 = "plan_source"))) || ((data.capabilities === undefined) && (missing0 = "capabilities"))) || ((data.grants === undefined) && (missing0 = "grants"))){validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];return false;}else {const _errs1 = errors;for(const key0 in data){if(!(((((((key0 === "schema_version") || (key0 === "account_id")) || (key0 === "plan")) || (key0 === "plan_expires_at")) || (key0 === "plan_source")) || (key0 === "capabilities")) || (key0 === "grants"))){validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs1 === errors){if(data.schema_version !== undefined){const _errs2 = errors;if(1 !== data.schema_version){validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];return false;}var valid0 = _errs2 === errors;}else {var valid0 = true;}if(valid0){if(data.account_id !== undefined){let data1 = data.account_id;const _errs3 = errors;const _errs4 = errors;if(errors === _errs4){if(typeof data1 === "string"){if(func1(data1) > 256){validate20.errors = [{instancePath:instancePath+"/account_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func1(data1) < 1){validate20.errors = [{instancePath:instancePath+"/account_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/account_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs3 === errors;}else {var valid0 = true;}if(valid0){if(data.plan !== undefined){let data2 = data.plan;const _errs6 = errors;if(typeof data2 !== "string"){validate20.errors = [{instancePath:instancePath+"/plan",schemaPath:"#/properties/plan/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((data2 === "free") || (data2 === "pro"))){validate20.errors = [{instancePath:instancePath+"/plan",schemaPath:"#/properties/plan/enum",keyword:"enum",params:{allowedValues: schema31.properties.plan.enum},message:"must be equal to one of the allowed values"}];return false;}var valid0 = _errs6 === errors;}else {var valid0 = true;}if(valid0){if(data.plan_expires_at !== undefined){let data3 = data.plan_expires_at;const _errs8 = errors;const _errs9 = errors;if(errors === _errs9){if(errors === _errs9){if(typeof data3 === "string"){if(!pattern4.test(data3)){validate20.errors = [{instancePath:instancePath+"/plan_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data3))){validate20.errors = [{instancePath:instancePath+"/plan_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/plan_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid0 = _errs8 === errors;}else {var valid0 = true;}if(valid0){if(data.plan_source !== undefined){let data4 = data.plan_source;const _errs11 = errors;if(typeof data4 !== "string"){validate20.errors = [{instancePath:instancePath+"/plan_source",schemaPath:"#/properties/plan_source/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(((data4 === "default") || (data4 === "manual")) || (data4 === "billing"))){validate20.errors = [{instancePath:instancePath+"/plan_source",schemaPath:"#/properties/plan_source/enum",keyword:"enum",params:{allowedValues: schema31.properties.plan_source.enum},message:"must be equal to one of the allowed values"}];return false;}var valid0 = _errs11 === errors;}else {var valid0 = true;}if(valid0){if(data.capabilities !== undefined){let data5 = data.capabilities;const _errs13 = errors;const _errs14 = errors;if(errors === _errs14){if(data5 && typeof data5 == "object" && !Array.isArray(data5)){let missing1;if((((((data5.max_platforms === undefined) && (missing1 = "max_platforms")) || ((data5.max_questions_per_session === undefined) && (missing1 = "max_questions_per_session"))) || ((data5.ai_voice === undefined) && (missing1 = "ai_voice"))) || ((data5.custom_themes === undefined) && (missing1 = "custom_themes"))) || ((data5.all_premium_packs === undefined) && (missing1 = "all_premium_packs"))){validate20.errors = [{instancePath:instancePath+"/capabilities",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];return false;}else {const _errs16 = errors;for(const key1 in data5){if(!(((((key1 === "max_platforms") || (key1 === "max_questions_per_session")) || (key1 === "ai_voice")) || (key1 === "custom_themes")) || (key1 === "all_premium_packs"))){validate20.errors = [{instancePath:instancePath+"/capabilities",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];return false;break;}}if(_errs16 === errors){if(data5.max_platforms !== undefined){let data6 = data5.max_platforms;const _errs17 = errors;if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){validate20.errors = [{instancePath:instancePath+"/capabilities/max_platforms",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_platforms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs17){if((typeof data6 == "number") && (isFinite(data6))){if(data6 > 3 || isNaN(data6)){validate20.errors = [{instancePath:instancePath+"/capabilities/max_platforms",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_platforms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 3},message:"must be <= 3"}];return false;}else {if(data6 < 1 || isNaN(data6)){validate20.errors = [{instancePath:instancePath+"/capabilities/max_platforms",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_platforms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];return false;}}}}var valid4 = _errs17 === errors;}else {var valid4 = true;}if(valid4){if(data5.max_questions_per_session !== undefined){let data7 = data5.max_questions_per_session;const _errs19 = errors;if(!(((typeof data7 == "number") && (!(data7 % 1) && !isNaN(data7))) && (isFinite(data7)))){validate20.errors = [{instancePath:instancePath+"/capabilities/max_questions_per_session",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_questions_per_session/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs19){if((typeof data7 == "number") && (isFinite(data7))){if(data7 > 500 || isNaN(data7)){validate20.errors = [{instancePath:instancePath+"/capabilities/max_questions_per_session",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_questions_per_session/maximum",keyword:"maximum",params:{comparison: "<=", limit: 500},message:"must be <= 500"}];return false;}else {if(data7 < 1 || isNaN(data7)){validate20.errors = [{instancePath:instancePath+"/capabilities/max_questions_per_session",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/max_questions_per_session/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];return false;}}}}var valid4 = _errs19 === errors;}else {var valid4 = true;}if(valid4){if(data5.ai_voice !== undefined){const _errs21 = errors;if(typeof data5.ai_voice !== "boolean"){validate20.errors = [{instancePath:instancePath+"/capabilities/ai_voice",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/ai_voice/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];return false;}var valid4 = _errs21 === errors;}else {var valid4 = true;}if(valid4){if(data5.custom_themes !== undefined){const _errs23 = errors;if(typeof data5.custom_themes !== "boolean"){validate20.errors = [{instancePath:instancePath+"/capabilities/custom_themes",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/custom_themes/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];return false;}var valid4 = _errs23 === errors;}else {var valid4 = true;}if(valid4){if(data5.all_premium_packs !== undefined){const _errs25 = errors;if(typeof data5.all_premium_packs !== "boolean"){validate20.errors = [{instancePath:instancePath+"/capabilities/all_premium_packs",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/properties/all_premium_packs/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];return false;}var valid4 = _errs25 === errors;}else {var valid4 = true;}}}}}}}}else {validate20.errors = [{instancePath:instancePath+"/capabilities",schemaPath:"urn:live-quiz-studio:contracts:entitlement-snapshot:v1#/$defs/capabilities/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}var valid0 = _errs13 === errors;}else {var valid0 = true;}if(valid0){if(data.grants !== undefined){let data11 = data.grants;const _errs27 = errors;if(errors === _errs27){if(Array.isArray(data11)){if(data11.length > 1000){validate20.errors = [{instancePath:instancePath+"/grants",schemaPath:"#/properties/grants/maxItems",keyword:"maxItems",params:{limit: 1000},message:"must NOT have more than 1000 items"}];return false;}else {var valid5 = true;const len0 = data11.length;for(let i0=0; i0<len0; i0++){const _errs29 = errors;if(!(validate26(data11[i0], {instancePath:instancePath+"/grants/" + i0,parentData:data11,parentDataProperty:i0,rootData,dynamicAnchors}))){vErrors = vErrors === null ? validate26.errors : vErrors.concat(validate26.errors);errors = vErrors.length;}var valid5 = _errs29 === errors;if(!valid5){break;}}}}else {validate20.errors = [{instancePath:instancePath+"/grants",schemaPath:"#/properties/grants/type",keyword:"type",params:{type: "array"},message:"must be array"}];return false;}}var valid0 = _errs27 === errors;}else {var valid0 = true;}}}}}}}}}}else {validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate20.errors = vErrors;return errors === 0;}validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};