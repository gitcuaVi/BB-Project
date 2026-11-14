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
"use strict";export const validateCatalogGamePackPreviewResponse = validate20;const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:catalog-game-pack-preview-response:v1","title":"CatalogGamePackPreviewResponse","description":"Kiểm tra bản nháp trước khi publish (GET /v1/catalog/game-packs/{id}/preview). Có issue blocking → is_publishable = false.","type":"object","additionalProperties":false,"required":["schema_version","game_pack_id","question_count","enabled_question_count","is_publishable","issues"],"properties":{"schema_version":{"const":1},"game_pack_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"question_count":{"type":"integer","minimum":0,"maximum":2147483647},"enabled_question_count":{"type":"integer","minimum":0,"maximum":2147483647},"is_publishable":{"type":"boolean"},"issues":{"type":"array","maxItems":1000,"items":{"type":"object","additionalProperties":false,"required":["severity","code","question_ids"],"properties":{"severity":{"type":"string","enum":["blocking","warning"]},"code":{"type":"string","enum":["no_enabled_questions","image_asset_missing","duplicate_prompt","duplicate_answer"]},"question_ids":{"type":"array","maxItems":500,"uniqueItems":true,"items":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"}}}}}}};const schema33 = {"type":"string","minLength":1,"maxLength":256};const func1 = (value) => Array.from(value).length;const func0 = jsonEqual;function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){/*# sourceURL="urn:live-quiz-studio:contracts:catalog-game-pack-preview-response:v1" */;let vErrors = null;let errors = 0;const evaluated0 = validate20.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if(((((((data.schema_version === undefined) && (missing0 = "schema_version")) || ((data.game_pack_id === undefined) && (missing0 = "game_pack_id"))) || ((data.question_count === undefined) && (missing0 = "question_count"))) || ((data.enabled_question_count === undefined) && (missing0 = "enabled_question_count"))) || ((data.is_publishable === undefined) && (missing0 = "is_publishable"))) || ((data.issues === undefined) && (missing0 = "issues"))){validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];return false;}else {const _errs1 = errors;for(const key0 in data){if(!((((((key0 === "schema_version") || (key0 === "game_pack_id")) || (key0 === "question_count")) || (key0 === "enabled_question_count")) || (key0 === "is_publishable")) || (key0 === "issues"))){validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs1 === errors){if(data.schema_version !== undefined){const _errs2 = errors;if(1 !== data.schema_version){validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];return false;}var valid0 = _errs2 === errors;}else {var valid0 = true;}if(valid0){if(data.game_pack_id !== undefined){let data1 = data.game_pack_id;const _errs3 = errors;const _errs4 = errors;if(errors === _errs4){if(typeof data1 === "string"){if(func1(data1) > 256){validate20.errors = [{instancePath:instancePath+"/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func1(data1) < 1){validate20.errors = [{instancePath:instancePath+"/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid0 = _errs3 === errors;}else {var valid0 = true;}if(valid0){if(data.question_count !== undefined){let data2 = data.question_count;const _errs6 = errors;if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){validate20.errors = [{instancePath:instancePath+"/question_count",schemaPath:"#/properties/question_count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs6){if((typeof data2 == "number") && (isFinite(data2))){if(data2 > 2147483647 || isNaN(data2)){validate20.errors = [{instancePath:instancePath+"/question_count",schemaPath:"#/properties/question_count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];return false;}else {if(data2 < 0 || isNaN(data2)){validate20.errors = [{instancePath:instancePath+"/question_count",schemaPath:"#/properties/question_count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];return false;}}}}var valid0 = _errs6 === errors;}else {var valid0 = true;}if(valid0){if(data.enabled_question_count !== undefined){let data3 = data.enabled_question_count;const _errs8 = errors;if(!(((typeof data3 == "number") && (!(data3 % 1) && !isNaN(data3))) && (isFinite(data3)))){validate20.errors = [{instancePath:instancePath+"/enabled_question_count",schemaPath:"#/properties/enabled_question_count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs8){if((typeof data3 == "number") && (isFinite(data3))){if(data3 > 2147483647 || isNaN(data3)){validate20.errors = [{instancePath:instancePath+"/enabled_question_count",schemaPath:"#/properties/enabled_question_count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];return false;}else {if(data3 < 0 || isNaN(data3)){validate20.errors = [{instancePath:instancePath+"/enabled_question_count",schemaPath:"#/properties/enabled_question_count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];return false;}}}}var valid0 = _errs8 === errors;}else {var valid0 = true;}if(valid0){if(data.is_publishable !== undefined){const _errs10 = errors;if(typeof data.is_publishable !== "boolean"){validate20.errors = [{instancePath:instancePath+"/is_publishable",schemaPath:"#/properties/is_publishable/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];return false;}var valid0 = _errs10 === errors;}else {var valid0 = true;}if(valid0){if(data.issues !== undefined){let data5 = data.issues;const _errs12 = errors;if(errors === _errs12){if(Array.isArray(data5)){if(data5.length > 1000){validate20.errors = [{instancePath:instancePath+"/issues",schemaPath:"#/properties/issues/maxItems",keyword:"maxItems",params:{limit: 1000},message:"must NOT have more than 1000 items"}];return false;}else {var valid2 = true;const len0 = data5.length;for(let i0=0; i0<len0; i0++){let data6 = data5[i0];const _errs14 = errors;if(errors === _errs14){if(data6 && typeof data6 == "object" && !Array.isArray(data6)){let missing1;if((((data6.severity === undefined) && (missing1 = "severity")) || ((data6.code === undefined) && (missing1 = "code"))) || ((data6.question_ids === undefined) && (missing1 = "question_ids"))){validate20.errors = [{instancePath:instancePath+"/issues/" + i0,schemaPath:"#/properties/issues/items/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];return false;}else {const _errs16 = errors;for(const key1 in data6){if(!(((key1 === "severity") || (key1 === "code")) || (key1 === "question_ids"))){validate20.errors = [{instancePath:instancePath+"/issues/" + i0,schemaPath:"#/properties/issues/items/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];return false;break;}}if(_errs16 === errors){if(data6.severity !== undefined){let data7 = data6.severity;const _errs17 = errors;if(typeof data7 !== "string"){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/severity",schemaPath:"#/properties/issues/items/properties/severity/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((data7 === "blocking") || (data7 === "warning"))){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/severity",schemaPath:"#/properties/issues/items/properties/severity/enum",keyword:"enum",params:{allowedValues: schema31.properties.issues.items.properties.severity.enum},message:"must be equal to one of the allowed values"}];return false;}var valid3 = _errs17 === errors;}else {var valid3 = true;}if(valid3){if(data6.code !== undefined){let data8 = data6.code;const _errs19 = errors;if(typeof data8 !== "string"){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/code",schemaPath:"#/properties/issues/items/properties/code/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((((data8 === "no_enabled_questions") || (data8 === "image_asset_missing")) || (data8 === "duplicate_prompt")) || (data8 === "duplicate_answer"))){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/code",schemaPath:"#/properties/issues/items/properties/code/enum",keyword:"enum",params:{allowedValues: schema31.properties.issues.items.properties.code.enum},message:"must be equal to one of the allowed values"}];return false;}var valid3 = _errs19 === errors;}else {var valid3 = true;}if(valid3){if(data6.question_ids !== undefined){let data9 = data6.question_ids;const _errs21 = errors;if(errors === _errs21){if(Array.isArray(data9)){if(data9.length > 500){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids",schemaPath:"#/properties/issues/items/properties/question_ids/maxItems",keyword:"maxItems",params:{limit: 500},message:"must NOT have more than 500 items"}];return false;}else {var valid4 = true;const len1 = data9.length;for(let i1=0; i1<len1; i1++){let data10 = data9[i1];const _errs23 = errors;const _errs24 = errors;if(errors === _errs24){if(typeof data10 === "string"){if(func1(data10) > 256){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids/" + i1,schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func1(data10) < 1){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids/" + i1,schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids/" + i1,schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid4 = _errs23 === errors;if(!valid4){break;}}if(valid4){let i2 = data9.length;let j0;if(i2 > 1){outer0:for(;i2--;){for(j0 = i2; j0--;){if(func0(data9[i2], data9[j0])){validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids",schemaPath:"#/properties/issues/items/properties/question_ids/uniqueItems",keyword:"uniqueItems",params:{i: i2, j: j0},message:"must NOT have duplicate items (items ## "+j0+" and "+i2+" are identical)"}];return false;break outer0;}}}}}}}else {validate20.errors = [{instancePath:instancePath+"/issues/" + i0+"/question_ids",schemaPath:"#/properties/issues/items/properties/question_ids/type",keyword:"type",params:{type: "array"},message:"must be array"}];return false;}}var valid3 = _errs21 === errors;}else {var valid3 = true;}}}}}}else {validate20.errors = [{instancePath:instancePath+"/issues/" + i0,schemaPath:"#/properties/issues/items/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}var valid2 = _errs14 === errors;if(!valid2){break;}}}}else {validate20.errors = [{instancePath:instancePath+"/issues",schemaPath:"#/properties/issues/type",keyword:"type",params:{type: "array"},message:"must be array"}];return false;}}var valid0 = _errs12 === errors;}else {var valid0 = true;}}}}}}}}}else {validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate20.errors = vErrors;return errors === 0;}validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};