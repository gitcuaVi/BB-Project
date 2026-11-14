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
"use strict";export const validateDeviceListResponse = validate20;const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:device-list-response:v1","title":"DeviceListResponse","description":"Thiết bị Studio của người dùng hiện tại (GET /v1/me/devices), mới activate trước. Không chứa token.","type":"object","additionalProperties":false,"required":["schema_version","devices"],"properties":{"schema_version":{"const":1},"devices":{"type":"array","maxItems":100,"items":{"$ref":"#/$defs/device"}}},"$defs":{"device":{"type":"object","additionalProperties":false,"required":["device_id","device_name","os_platform","studio_version","activated_at","status"],"properties":{"device_id":{"$ref":"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/device_id"},"device_name":{"type":"string","minLength":1,"maxLength":100},"os_platform":{"type":"string","enum":["windows"]},"studio_version":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version"},"activated_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"last_seen_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"status":{"type":"string","enum":["active","revoked"]},"revoked_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"}},"allOf":[{"if":{"properties":{"status":{"const":"revoked"}},"required":["status"]},"then":{"required":["revoked_at"],"properties":{"revoked_at":true}},"else":{"properties":{"revoked_at":false}}}]}}};const schema32 = {"type":"object","additionalProperties":false,"required":["device_id","device_name","os_platform","studio_version","activated_at","status"],"properties":{"device_id":{"$ref":"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/device_id"},"device_name":{"type":"string","minLength":1,"maxLength":100},"os_platform":{"type":"string","enum":["windows"]},"studio_version":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version"},"activated_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"last_seen_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"status":{"type":"string","enum":["active","revoked"]},"revoked_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"}},"allOf":[{"if":{"properties":{"status":{"const":"revoked"}},"required":["status"]},"then":{"required":["revoked_at"],"properties":{"revoked_at":true}},"else":{"properties":{"revoked_at":false}}}]};const schema35 = {"type":"string","minLength":1,"maxLength":256};const schema36 = {"description":"MAJOR.MINOR.PATCH, không có pre-release (chỉ version đã publish).","type":"string","pattern":"^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"};const schema37 = {"description":"UTC ISO-8601 với hậu tố Z.","type":"string","format":"date-time","pattern":"Z$"};const func1 = (value) => Array.from(value).length;const pattern4 = new RegExp("^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$", "u");const pattern5 = new RegExp("Z$", "u");const formats0 = fullFormats["date-time"];function validate21(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){let vErrors = null;let errors = 0;const evaluated0 = validate21.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}const _errs2 = errors;let valid1 = true;const _errs3 = errors;if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if((data.status === undefined) && (missing0 = "status")){const err0 = {};if(vErrors === null){vErrors = [err0];}else {vErrors.push(err0);}errors++;}else {if(data.status !== undefined){if("revoked" !== data.status){const err1 = {};if(vErrors === null){vErrors = [err1];}else {vErrors.push(err1);}errors++;}}}}var _valid0 = _errs3 === errors;errors = _errs2;if(vErrors !== null){if(_errs2){vErrors.length = _errs2;}else {vErrors = null;}}let ifClause0;if(_valid0){const _errs5 = errors;if(data && typeof data == "object" && !Array.isArray(data)){let missing1;if((data.revoked_at === undefined) && (missing1 = "revoked_at")){validate21.errors = [{instancePath,schemaPath:"#/allOf/0/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];return false;}}var _valid0 = _errs5 === errors;valid1 = _valid0;if(valid1){var props0 = {};props0.revoked_at = true;props0.status = true;}ifClause0 = "then";}else {const _errs6 = errors;if(data && typeof data == "object" && !Array.isArray(data)){if(data.revoked_at !== undefined){validate21.errors = [{instancePath:instancePath+"/revoked_at",schemaPath:"#/allOf/0/else/properties/revoked_at/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];return false;}}var _valid0 = _errs6 === errors;valid1 = _valid0;if(valid1){if(props0 !== true){props0 = props0 || {};props0.revoked_at = true;}}ifClause0 = "else";}if(!valid1){const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};if(vErrors === null){vErrors = [err2];}else {vErrors.push(err2);}errors++;validate21.errors = vErrors;return false;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing2;if(((((((data.device_id === undefined) && (missing2 = "device_id")) || ((data.device_name === undefined) && (missing2 = "device_name"))) || ((data.os_platform === undefined) && (missing2 = "os_platform"))) || ((data.studio_version === undefined) && (missing2 = "studio_version"))) || ((data.activated_at === undefined) && (missing2 = "activated_at"))) || ((data.status === undefined) && (missing2 = "status"))){validate21.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing2},message:"must have required property '"+missing2+"'"}];return false;}else {const _errs7 = errors;for(const key0 in data){if(!((((((((key0 === "device_id") || (key0 === "device_name")) || (key0 === "os_platform")) || (key0 === "studio_version")) || (key0 === "activated_at")) || (key0 === "last_seen_at")) || (key0 === "status")) || (key0 === "revoked_at"))){validate21.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs7 === errors){if(data.device_id !== undefined){let data2 = data.device_id;const _errs8 = errors;const _errs9 = errors;if(errors === _errs9){if(typeof data2 === "string"){if(func1(data2) > 256){validate21.errors = [{instancePath:instancePath+"/device_id",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/device_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];return false;}else {if(func1(data2) < 1){validate21.errors = [{instancePath:instancePath+"/device_id",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/device_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate21.errors = [{instancePath:instancePath+"/device_id",schemaPath:"urn:live-quiz-studio:contracts:shared:cloud-vocabulary:v1#/$defs/device_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid4 = _errs8 === errors;}else {var valid4 = true;}if(valid4){if(data.device_name !== undefined){let data3 = data.device_name;const _errs11 = errors;if(errors === _errs11){if(typeof data3 === "string"){if(func1(data3) > 100){validate21.errors = [{instancePath:instancePath+"/device_name",schemaPath:"#/properties/device_name/maxLength",keyword:"maxLength",params:{limit: 100},message:"must NOT have more than 100 characters"}];return false;}else {if(func1(data3) < 1){validate21.errors = [{instancePath:instancePath+"/device_name",schemaPath:"#/properties/device_name/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];return false;}}}else {validate21.errors = [{instancePath:instancePath+"/device_name",schemaPath:"#/properties/device_name/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid4 = _errs11 === errors;}else {var valid4 = true;}if(valid4){if(data.os_platform !== undefined){let data4 = data.os_platform;const _errs13 = errors;if(typeof data4 !== "string"){validate21.errors = [{instancePath:instancePath+"/os_platform",schemaPath:"#/properties/os_platform/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!(data4 === "windows")){validate21.errors = [{instancePath:instancePath+"/os_platform",schemaPath:"#/properties/os_platform/enum",keyword:"enum",params:{allowedValues: schema32.properties.os_platform.enum},message:"must be equal to one of the allowed values"}];return false;}var valid4 = _errs13 === errors;}else {var valid4 = true;}if(valid4){if(data.studio_version !== undefined){let data5 = data.studio_version;const _errs15 = errors;const _errs16 = errors;if(errors === _errs16){if(typeof data5 === "string"){if(!pattern4.test(data5)){validate21.errors = [{instancePath:instancePath+"/studio_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/pattern",keyword:"pattern",params:{pattern: "^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"},message:"must match pattern \""+"^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"+"\""}];return false;}}else {validate21.errors = [{instancePath:instancePath+"/studio_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}var valid4 = _errs15 === errors;}else {var valid4 = true;}if(valid4){if(data.activated_at !== undefined){let data6 = data.activated_at;const _errs18 = errors;const _errs19 = errors;if(errors === _errs19){if(errors === _errs19){if(typeof data6 === "string"){if(!pattern5.test(data6)){validate21.errors = [{instancePath:instancePath+"/activated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data6))){validate21.errors = [{instancePath:instancePath+"/activated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate21.errors = [{instancePath:instancePath+"/activated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid4 = _errs18 === errors;}else {var valid4 = true;}if(valid4){if(data.last_seen_at !== undefined){let data7 = data.last_seen_at;const _errs21 = errors;const _errs22 = errors;if(errors === _errs22){if(errors === _errs22){if(typeof data7 === "string"){if(!pattern5.test(data7)){validate21.errors = [{instancePath:instancePath+"/last_seen_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data7))){validate21.errors = [{instancePath:instancePath+"/last_seen_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate21.errors = [{instancePath:instancePath+"/last_seen_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid4 = _errs21 === errors;}else {var valid4 = true;}if(valid4){if(data.status !== undefined){let data8 = data.status;const _errs24 = errors;if(typeof data8 !== "string"){validate21.errors = [{instancePath:instancePath+"/status",schemaPath:"#/properties/status/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}if(!((data8 === "active") || (data8 === "revoked"))){validate21.errors = [{instancePath:instancePath+"/status",schemaPath:"#/properties/status/enum",keyword:"enum",params:{allowedValues: schema32.properties.status.enum},message:"must be equal to one of the allowed values"}];return false;}var valid4 = _errs24 === errors;}else {var valid4 = true;}if(valid4){if(data.revoked_at !== undefined){let data9 = data.revoked_at;const _errs26 = errors;const _errs27 = errors;if(errors === _errs27){if(errors === _errs27){if(typeof data9 === "string"){if(!pattern5.test(data9)){validate21.errors = [{instancePath:instancePath+"/revoked_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];return false;}else {if(!(formats0.validate(data9))){validate21.errors = [{instancePath:instancePath+"/revoked_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];return false;}}}else {validate21.errors = [{instancePath:instancePath+"/revoked_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];return false;}}}var valid4 = _errs26 === errors;}else {var valid4 = true;}}}}}}}}}}}else {validate21.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate21.errors = vErrors;return errors === 0;}validate21.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){/*# sourceURL="urn:live-quiz-studio:contracts:device-list-response:v1" */;let vErrors = null;let errors = 0;const evaluated0 = validate20.evaluated;if(evaluated0.dynamicProps){evaluated0.props = undefined;}if(evaluated0.dynamicItems){evaluated0.items = undefined;}if(errors === 0){if(data && typeof data == "object" && !Array.isArray(data)){let missing0;if(((data.schema_version === undefined) && (missing0 = "schema_version")) || ((data.devices === undefined) && (missing0 = "devices"))){validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];return false;}else {const _errs1 = errors;for(const key0 in data){if(!((key0 === "schema_version") || (key0 === "devices"))){validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];return false;break;}}if(_errs1 === errors){if(data.schema_version !== undefined){const _errs2 = errors;if(1 !== data.schema_version){validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];return false;}var valid0 = _errs2 === errors;}else {var valid0 = true;}if(valid0){if(data.devices !== undefined){let data1 = data.devices;const _errs3 = errors;if(errors === _errs3){if(Array.isArray(data1)){if(data1.length > 100){validate20.errors = [{instancePath:instancePath+"/devices",schemaPath:"#/properties/devices/maxItems",keyword:"maxItems",params:{limit: 100},message:"must NOT have more than 100 items"}];return false;}else {var valid1 = true;const len0 = data1.length;for(let i0=0; i0<len0; i0++){const _errs5 = errors;if(!(validate21(data1[i0], {instancePath:instancePath+"/devices/" + i0,parentData:data1,parentDataProperty:i0,rootData,dynamicAnchors}))){vErrors = vErrors === null ? validate21.errors : vErrors.concat(validate21.errors);errors = vErrors.length;}var valid1 = _errs5 === errors;if(!valid1){break;}}}}else {validate20.errors = [{instancePath:instancePath+"/devices",schemaPath:"#/properties/devices/type",keyword:"type",params:{type: "array"},message:"must be array"}];return false;}}var valid0 = _errs3 === errors;}else {var valid0 = true;}}}}}else {validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];return false;}}validate20.errors = vErrors;return errors === 0;}validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};