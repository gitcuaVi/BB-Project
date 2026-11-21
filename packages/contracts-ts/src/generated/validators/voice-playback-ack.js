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
"use strict";export const validateVoicePlaybackAck = validate20;const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:voice-playback-ack:v1","title":"VoicePlaybackAck","description":"Observation từ authenticated overlay playback owner, không phải GameCommand và không sửa RoundResult. Engine/Voice owner kiểm current session/round/job/client và dedup event_id; occurred_at/playback_elapsed_ms chỉ audit.","type":"object","additionalProperties":false,"required":["schema_version","event_id","event_type","session_id","round_id","voice_job_id","client_id","occurred_at","playback_elapsed_ms"],"properties":{"schema_version":{"const":1},"event_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"event_type":{"type":"string","enum":["playback_started","playback_completed","playback_failed"]},"session_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"voice_job_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"client_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"occurred_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"playback_elapsed_ms":{"type":"integer","minimum":0,"maximum":30000},"failure_code":{"type":"string","enum":["autoplay_blocked","media_error","decode_error","timeout","muted","interrupted"]}},"allOf":[{"if":{"properties":{"event_type":{"const":"playback_failed"}},"required":["event_type"]},"then":{"properties":{"failure_code":{"type":"string","enum":["autoplay_blocked","media_error","decode_error","timeout","muted","interrupted"]}},"required":["failure_code"]},"else":{"properties":{"failure_code":false}}},{"if":{"properties":{"event_type":{"const":"playback_started"}},"required":["event_type"]},"then":{"properties":{"playback_elapsed_ms":{"const":0}}}}]};const schema33 = {"type":"string","minLength":1,"maxLength":256};const schema38 = {"description":"UTC ISO-8601 với hậu tố Z.","type":"string","format":"date-time","pattern":"Z$"};const func1 = Object.prototype.hasOwnProperty;const func2 = (value) => Array.from(value).length;const formats0 = fullFormats["date-time"];const pattern4 = new RegExp("Z$", "u");function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){/*# sourceURL="urn:live-quiz-studio:contracts:voice-playback-ack:v1" */;let vErrors = null;let errors = 0;const evaluated0 = validate20.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}const _errs1 = errors;const _errs2 = errors;let valid1 = true;const _errs3 = errors;if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if((data.event_type === undefined) && (missing0 = "event_type")){const err0 = {};if(vErrors === null){vErrors = [err0];}else {vErrors.push(err0);}errors++;}else {if(data.event_type !== undefined){if("playback_failed" !== data.event_type){const err1 = {};if(vErrors === null){vErrors = [err1];}else {vErrors.push(err1);}errors++;}}}}var _valid0 = _errs3 === errors;errors = _errs2;if(vErrors !== null){if(_errs2){vErrors.length = _errs2;}else {vErrors = null;}}let ifClause0;if(_valid0){const _errs5 = errors;if(data && typeof data == "object" && !Array.isArray(data)){let missing1;if((data.failure_code === undefined) && (missing1 = "failure_code")){validate20.errors = [{instancePath,schemaPath:"#/allOf/0/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];return false;}else {if(data.failure_code !== undefined){let data1 = data.failure_code;if(typeof data1 !== "string"){validate20.errors = [{instancePath:instancePath+"/failure_code",schemaPath:"#/allOf/0/then/properties/failure_code/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((((((data1 === "autoplay_blocked") || (data1 === "media_error")) || (data1 === "decode_error")) || (data1 === "timeout")) || (data1 === "muted")) || (data1 === "interrupted"))){validate20.errors = [{instancePath:instancePath+"/failure_code",schemaPath:"#/allOf/0/then/properties/failure_code/enum",keyword:"enum",params:{allowedValues: schema31.allOf[0].then.properties.failure_code.enum},message:"must be equal to one of the allowed values"}];return false;}}}}var _valid0 = _errs5 === errors;valid1 = _valid0;if(valid1){var props0 = {};props0.failure_code = true;props0.event_type = true;}ifClause0 = "then";}else {const _errs8 = errors;if(data && typeof data == "object" && !Array.isArray(data)){if(data.failure_code !== undefined){validate20.errors = [{instancePath:instancePath+"/failure_code",schemaPath:"#/allOf/0/else/properties/failure_code/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];return false;}}var _valid0 = _errs8 === errors;valid1 = _valid0;if(valid1){if(props0 !== true){props0 = props0 || {};props0.failure_code = true;}}ifClause0 = "else";}if(!valid1){const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};if(vErrors === null){vErrors = [err2];}else {vErrors.push(err2);}errors++;validate20.errors = vErrors;return false;}var valid0 = _errs1 === errors;if(valid0){const _errs9 = errors;const _errs10 = errors;let valid5 = true;const _errs11 = errors;if(data && typeof data == "object" && !Array.isArray(data)){let missing2;if((data.event_type === undefined) && (missing2 = "event_type")){const err3 = {};if(vErrors === null){vErrors = [err3];}else {vErrors.push(err3);}errors++;}else {if(data.event_type !== undefined){if("playback_started" !== data.event_type){const err4 = {};if(vErrors === null){vErrors = [err4];}else {vErrors.push(err4);}errors++;}}}}var _valid1 = _errs11 === errors;errors = _errs10;if(vErrors !== null){if(_errs10){vErrors.length = _errs10;}else {vErrors = null;}}if(_valid1){const _errs13 = errors;if(data && typeof data == "object" && !Array.isArray(data)){if(data.playback_elapsed_ms !== undefined){if(0 !== data.playback_elapsed_ms){validate20.errors = [{instancePath:instancePath+"/playback_elapsed_ms",schemaPath:"#/allOf/1/then/properties/playback_elapsed_ms/const",keyword:"const",params:{allowedValue: 0},message:"must be equal to constant"}];return false;}}}var _valid1 = _errs13 === errors;valid5 = _valid1;if(valid5){var props1 = {};props1.playback_elapsed_ms = true;props1.event_type = true;}}if(!valid5){const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};if(vErrors === null){vErrors = [err5];}else {vErrors.push(err5);}errors++;validate20.errors = vErrors;return false;}var valid0 = _errs9 === errors;if(valid0){if(props0 !== true && props1 !== undefined){if(props1 === true){props0 = true;}else {props0 = props0 || {};Object.assign(props0, props1);}}}}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing3;if((((((((((data.schema_version === undefined) && (missing3 = "schema_version")) || ((data.event_id === undefined) && (missing3 = "event_id"))) || ((data.event_type === undefined) && (missing3 = "event_type"))) || ((data.session_id === undefined) && (missing3 = "session_id"))) || ((data.round_id === undefined) && (missing3 = "round_id"))) || ((data.voice_job_id === undefined) && (missing3 = "voice_job_id"))) || ((data.client_id === undefined) && (missing3 = "client_id"))) || ((data.occurred_at === undefined) && (missing3 = "occurred_at"))) || ((data.playback_elapsed_ms === undefined) && (missing3 = "playback_elapsed_ms"))){validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];return false;}else {const _errs15 = errors;for(const key0 in data){if(!(func1.call(schema31.properties, key0))){validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs15 === errors){if(data.schema_version !== undefined){const _errs16 = errors;if(1 !== data.schema_version){validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];return false;}var valid8 = _errs16 === errors;}else {var valid8 = true;}if(valid8){if(data.event_id !== undefined){let data6 = data.event_id;const _errs17 = errors;const _errs18 = errors;if(errors === _errs18){if(typeof data6 === "string"){if(func2(data6) > 256){validate20.errors = [{instancePath:instancePath+"/event_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data6) < 1){validate20.errors = [{instancePath:instancePath+"/event_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/event_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid8 = _errs17 === errors;}else {var valid8 = true;}if(valid8){if(data.event_type !== undefined){let data7 = data.event_type;const _errs20 = errors;if(typeof data7 !== "string"){validate20.errors = [{instancePath:instancePath+"/event_type",schemaPath:"#/properties/event_type/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(((data7 === "playback_started") || (data7 === "playback_completed")) || (data7 === "playback_failed"))){validate20.errors = [{instancePath:instancePath+"/event_type",schemaPath:"#/properties/event_type/enum",keyword:"enum",params:{allowedValues: schema31.properties.event_type.enum},message:"must be equal to one of the allowed values"}];return false;}var valid8 = _errs20 === errors;}else {var valid8 = true;}if(valid8){if(data.session_id !== undefined){let data8 = data.session_id;const _errs22 = errors;const _errs23 = errors;if(errors === _errs23){if(typeof data8 === "string"){if(func2(data8) > 256){validate20.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data8) < 1){validate20.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid8 = _errs22 === errors;}else {var valid8 = true;}if(valid8){if(data.round_id !== undefined){let data9 = data.round_id;const _errs25 = errors;const _errs26 = errors;if(errors === _errs26){if(typeof data9 === "string"){if(func2(data9) > 256){validate20.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data9) < 1){validate20.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid8 = _errs25 === errors;}else {var valid8 = true;}if(valid8){if(data.voice_job_id !== undefined){let data10 = data.voice_job_id;const _errs28 = errors;const _errs29 = errors;if(errors === _errs29){if(typeof data10 === "string"){if(func2(data10) > 256){validate20.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data10) < 1){validate20.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid8 = _errs28 === errors;}else {var valid8 = true;}if(valid8){if(data.client_id !== undefined){let data11 = data.client_id;const _errs31 = errors;const _errs32 = errors;if(errors === _errs32){if(typeof data11 === "string"){if(func2(data11) > 256){validate20.errors = [{instancePath:instancePath+"/client_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func2(data11) < 1){validate20.errors = [{instancePath:instancePath+"/client_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/client_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid8 = _errs31 === errors;}else {var valid8 = true;}if(valid8){if(data.occurred_at !== undefined){let data12 = data.occurred_at;const _errs34 = errors;const _errs35 = errors;if(errors === _errs35){if(errors === _errs35){if(typeof data12 === "string"){if(!pattern4.test(data12)){validate20.errors = [{instancePath:instancePath+"/occurred_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data12))){validate20.errors = [{instancePath:instancePath+"/occurred_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate20.errors = [{instancePath:instancePath+"/occurred_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid8 = _errs34 === errors;}else {var valid8 = true;}if(valid8){if(data.playback_elapsed_ms !== undefined){let data13 = data.playback_elapsed_ms;const _errs37 = errors;if(!(((typeof data13 == "number") && (!(data13 % 1) && !isNaN(data13))) && (isFinite(data13)))){validate20.errors = [{instancePath:instancePath+"/playback_elapsed_ms",schemaPath:"#/properties/playback_elapsed_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];return false;}if(errors === _errs37){if((typeof data13 == "number") && (isFinite(data13))){if(data13 > 30000 || isNaN(data13)){validate20.errors = [{instancePath:instancePath+"/playback_elapsed_ms",schemaPath:"#/properties/playback_elapsed_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 30000},message:"must be <= 30000"}];return false;}else {if(data13 < 0 || isNaN(data13)){validate20.errors = [{instancePath:instancePath+"/playback_elapsed_ms",schemaPath:"#/properties/playback_elapsed_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];return false;}}}}var valid8 = _errs37 === errors;}else {var valid8 = true;}if(valid8){if(data.failure_code !== undefined){let data14 = data.failure_code;const _errs39 = errors;if(typeof data14 !== "string"){validate20.errors = [{instancePath:instancePath+"/failure_code",schemaPath:"#/properties/failure_code/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((((((data14 === "autoplay_blocked") || (data14 === "media_error")) || (data14 === "decode_error")) || (data14 === "timeout")) || (data14 === "muted")) || (data14 === "interrupted"))){validate20.errors = [{instancePath:instancePath+"/failure_code",schemaPath:"#/properties/failure_code/enum",keyword:"enum",params:{allowedValues: schema31.properties.failure_code.enum},message:"must be equal to one of the allowed values"}];return false;}var valid8 = _errs39 === errors;}else {var valid8 = true;}}}}}}}}}}}}}else {validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate20.errors = vErrors;return errors === 0;}validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};