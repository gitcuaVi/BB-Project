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
"use strict";export const validateUserTokenResponse = validate20;const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:user-token-response:v1","title":"UserTokenResponse","description":"Cặp token của người dùng web. Scope suy ra từ role (least privilege); access token sống ngắn, refresh token xoay vòng.","type":"object","additionalProperties":false,"required":["schema_version","user_id","role","token_type","access_token","access_token_expires_in_s","refresh_token","refresh_token_expires_at","scopes"],"properties":{"schema_version":{"const":1},"user_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"role":{"type":"string","enum":["admin","editor","streamer"]},"token_type":{"const":"Bearer"},"access_token":{"$ref":"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token"},"access_token_expires_in_s":{"type":"integer","minimum":60,"maximum":3600},"refresh_token":{"$ref":"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token"},"refresh_token_expires_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"scopes":{"type":"array","minItems":1,"uniqueItems":true,"items":{"type":"string","enum":["account.read","devices.manage","catalog.read","catalog.write","catalog.publish","users.manage","reports.read"]}}}};const schema33 = {"type":"string","minLength":1,"maxLength":256};const schema35 = {"description":"Token opaque. Chỉ lưu trong credential vault; không log, không đưa vào SQLite plaintext hay frontend bundle.","type":"string","minLength":32,"maxLength":4096,"pattern":"^[A-Za-z0-9._~+/=-]+$"};const schema37 = {"description":"UTC ISO-8601 với hậu tố Z.","type":"string","format":"date-time","pattern":"Z$"};const func1 = Object.prototype.hasOwnProperty;const func2 = (value) => Array.from(value).length;const pattern4 = new RegExp("^[A-Za-z0-9._~+/=-]+$", "u");const pattern6 = new RegExp("Z$", "u");const formats0 = fullFormats["date-time"];function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){/*# sourceURL="urn:live-quiz-studio:contracts:user-token-response:v1" */;let vErrors = null;let errors = 0;const evaluated0 = validate20.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if((((((((((data.schema_version === undefined) && (missing0 = "schema_version")) || ((data.user_id === undefined) && (missing0 = "user_id"))) || ((data.role === undefined) && (missing0 = "role"))) || ((data.token_type === undefined) && (missing0 = "token_type"))) || ((data.access_token === undefined) && (missing0 = "access_token"))) || ((data.access_token_expires_in_s === undefined) && (missing0 = "access_token_expires_in_s"))) || ((data.refresh_token === undefined) && (missing0 = "refresh_token"))) || ((data.refresh_token_expires_at === undefined) && (missing0 = "refresh_token_expires_at"))) || ((data.scopes === undefined) && (missing0 = "scopes"))){validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];return false;}else {const _errs1 = errors;for(const key0 in data){if(!(func1.call(schema31.properties, key0))){validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs1 === errors){if(data.schema_version !== undefined){const _errs2 = errors;if(1 !== data.schema_version){validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];return false;}var valid0 = _errs2 === errors;}else {var valid0 = true;}if(valid0){if(data.user_id !== undefined){let data1 = data.user_id;const _errs3 = errors;const _errs4 = errors;if(errors === _errs4){if(typeof data1 === "string"){if(func2(data1) > 256){validate20.errors = [{instancePath:instancePath+"/user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data1) < 1){validate20.errors = [{instancePath:instancePath+"/user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs3 === errors;}else {var valid0 = true;}if(valid0){if(data.role !== undefined){let data2 = data.role;const _errs6 = errors;if(typeof data2 !== "string"){validate20.errors = [{instancePath:instancePath+"/role",schemaPath:"#/properties/role/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(((data2 === "admin") || (data2 === "editor")) || (data2 === "streamer"))){validate20.errors = [{instancePath:instancePath+"/role",schemaPath:"#/properties/role/enum",keyword:"enum",params:{allowedValues: schema31.properties.role.enum},message:"must be equal to one of the allowed values"}];return false;}var valid0 = _errs6 === errors;}else {var valid0 = true;}if(valid0){if(data.token_type !== undefined){const _errs8 = errors;if("Bearer" !== data.token_type){validate20.errors = [{instancePath:instancePath+"/token_type",schemaPath:"#/properties/token_type/const",keyword:"const",params:{allowedValue: "Bearer"},message:"must be equal to constant"}];return false;}var valid0 = _errs8 === errors;}else {var valid0 = true;}if(valid0){if(data.access_token !== undefined){let data4 = data.access_token;const _errs9 = errors;const _errs10 = errors;if(errors === _errs10){if(typeof data4 === "string"){if(func2(data4) > 4096){validate20.errors = [{instancePath:instancePath+"/access_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/maxLength",keyword:"maxLength",params:{limit: 4096},message:"must NOT have more than 4096 characters"}];return false;}else {if(func2(data4) < 32){validate20.errors = [{instancePath:instancePath+"/access_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/minLength",keyword:"minLength",params:{limit: 32},message:"must NOT have fewer than 32 characters"}];return false;}else {if(!pattern4.test(data4)){validate20.errors = [{instancePath:instancePath+"/access_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/pattern",keyword:"pattern",params:{pattern: "^[A-Za-z0-9._~+/=-]+$"},message:"must match pattern \""+"^[A-Za-z0-9._~+/=-]+$"+"\""}];return false;}}}}else {validate20.errors = [{instancePath:instancePath+"/access_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs9 === errors;}else {var valid0 = true;}if(valid0){if(data.access_token_expires_in_s !== undefined){let data5 = data.access_token_expires_in_s;const _errs12 = errors;if(!(((typeof data5 == "number") && (!(data5 % 1) && !isNaN(data5))) && (isFinite(data5)))){validate20.errors = [{instancePath:instancePath+"/access_token_expires_in_s",schemaPath:"#/properties/access_token_expires_in_s/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs12){if((typeof data5 == "number") && (isFinite(data5))){if(data5 > 3600 || isNaN(data5)){validate20.errors = [{instancePath:instancePath+"/access_token_expires_in_s",schemaPath:"#/properties/access_token_expires_in_s/maximum",keyword:"maximum",params:{comparison: "<=", limit: 3600},message:"must be <= 3600"}];return false;}else {if(data5 < 60 || isNaN(data5)){validate20.errors = [{instancePath:instancePath+"/access_token_expires_in_s",schemaPath:"#/properties/access_token_expires_in_s/minimum",keyword:"minimum",params:{comparison: ">=", limit: 60},message:"must be >= 60"}];return false;}}}}var valid0 = _errs12 === errors;}else {var valid0 = true;}if(valid0){if(data.refresh_token !== undefined){let data6 = data.refresh_token;const _errs14 = errors;const _errs15 = errors;if(errors === _errs15){if(typeof data6 === "string"){if(func2(data6) > 4096){validate20.errors = [{instancePath:instancePath+"/refresh_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/maxLength",keyword:"maxLength",params:{limit: 4096},message:"must NOT have more than 4096 characters"}];return false;}else {if(func2(data6) < 32){validate20.errors = [{instancePath:instancePath+"/refresh_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/minLength",keyword:"minLength",params:{limit: 32},message:"must NOT have fewer than 32 characters"}];return false;}else {if(!pattern4.test(data6)){validate20.errors = [{instancePath:instancePath+"/refresh_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/pattern",keyword:"pattern",params:{pattern: "^[A-Za-z0-9._~+/=-]+$"},message:"must match pattern \""+"^[A-Za-z0-9._~+/=-]+$"+"\""}];return false;}}}}else {validate20.errors = [{instancePath:instancePath+"/refresh_token",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/bearer_token/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs14 === errors;}else {var valid0 = true;}if(valid0){if(data.refresh_token_expires_at !== undefined){let data7 = data.refresh_token_expires_at;const _errs17 = errors;const _errs18 = errors;if(errors === _errs18){if(errors === _errs18){if(typeof data7 === "string"){if(!pattern6.test(data7)){validate20.errors = [{instancePath:instancePath+"/refresh_token_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data7))){validate20.errors = [{instancePath:instancePath+"/refresh_token_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/refresh_token_expires_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid0 = _errs17 === errors;}else {var valid0 = true;}if(valid0){if(data.scopes !== undefined){let data8 = data.scopes;const _errs20 = errors;if(errors === _errs20){if(Array.isArray(data8)){if(data8.length < 1){validate20.errors = [{instancePath:instancePath+"/scopes",schemaPath:"#/properties/scopes/minItems",keyword:"minItems",params:{limit: 1},message:"must NOT have fewer than 1 items"}];return false;}else {var valid5 = true;const len0 = data8.length;for(let i0=0; i0<len0; i0++){let data9 = data8[i0];const _errs22 = errors;if(typeof data9 !== "string"){validate20.errors = [{instancePath:instancePath+"/scopes/" + i0,schemaPath:"#/properties/scopes/items/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(((((((data9 === "account.read") || (data9 === "devices.manage")) || (data9 === "catalog.read")) || (data9 === "catalog.write")) || (data9 === "catalog.publish")) || (data9 === "users.manage")) || (data9 === "reports.read"))){validate20.errors = [{instancePath:instancePath+"/scopes/" + i0,schemaPath:"#/properties/scopes/items/enum",keyword:"enum",params:{allowedValues: schema31.properties.scopes.items.enum},message:"must be equal to one of the allowed values"}];return false;}var valid5 = _errs22 === errors;if(!valid5){break;}}if(valid5){let i1 = data8.length;let j0;if(i1 > 1){const indices0 = {};for(;i1--;){let item0 = data8[i1];if(typeof item0 !== "string"){continue;}if(typeof indices0[item0] == "number"){j0 = indices0[item0];validate20.errors = [{instancePath:instancePath+"/scopes",schemaPath:"#/properties/scopes/uniqueItems",keyword:"uniqueItems",params:{i: i1, j: j0},message:"must NOT have duplicate items (items ## "+j0+" and "+i1+" are identical)"}];return false;break;}indices0[item0] = i1;}}}}}else {validate20.errors = [{instancePath:instancePath+"/scopes",schemaPath:"#/properties/scopes/type",keyword:"type",params:{type: "array"},message:"must be array"}];return false;}}var valid0 = _errs20 === errors;}else {var valid0 = true;}}}}}}}}}}}}else {validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate20.errors = vErrors;return errors === 0;}validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};