// Sinh bởi scripts/generate-validators.mjs từ contracts/json-schema. Không sửa tay.
/* eslint-disable */
// @ts-nocheck
import { fullFormats } from "ajv-formats/dist/formats.js";
"use strict";
export const validateGameSnapshot = validate20;
const schema31 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:game-snapshot:v1","title":"GameSnapshot","description":"Toàn bộ state hiển thị tại một sequence. Client thay thế toàn bộ state cục bộ bằng snapshot (apply atomically) và chỉ chấp nhận delta có sequence_number = snapshot.sequence_number + 1 trở đi trong cùng stream_id.","type":"object","additionalProperties":false,"required":["schema_version","message_type","stream_id","sequence_number","snapshot_version","generated_at","server_monotonic_ms","session","round","leaderboard","recent_comments","voice","connectors"],"properties":{"schema_version":{"const":1},"message_type":{"const":"snapshot"},"stream_id":{"description":"Định danh luồng state của một lần chạy runtime. Đổi stream_id nghĩa là sequence bắt đầu lại; client phải bỏ state cũ.","$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"sequence_number":{"description":"Sequence của delta cuối cùng đã được phản ánh trong snapshot (0 nếu chưa có delta nào).","type":"integer","minimum":0,"maximum":9007199254740991},"snapshot_version":{"description":"Số thứ tự snapshot do Engine dựng trong stream, tăng dần; dùng cho chẩn đoán và recovery, client không dùng để apply delta.","type":"integer","minimum":1,"maximum":9007199254740991},"generated_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"server_monotonic_ms":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms"},"session":{"description":"null khi chưa có session nào.","oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/session"},{"type":"null"}]},"round":{"description":"null khi round_state là idle hoặc không có session đang chạy.","oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/round"},{"type":"null"}]},"leaderboard":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/leaderboard"},"recent_comments":{"description":"Comment chọn lọc mới nhất, cũ → mới.","type":"array","maxItems":50,"items":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/comment"}},"voice":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/voice"},"connectors":{"type":"array","maxItems":8,"items":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/connector"}}},"if":{"properties":{"session":{"anyOf":[{"type":"null"},{"type":"object","required":["session_state"],"properties":{"session_state":{"enum":["completed","aborted"]}}}]}},"required":["session"]},"then":{"properties":{"round":{"type":"null"}}}};
const schema33 = {"type":"string","minLength":1,"maxLength":256};
const schema34 = {"description":"UTC ISO-8601 với hậu tố Z.","type":"string","format":"date-time","pattern":"Z$"};
const schema36 = {"description":"Monotonic clock (ms) của Game Engine. Client chỉ dùng hiệu số với server_monotonic_ms trong cùng message.","type":"integer","minimum":0,"maximum":9007199254740991};
const func1 = Object.prototype.hasOwnProperty;
const func2 = (value) => Array.from(value).length;
const formats0 = fullFormats["date-time"];
const pattern4 = new RegExp("Z$", "u");
const schema37 = {"type":"object","additionalProperties":false,"required":["session_id","session_state","game_pack","completed_rounds_count"],"properties":{"session_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"session_state":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/session_state"},"game_pack":{"type":"object","additionalProperties":false,"required":["game_pack_id","game_pack_version","title"],"properties":{"game_pack_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"game_pack_version":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version"},"title":{"type":"string","minLength":1,"maxLength":120}}},"completed_rounds_count":{"$ref":"#/$defs/count"},"total_questions_count":{"description":"Optional: số câu trong game pack nếu Engine biết trước.","$ref":"#/$defs/count"}}};
const schema39 = {"type":"string","enum":["active","paused","completed","aborted"]};
const schema41 = {"description":"MAJOR.MINOR.PATCH, không có pre-release (chỉ version đã publish).","type":"string","pattern":"^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"};
const schema42 = {"type":"integer","minimum":0,"maximum":2147483647};
const pattern5 = new RegExp("^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$", "u");

function validate23(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate23.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((((data.session_id === undefined) && (missing0 = "session_id")) || ((data.session_state === undefined) && (missing0 = "session_state"))) || ((data.game_pack === undefined) && (missing0 = "game_pack"))) || ((data.completed_rounds_count === undefined) && (missing0 = "completed_rounds_count"))){
validate23.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((((key0 === "session_id") || (key0 === "session_state")) || (key0 === "game_pack")) || (key0 === "completed_rounds_count")) || (key0 === "total_questions_count"))){
validate23.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.session_id !== undefined){
let data0 = data.session_id;
const _errs2 = errors;
const _errs3 = errors;
if(errors === _errs3){
if(typeof data0 === "string"){
if(func2(data0) > 256){
validate23.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate23.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate23.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.session_state !== undefined){
let data1 = data.session_state;
const _errs5 = errors;
if(typeof data1 !== "string"){
validate23.errors = [{instancePath:instancePath+"/session_state",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/session_state/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((data1 === "active") || (data1 === "paused")) || (data1 === "completed")) || (data1 === "aborted"))){
validate23.errors = [{instancePath:instancePath+"/session_state",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/session_state/enum",keyword:"enum",params:{allowedValues: schema39.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.game_pack !== undefined){
let data2 = data.game_pack;
const _errs8 = errors;
if(errors === _errs8){
if(data2 && typeof data2 == "object" && !Array.isArray(data2)){
let missing1;
if((((data2.game_pack_id === undefined) && (missing1 = "game_pack_id")) || ((data2.game_pack_version === undefined) && (missing1 = "game_pack_version"))) || ((data2.title === undefined) && (missing1 = "title"))){
validate23.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
else {
const _errs10 = errors;
for(const key1 in data2){
if(!(((key1 === "game_pack_id") || (key1 === "game_pack_version")) || (key1 === "title"))){
validate23.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs10 === errors){
if(data2.game_pack_id !== undefined){
let data3 = data2.game_pack_id;
const _errs11 = errors;
const _errs12 = errors;
if(errors === _errs12){
if(typeof data3 === "string"){
if(func2(data3) > 256){
validate23.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data3) < 1){
validate23.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate23.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs11 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data2.game_pack_version !== undefined){
let data4 = data2.game_pack_version;
const _errs14 = errors;
const _errs15 = errors;
if(errors === _errs15){
if(typeof data4 === "string"){
if(!pattern5.test(data4)){
validate23.errors = [{instancePath:instancePath+"/game_pack/game_pack_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/pattern",keyword:"pattern",params:{pattern: "^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"},message:"must match pattern \""+"^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"+"\""}];
return false;
}
}
else {
validate23.errors = [{instancePath:instancePath+"/game_pack/game_pack_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs14 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data2.title !== undefined){
let data5 = data2.title;
const _errs17 = errors;
if(errors === _errs17){
if(typeof data5 === "string"){
if(func2(data5) > 120){
validate23.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/maxLength",keyword:"maxLength",params:{limit: 120},message:"must NOT have more than 120 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate23.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate23.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs17 === errors;
}
else {
var valid3 = true;
}
}
}
}
}
}
else {
validate23.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.completed_rounds_count !== undefined){
let data6 = data.completed_rounds_count;
const _errs19 = errors;
const _errs20 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate23.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs20){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 2147483647 || isNaN(data6)){
validate23.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data6 < 0 || isNaN(data6)){
validate23.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs19 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.total_questions_count !== undefined){
let data7 = data.total_questions_count;
const _errs22 = errors;
const _errs23 = errors;
if(!(((typeof data7 == "number") && (!(data7 % 1) && !isNaN(data7))) && (isFinite(data7)))){
validate23.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs23){
if((typeof data7 == "number") && (isFinite(data7))){
if(data7 > 2147483647 || isNaN(data7)){
validate23.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data7 < 0 || isNaN(data7)){
validate23.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs22 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
}
else {
validate23.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate23.errors = vErrors;
return errors === 0;
}
validate23.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema44 = {"description":"Vòng hiện tại. Không bao giờ ở state 'idle' (khi idle thì round = null). result chỉ có ở announcing/showing_result để không lộ đáp án sớm.","type":"object","additionalProperties":false,"required":["round_id","round_number","round_state","question","timer","answer_stats"],"properties":{"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"round_number":{"type":"integer","minimum":1,"maximum":100000},"round_state":{"type":"string","enum":["preparing","countdown","accepting_answers","scoring","announcing","showing_result"]},"question":{"$ref":"#/$defs/question"},"timer":{"description":"Bắt buộc là object ở countdown/accepting_answers; null ở state khác.","oneOf":[{"$ref":"#/$defs/timer"},{"type":"null"}]},"answer_stats":{"$ref":"#/$defs/answer_stats"},"result":{"$ref":"#/$defs/round_result"}},"allOf":[{"if":{"properties":{"round_state":{"enum":["announcing","showing_result"]}},"required":["round_state"]},"then":{"required":["result"],"properties":{"result":true}},"else":{"properties":{"result":false}}},{"if":{"properties":{"round_state":{"enum":["countdown","accepting_answers"]}},"required":["round_state"]},"then":{"properties":{"timer":{"$ref":"#/$defs/timer"}}},"else":{"properties":{"timer":{"type":"null"}}}}]};
const schema45 = {"description":"Mốc theo monotonic clock của Engine. Client tính remaining = ends_at_monotonic_ms - server_monotonic_ms của message rồi neo vào đồng hồ local; không đếm bằng interval tích lũy.","type":"object","additionalProperties":false,"required":["phase","starts_at_monotonic_ms","ends_at_monotonic_ms"],"properties":{"phase":{"type":"string","enum":["countdown","accepting_answers"]},"starts_at_monotonic_ms":{"$ref":"#/$defs/monotonic_ms"},"ends_at_monotonic_ms":{"$ref":"#/$defs/monotonic_ms"}}};

function validate26(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate26.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.phase === undefined) && (missing0 = "phase")) || ((data.starts_at_monotonic_ms === undefined) && (missing0 = "starts_at_monotonic_ms"))) || ((data.ends_at_monotonic_ms === undefined) && (missing0 = "ends_at_monotonic_ms"))){
validate26.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "phase") || (key0 === "starts_at_monotonic_ms")) || (key0 === "ends_at_monotonic_ms"))){
validate26.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.phase !== undefined){
let data0 = data.phase;
const _errs2 = errors;
if(typeof data0 !== "string"){
validate26.errors = [{instancePath:instancePath+"/phase",schemaPath:"#/properties/phase/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((data0 === "countdown") || (data0 === "accepting_answers"))){
validate26.errors = [{instancePath:instancePath+"/phase",schemaPath:"#/properties/phase/enum",keyword:"enum",params:{allowedValues: schema45.properties.phase.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.starts_at_monotonic_ms !== undefined){
let data1 = data.starts_at_monotonic_ms;
const _errs4 = errors;
const _errs5 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate26.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs5){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 > 9007199254740991 || isNaN(data1)){
validate26.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data1 < 0 || isNaN(data1)){
validate26.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.ends_at_monotonic_ms !== undefined){
let data2 = data.ends_at_monotonic_ms;
const _errs7 = errors;
const _errs8 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate26.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs8){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 9007199254740991 || isNaN(data2)){
validate26.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate26.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs7 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate26.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate26.errors = vErrors;
return errors === 0;
}
validate26.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema49 = {"description":"Câu hỏi để hiển thị. Không có field đáp án; đáp án chỉ xuất hiện trong round_result.","type":"object","additionalProperties":false,"required":["question_id","question_type","prompt"],"properties":{"question_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"question_type":{"type":"string","enum":["exact_word","multiple_choice","exact_number","image_word"]},"topic":{"type":"string","minLength":1,"maxLength":80},"prompt":{"type":"string","minLength":1,"maxLength":300},"display_pattern":{"description":"Gợi ý ô chữ, ví dụ 'L_G____'. '_' là ô trống.","type":"string","minLength":1,"maxLength":64},"choices":{"type":"array","minItems":2,"maxItems":4,"items":{"type":"object","additionalProperties":false,"required":["choice_key","label"],"properties":{"choice_key":{"type":"string","enum":["A","B","C","D"]},"label":{"type":"string","minLength":1,"maxLength":120}}}},"image_asset_id":{"description":"Asset phục vụ qua Local API /assets/*; Overlay không tải URL bên ngoài cho ảnh câu hỏi.","$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"}},"allOf":[{"if":{"properties":{"question_type":{"const":"multiple_choice"}},"required":["question_type"]},"then":{"required":["choices"],"properties":{"choices":true}},"else":{"properties":{"choices":false}}},{"if":{"properties":{"question_type":{"const":"image_word"}},"required":["question_type"]},"then":{"required":["image_asset_id"],"properties":{"image_asset_id":true}}}]};

function validate28(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate28.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
const _errs2 = errors;
let valid1 = true;
const _errs3 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.question_type === undefined) && (missing0 = "question_type")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.question_type !== undefined){
if("multiple_choice" !== data.question_type){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs3 === errors;
errors = _errs2;
if(vErrors !== null){
if(_errs2){
vErrors.length = _errs2;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.choices === undefined) && (missing1 = "choices")){
validate28.errors = [{instancePath,schemaPath:"#/allOf/0/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid1 = _valid0;
if(valid1){
var props0 = {};
props0.choices = true;
props0.question_type = true;
}
ifClause0 = "then";
}
else {
const _errs6 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.choices !== undefined){
validate28.errors = [{instancePath:instancePath+"/choices",schemaPath:"#/allOf/0/else/properties/choices/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs6 === errors;
valid1 = _valid0;
if(valid1){
if(props0 !== true){
props0 = props0 || {};
props0.choices = true;
}
}
ifClause0 = "else";
}
if(!valid1){
const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate28.errors = vErrors;
return false;
}
var valid0 = _errs1 === errors;
if(valid0){
const _errs7 = errors;
const _errs8 = errors;
let valid4 = true;
const _errs9 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((data.question_type === undefined) && (missing2 = "question_type")){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
else {
if(data.question_type !== undefined){
if("image_word" !== data.question_type){
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
}
}
var _valid1 = _errs9 === errors;
errors = _errs8;
if(vErrors !== null){
if(_errs8){
vErrors.length = _errs8;
}
else {
vErrors = null;
}
}
if(_valid1){
const _errs11 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing3;
if((data.image_asset_id === undefined) && (missing3 = "image_asset_id")){
validate28.errors = [{instancePath,schemaPath:"#/allOf/1/then/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];
return false;
}
}
var _valid1 = _errs11 === errors;
valid4 = _valid1;
if(valid4){
var props1 = {};
props1.image_asset_id = true;
props1.question_type = true;
}
}
if(!valid4){
const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
validate28.errors = vErrors;
return false;
}
var valid0 = _errs7 === errors;
if(valid0){
if(props0 !== true && props1 !== undefined){
if(props1 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props1);
}
}
}
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing4;
if((((data.question_id === undefined) && (missing4 = "question_id")) || ((data.question_type === undefined) && (missing4 = "question_type"))) || ((data.prompt === undefined) && (missing4 = "prompt"))){
validate28.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing4},message:"must have required property '"+missing4+"'"}];
return false;
}
else {
const _errs12 = errors;
for(const key0 in data){
if(!(((((((key0 === "question_id") || (key0 === "question_type")) || (key0 === "topic")) || (key0 === "prompt")) || (key0 === "display_pattern")) || (key0 === "choices")) || (key0 === "image_asset_id"))){
validate28.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs12 === errors){
if(data.question_id !== undefined){
let data3 = data.question_id;
const _errs13 = errors;
const _errs14 = errors;
if(errors === _errs14){
if(typeof data3 === "string"){
if(func2(data3) > 256){
validate28.errors = [{instancePath:instancePath+"/question_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data3) < 1){
validate28.errors = [{instancePath:instancePath+"/question_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/question_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs13 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.question_type !== undefined){
let data4 = data.question_type;
const _errs16 = errors;
if(typeof data4 !== "string"){
validate28.errors = [{instancePath:instancePath+"/question_type",schemaPath:"#/properties/question_type/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((data4 === "exact_word") || (data4 === "multiple_choice")) || (data4 === "exact_number")) || (data4 === "image_word"))){
validate28.errors = [{instancePath:instancePath+"/question_type",schemaPath:"#/properties/question_type/enum",keyword:"enum",params:{allowedValues: schema49.properties.question_type.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid6 = _errs16 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.topic !== undefined){
let data5 = data.topic;
const _errs18 = errors;
if(errors === _errs18){
if(typeof data5 === "string"){
if(func2(data5) > 80){
validate28.errors = [{instancePath:instancePath+"/topic",schemaPath:"#/properties/topic/maxLength",keyword:"maxLength",params:{limit: 80},message:"must NOT have more than 80 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate28.errors = [{instancePath:instancePath+"/topic",schemaPath:"#/properties/topic/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/topic",schemaPath:"#/properties/topic/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs18 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.prompt !== undefined){
let data6 = data.prompt;
const _errs20 = errors;
if(errors === _errs20){
if(typeof data6 === "string"){
if(func2(data6) > 300){
validate28.errors = [{instancePath:instancePath+"/prompt",schemaPath:"#/properties/prompt/maxLength",keyword:"maxLength",params:{limit: 300},message:"must NOT have more than 300 characters"}];
return false;
}
else {
if(func2(data6) < 1){
validate28.errors = [{instancePath:instancePath+"/prompt",schemaPath:"#/properties/prompt/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/prompt",schemaPath:"#/properties/prompt/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs20 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.display_pattern !== undefined){
let data7 = data.display_pattern;
const _errs22 = errors;
if(errors === _errs22){
if(typeof data7 === "string"){
if(func2(data7) > 64){
validate28.errors = [{instancePath:instancePath+"/display_pattern",schemaPath:"#/properties/display_pattern/maxLength",keyword:"maxLength",params:{limit: 64},message:"must NOT have more than 64 characters"}];
return false;
}
else {
if(func2(data7) < 1){
validate28.errors = [{instancePath:instancePath+"/display_pattern",schemaPath:"#/properties/display_pattern/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/display_pattern",schemaPath:"#/properties/display_pattern/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs22 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.choices !== undefined){
let data8 = data.choices;
const _errs24 = errors;
if(errors === _errs24){
if(Array.isArray(data8)){
if(data8.length > 4){
validate28.errors = [{instancePath:instancePath+"/choices",schemaPath:"#/properties/choices/maxItems",keyword:"maxItems",params:{limit: 4},message:"must NOT have more than 4 items"}];
return false;
}
else {
if(data8.length < 2){
validate28.errors = [{instancePath:instancePath+"/choices",schemaPath:"#/properties/choices/minItems",keyword:"minItems",params:{limit: 2},message:"must NOT have fewer than 2 items"}];
return false;
}
else {
var valid8 = true;
const len0 = data8.length;
for(let i0=0; i0<len0; i0++){
let data9 = data8[i0];
const _errs26 = errors;
if(errors === _errs26){
if(data9 && typeof data9 == "object" && !Array.isArray(data9)){
let missing5;
if(((data9.choice_key === undefined) && (missing5 = "choice_key")) || ((data9.label === undefined) && (missing5 = "label"))){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0,schemaPath:"#/properties/choices/items/required",keyword:"required",params:{missingProperty: missing5},message:"must have required property '"+missing5+"'"}];
return false;
}
else {
const _errs28 = errors;
for(const key1 in data9){
if(!((key1 === "choice_key") || (key1 === "label"))){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0,schemaPath:"#/properties/choices/items/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs28 === errors){
if(data9.choice_key !== undefined){
let data10 = data9.choice_key;
const _errs29 = errors;
if(typeof data10 !== "string"){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0+"/choice_key",schemaPath:"#/properties/choices/items/properties/choice_key/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((data10 === "A") || (data10 === "B")) || (data10 === "C")) || (data10 === "D"))){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0+"/choice_key",schemaPath:"#/properties/choices/items/properties/choice_key/enum",keyword:"enum",params:{allowedValues: schema49.properties.choices.items.properties.choice_key.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid9 = _errs29 === errors;
}
else {
var valid9 = true;
}
if(valid9){
if(data9.label !== undefined){
let data11 = data9.label;
const _errs31 = errors;
if(errors === _errs31){
if(typeof data11 === "string"){
if(func2(data11) > 120){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0+"/label",schemaPath:"#/properties/choices/items/properties/label/maxLength",keyword:"maxLength",params:{limit: 120},message:"must NOT have more than 120 characters"}];
return false;
}
else {
if(func2(data11) < 1){
validate28.errors = [{instancePath:instancePath+"/choices/" + i0+"/label",schemaPath:"#/properties/choices/items/properties/label/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/choices/" + i0+"/label",schemaPath:"#/properties/choices/items/properties/label/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid9 = _errs31 === errors;
}
else {
var valid9 = true;
}
}
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/choices/" + i0,schemaPath:"#/properties/choices/items/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
var valid8 = _errs26 === errors;
if(!valid8){
break;
}
}
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/choices",schemaPath:"#/properties/choices/type",keyword:"type",params:{type: "array"},message:"must be array"}];
return false;
}
}
var valid6 = _errs24 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.image_asset_id !== undefined){
let data12 = data.image_asset_id;
const _errs33 = errors;
const _errs34 = errors;
if(errors === _errs34){
if(typeof data12 === "string"){
if(func2(data12) > 256){
validate28.errors = [{instancePath:instancePath+"/image_asset_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data12) < 1){
validate28.errors = [{instancePath:instancePath+"/image_asset_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate28.errors = [{instancePath:instancePath+"/image_asset_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs33 === errors;
}
else {
var valid6 = true;
}
}
}
}
}
}
}
}
}
}
else {
validate28.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate28.errors = vErrors;
return errors === 0;
}
validate28.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema52 = {"type":"object","additionalProperties":false,"required":["unique_participants_count","accepted_comment_count","correct_users_count"],"properties":{"unique_participants_count":{"$ref":"#/$defs/count"},"accepted_comment_count":{"$ref":"#/$defs/count"},"correct_users_count":{"$ref":"#/$defs/count"}}};

function validate31(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate31.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.unique_participants_count === undefined) && (missing0 = "unique_participants_count")) || ((data.accepted_comment_count === undefined) && (missing0 = "accepted_comment_count"))) || ((data.correct_users_count === undefined) && (missing0 = "correct_users_count"))){
validate31.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "unique_participants_count") || (key0 === "accepted_comment_count")) || (key0 === "correct_users_count"))){
validate31.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.unique_participants_count !== undefined){
let data0 = data.unique_participants_count;
const _errs2 = errors;
const _errs3 = errors;
if(!(((typeof data0 == "number") && (!(data0 % 1) && !isNaN(data0))) && (isFinite(data0)))){
validate31.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs3){
if((typeof data0 == "number") && (isFinite(data0))){
if(data0 > 2147483647 || isNaN(data0)){
validate31.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data0 < 0 || isNaN(data0)){
validate31.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.accepted_comment_count !== undefined){
let data1 = data.accepted_comment_count;
const _errs5 = errors;
const _errs6 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate31.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs6){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 > 2147483647 || isNaN(data1)){
validate31.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data1 < 0 || isNaN(data1)){
validate31.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.correct_users_count !== undefined){
let data2 = data.correct_users_count;
const _errs8 = errors;
const _errs9 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate31.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs9){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 2147483647 || isNaN(data2)){
validate31.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate31.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate31.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate31.errors = vErrors;
return errors === 0;
}
validate31.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema56 = {"type":"object","additionalProperties":false,"required":["answer","winner","correct_users_count","unique_participants_count","accepted_comment_count"],"properties":{"answer":{"type":"string","minLength":1,"maxLength":120},"explanation":{"type":"string","minLength":1,"maxLength":300},"winner":{"description":"Người được hệ thống ghi nhận trả lời đúng nhanh nhất; null nếu không ai đúng.","oneOf":[{"$ref":"#/$defs/round_winner"},{"type":"null"}]},"correct_users_count":{"$ref":"#/$defs/count"},"unique_participants_count":{"$ref":"#/$defs/count"},"accepted_comment_count":{"$ref":"#/$defs/count"}}};
const schema57 = {"type":"object","additionalProperties":false,"required":["participant","response_time_ms","round_score"],"properties":{"participant":{"$ref":"#/$defs/participant"},"response_time_ms":{"$ref":"#/$defs/duration_ms"},"round_score":{"$ref":"#/$defs/count"}}};
const schema63 = {"type":"integer","minimum":0,"maximum":86400000};
const schema58 = {"description":"Định danh người chơi là cặp (platform, platform_user_id); display_name chỉ để hiển thị.","type":"object","additionalProperties":false,"required":["platform","platform_user_id","display_name"],"properties":{"platform":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform"},"platform_user_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"display_name":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/display_name"},"avatar_url":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/https_url"}}};
const schema59 = {"description":"Nền tảng nguồn. 'simulator' chỉ dùng cho dev/test.","type":"string","enum":["youtube","tiktok","simulator"]};
const schema61 = {"description":"Tên hiển thị do người dùng đặt; untrusted, phải escape khi render và sanitize trước khi đọc.","type":"string","minLength":0,"maxLength":128};
const schema62 = {"type":"string","format":"uri","pattern":"^https://","maxLength":2048};
const formats2 = fullFormats.uri;
const pattern6 = new RegExp("^https://", "u");

function validate35(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate35.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.platform === undefined) && (missing0 = "platform")) || ((data.platform_user_id === undefined) && (missing0 = "platform_user_id"))) || ((data.display_name === undefined) && (missing0 = "display_name"))){
validate35.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((((key0 === "platform") || (key0 === "platform_user_id")) || (key0 === "display_name")) || (key0 === "avatar_url"))){
validate35.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.platform !== undefined){
let data0 = data.platform;
const _errs2 = errors;
if(typeof data0 !== "string"){
validate35.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data0 === "youtube") || (data0 === "tiktok")) || (data0 === "simulator"))){
validate35.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/enum",keyword:"enum",params:{allowedValues: schema59.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.platform_user_id !== undefined){
let data1 = data.platform_user_id;
const _errs5 = errors;
const _errs6 = errors;
if(errors === _errs6){
if(typeof data1 === "string"){
if(func2(data1) > 256){
validate35.errors = [{instancePath:instancePath+"/platform_user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data1) < 1){
validate35.errors = [{instancePath:instancePath+"/platform_user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate35.errors = [{instancePath:instancePath+"/platform_user_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.display_name !== undefined){
let data2 = data.display_name;
const _errs8 = errors;
const _errs9 = errors;
if(errors === _errs9){
if(typeof data2 === "string"){
if(func2(data2) > 128){
validate35.errors = [{instancePath:instancePath+"/display_name",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/display_name/maxLength",keyword:"maxLength",params:{limit: 128},message:"must NOT have more than 128 characters"}];
return false;
}
else {
if(func2(data2) < 0){
validate35.errors = [{instancePath:instancePath+"/display_name",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/display_name/minLength",keyword:"minLength",params:{limit: 0},message:"must NOT have fewer than 0 characters"}];
return false;
}
}
}
else {
validate35.errors = [{instancePath:instancePath+"/display_name",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/display_name/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.avatar_url !== undefined){
let data3 = data.avatar_url;
const _errs11 = errors;
const _errs12 = errors;
if(errors === _errs12){
if(errors === _errs12){
if(typeof data3 === "string"){
if(func2(data3) > 2048){
validate35.errors = [{instancePath:instancePath+"/avatar_url",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/https_url/maxLength",keyword:"maxLength",params:{limit: 2048},message:"must NOT have more than 2048 characters"}];
return false;
}
else {
if(!pattern6.test(data3)){
validate35.errors = [{instancePath:instancePath+"/avatar_url",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/https_url/pattern",keyword:"pattern",params:{pattern: "^https://"},message:"must match pattern \""+"^https://"+"\""}];
return false;
}
else {
if(!(formats2(data3))){
validate35.errors = [{instancePath:instancePath+"/avatar_url",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/https_url/format",keyword:"format",params:{format: "uri"},message:"must match format \""+"uri"+"\""}];
return false;
}
}
}
}
else {
validate35.errors = [{instancePath:instancePath+"/avatar_url",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/https_url/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
}
var valid0 = _errs11 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
else {
validate35.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate35.errors = vErrors;
return errors === 0;
}
validate35.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate34(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate34.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.participant === undefined) && (missing0 = "participant")) || ((data.response_time_ms === undefined) && (missing0 = "response_time_ms"))) || ((data.round_score === undefined) && (missing0 = "round_score"))){
validate34.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "participant") || (key0 === "response_time_ms")) || (key0 === "round_score"))){
validate34.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.participant !== undefined){
const _errs2 = errors;
if(!(validate35(data.participant, {instancePath:instancePath+"/participant",parentData:data,parentDataProperty:"participant",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate35.errors : vErrors.concat(validate35.errors);
errors = vErrors.length;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.response_time_ms !== undefined){
let data1 = data.response_time_ms;
const _errs3 = errors;
const _errs4 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate34.errors = [{instancePath:instancePath+"/response_time_ms",schemaPath:"#/$defs/duration_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs4){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 > 86400000 || isNaN(data1)){
validate34.errors = [{instancePath:instancePath+"/response_time_ms",schemaPath:"#/$defs/duration_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 86400000},message:"must be <= 86400000"}];
return false;
}
else {
if(data1 < 0 || isNaN(data1)){
validate34.errors = [{instancePath:instancePath+"/response_time_ms",schemaPath:"#/$defs/duration_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs3 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.round_score !== undefined){
let data2 = data.round_score;
const _errs6 = errors;
const _errs7 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate34.errors = [{instancePath:instancePath+"/round_score",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs7){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 2147483647 || isNaN(data2)){
validate34.errors = [{instancePath:instancePath+"/round_score",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate34.errors = [{instancePath:instancePath+"/round_score",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs6 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate34.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate34.errors = vErrors;
return errors === 0;
}
validate34.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate33(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate33.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((((data.answer === undefined) && (missing0 = "answer")) || ((data.winner === undefined) && (missing0 = "winner"))) || ((data.correct_users_count === undefined) && (missing0 = "correct_users_count"))) || ((data.unique_participants_count === undefined) && (missing0 = "unique_participants_count"))) || ((data.accepted_comment_count === undefined) && (missing0 = "accepted_comment_count"))){
validate33.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((((((key0 === "answer") || (key0 === "explanation")) || (key0 === "winner")) || (key0 === "correct_users_count")) || (key0 === "unique_participants_count")) || (key0 === "accepted_comment_count"))){
validate33.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.answer !== undefined){
let data0 = data.answer;
const _errs2 = errors;
if(errors === _errs2){
if(typeof data0 === "string"){
if(func2(data0) > 120){
validate33.errors = [{instancePath:instancePath+"/answer",schemaPath:"#/properties/answer/maxLength",keyword:"maxLength",params:{limit: 120},message:"must NOT have more than 120 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate33.errors = [{instancePath:instancePath+"/answer",schemaPath:"#/properties/answer/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate33.errors = [{instancePath:instancePath+"/answer",schemaPath:"#/properties/answer/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.explanation !== undefined){
let data1 = data.explanation;
const _errs4 = errors;
if(errors === _errs4){
if(typeof data1 === "string"){
if(func2(data1) > 300){
validate33.errors = [{instancePath:instancePath+"/explanation",schemaPath:"#/properties/explanation/maxLength",keyword:"maxLength",params:{limit: 300},message:"must NOT have more than 300 characters"}];
return false;
}
else {
if(func2(data1) < 1){
validate33.errors = [{instancePath:instancePath+"/explanation",schemaPath:"#/properties/explanation/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate33.errors = [{instancePath:instancePath+"/explanation",schemaPath:"#/properties/explanation/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.winner !== undefined){
let data2 = data.winner;
const _errs6 = errors;
const _errs7 = errors;
let valid1 = false;
let passing0 = null;
const _errs8 = errors;
if(!(validate34(data2, {instancePath:instancePath+"/winner",parentData:data,parentDataProperty:"winner",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate34.errors : vErrors.concat(validate34.errors);
errors = vErrors.length;
}
var _valid0 = _errs8 === errors;
if(_valid0){
valid1 = true;
passing0 = 0;
}
const _errs9 = errors;
if(data2 !== null){
const err0 = {instancePath:instancePath+"/winner",schemaPath:"#/properties/winner/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs9 === errors;
if(_valid0 && valid1){
valid1 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid1 = true;
passing0 = 1;
}
}
if(!valid1){
const err1 = {instancePath:instancePath+"/winner",schemaPath:"#/properties/winner/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate33.errors = vErrors;
return false;
}
else {
errors = _errs7;
if(vErrors !== null){
if(_errs7){
vErrors.length = _errs7;
}
else {
vErrors = null;
}
}
}
var valid0 = _errs6 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.correct_users_count !== undefined){
let data3 = data.correct_users_count;
const _errs11 = errors;
const _errs12 = errors;
if(!(((typeof data3 == "number") && (!(data3 % 1) && !isNaN(data3))) && (isFinite(data3)))){
validate33.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs12){
if((typeof data3 == "number") && (isFinite(data3))){
if(data3 > 2147483647 || isNaN(data3)){
validate33.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data3 < 0 || isNaN(data3)){
validate33.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs11 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.unique_participants_count !== undefined){
let data4 = data.unique_participants_count;
const _errs14 = errors;
const _errs15 = errors;
if(!(((typeof data4 == "number") && (!(data4 % 1) && !isNaN(data4))) && (isFinite(data4)))){
validate33.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs15){
if((typeof data4 == "number") && (isFinite(data4))){
if(data4 > 2147483647 || isNaN(data4)){
validate33.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data4 < 0 || isNaN(data4)){
validate33.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs14 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.accepted_comment_count !== undefined){
let data5 = data.accepted_comment_count;
const _errs17 = errors;
const _errs18 = errors;
if(!(((typeof data5 == "number") && (!(data5 % 1) && !isNaN(data5))) && (isFinite(data5)))){
validate33.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs18){
if((typeof data5 == "number") && (isFinite(data5))){
if(data5 > 2147483647 || isNaN(data5)){
validate33.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data5 < 0 || isNaN(data5)){
validate33.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs17 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
}
}
else {
validate33.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate33.errors = vErrors;
return errors === 0;
}
validate33.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate25(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate25.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
const _errs2 = errors;
let valid1 = true;
const _errs3 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.round_state === undefined) && (missing0 = "round_state")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.round_state !== undefined){
let data0 = data.round_state;
if(!((data0 === "announcing") || (data0 === "showing_result"))){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs3 === errors;
errors = _errs2;
if(vErrors !== null){
if(_errs2){
vErrors.length = _errs2;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.result === undefined) && (missing1 = "result")){
validate25.errors = [{instancePath,schemaPath:"#/allOf/0/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid1 = _valid0;
if(valid1){
var props0 = {};
props0.result = true;
props0.round_state = true;
}
ifClause0 = "then";
}
else {
const _errs6 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.result !== undefined){
validate25.errors = [{instancePath:instancePath+"/result",schemaPath:"#/allOf/0/else/properties/result/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs6 === errors;
valid1 = _valid0;
if(valid1){
if(props0 !== true){
props0 = props0 || {};
props0.result = true;
}
}
ifClause0 = "else";
}
if(!valid1){
const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate25.errors = vErrors;
return false;
}
var valid0 = _errs1 === errors;
if(valid0){
const _errs7 = errors;
const _errs8 = errors;
let valid4 = true;
const _errs9 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((data.round_state === undefined) && (missing2 = "round_state")){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
else {
if(data.round_state !== undefined){
let data2 = data.round_state;
if(!((data2 === "countdown") || (data2 === "accepting_answers"))){
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
}
}
var _valid1 = _errs9 === errors;
errors = _errs8;
if(vErrors !== null){
if(_errs8){
vErrors.length = _errs8;
}
else {
vErrors = null;
}
}
let ifClause1;
if(_valid1){
const _errs11 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.timer !== undefined){
if(!(validate26(data.timer, {instancePath:instancePath+"/timer",parentData:data,parentDataProperty:"timer",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate26.errors : vErrors.concat(validate26.errors);
errors = vErrors.length;
}
}
}
var _valid1 = _errs11 === errors;
valid4 = _valid1;
if(valid4){
var props1 = {};
props1.timer = true;
props1.round_state = true;
}
ifClause1 = "then";
}
else {
const _errs13 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.timer !== undefined){
if(data.timer !== null){
validate25.errors = [{instancePath:instancePath+"/timer",schemaPath:"#/allOf/1/else/properties/timer/type",keyword:"type",params:{type: "null"},message:"must be null"}];
return false;
}
}
}
var _valid1 = _errs13 === errors;
valid4 = _valid1;
if(valid4){
if(props1 !== true){
props1 = props1 || {};
props1.timer = true;
}
}
ifClause1 = "else";
}
if(!valid4){
const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: ifClause1},message:"must match \""+ifClause1+"\" schema"};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
validate25.errors = vErrors;
return false;
}
var valid0 = _errs7 === errors;
if(valid0){
if(props0 !== true && props1 !== undefined){
if(props1 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props1);
}
}
}
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing3;
if(((((((data.round_id === undefined) && (missing3 = "round_id")) || ((data.round_number === undefined) && (missing3 = "round_number"))) || ((data.round_state === undefined) && (missing3 = "round_state"))) || ((data.question === undefined) && (missing3 = "question"))) || ((data.timer === undefined) && (missing3 = "timer"))) || ((data.answer_stats === undefined) && (missing3 = "answer_stats"))){
validate25.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];
return false;
}
else {
const _errs16 = errors;
for(const key0 in data){
if(!(((((((key0 === "round_id") || (key0 === "round_number")) || (key0 === "round_state")) || (key0 === "question")) || (key0 === "timer")) || (key0 === "answer_stats")) || (key0 === "result"))){
validate25.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs16 === errors){
if(data.round_id !== undefined){
let data5 = data.round_id;
const _errs17 = errors;
const _errs18 = errors;
if(errors === _errs18){
if(typeof data5 === "string"){
if(func2(data5) > 256){
validate25.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate25.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate25.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid8 = _errs17 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.round_number !== undefined){
let data6 = data.round_number;
const _errs20 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate25.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs20){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 100000 || isNaN(data6)){
validate25.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/maximum",keyword:"maximum",params:{comparison: "<=", limit: 100000},message:"must be <= 100000"}];
return false;
}
else {
if(data6 < 1 || isNaN(data6)){
validate25.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
}
var valid8 = _errs20 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.round_state !== undefined){
let data7 = data.round_state;
const _errs22 = errors;
if(typeof data7 !== "string"){
validate25.errors = [{instancePath:instancePath+"/round_state",schemaPath:"#/properties/round_state/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((((data7 === "preparing") || (data7 === "countdown")) || (data7 === "accepting_answers")) || (data7 === "scoring")) || (data7 === "announcing")) || (data7 === "showing_result"))){
validate25.errors = [{instancePath:instancePath+"/round_state",schemaPath:"#/properties/round_state/enum",keyword:"enum",params:{allowedValues: schema44.properties.round_state.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid8 = _errs22 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.question !== undefined){
const _errs24 = errors;
if(!(validate28(data.question, {instancePath:instancePath+"/question",parentData:data,parentDataProperty:"question",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate28.errors : vErrors.concat(validate28.errors);
errors = vErrors.length;
}
var valid8 = _errs24 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.timer !== undefined){
let data9 = data.timer;
const _errs25 = errors;
const _errs26 = errors;
let valid10 = false;
let passing0 = null;
const _errs27 = errors;
if(!(validate26(data9, {instancePath:instancePath+"/timer",parentData:data,parentDataProperty:"timer",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate26.errors : vErrors.concat(validate26.errors);
errors = vErrors.length;
}
var _valid2 = _errs27 === errors;
if(_valid2){
valid10 = true;
passing0 = 0;
}
const _errs28 = errors;
if(data9 !== null){
const err6 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err6];
}
else {
vErrors.push(err6);
}
errors++;
}
var _valid2 = _errs28 === errors;
if(_valid2 && valid10){
valid10 = false;
passing0 = [passing0, 1];
}
else {
if(_valid2){
valid10 = true;
passing0 = 1;
}
}
if(!valid10){
const err7 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err7];
}
else {
vErrors.push(err7);
}
errors++;
validate25.errors = vErrors;
return false;
}
else {
errors = _errs26;
if(vErrors !== null){
if(_errs26){
vErrors.length = _errs26;
}
else {
vErrors = null;
}
}
}
var valid8 = _errs25 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.answer_stats !== undefined){
const _errs30 = errors;
if(!(validate31(data.answer_stats, {instancePath:instancePath+"/answer_stats",parentData:data,parentDataProperty:"answer_stats",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate31.errors : vErrors.concat(validate31.errors);
errors = vErrors.length;
}
var valid8 = _errs30 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.result !== undefined){
const _errs31 = errors;
if(!(validate33(data.result, {instancePath:instancePath+"/result",parentData:data,parentDataProperty:"result",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate33.errors : vErrors.concat(validate33.errors);
errors = vErrors.length;
}
var valid8 = _errs31 === errors;
}
else {
var valid8 = true;
}
}
}
}
}
}
}
}
}
}
else {
validate25.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate25.errors = vErrors;
return errors === 0;
}
validate25.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema68 = {"description":"Top N đã sắp xếp theo tie-break của domain. Client không sắp xếp lại.","type":"object","additionalProperties":false,"required":["entries","ranked_participants_count"],"properties":{"entries":{"type":"array","maxItems":50,"items":{"$ref":"#/$defs/leaderboard_entry"}},"ranked_participants_count":{"$ref":"#/$defs/count"}}};
const schema69 = {"type":"object","additionalProperties":false,"required":["rank","participant","total_score","correct_answers_count","total_correct_response_time_ms"],"properties":{"rank":{"type":"integer","minimum":1},"previous_rank":{"description":"Hạng trước lần cập nhật gần nhất; vắng mặt nếu mới vào bảng.","type":"integer","minimum":1},"participant":{"$ref":"#/$defs/participant"},"total_score":{"$ref":"#/$defs/count"},"correct_answers_count":{"$ref":"#/$defs/count"},"total_correct_response_time_ms":{"type":"integer","minimum":0,"maximum":9007199254740991}}};

function validate41(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate41.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((((data.rank === undefined) && (missing0 = "rank")) || ((data.participant === undefined) && (missing0 = "participant"))) || ((data.total_score === undefined) && (missing0 = "total_score"))) || ((data.correct_answers_count === undefined) && (missing0 = "correct_answers_count"))) || ((data.total_correct_response_time_ms === undefined) && (missing0 = "total_correct_response_time_ms"))){
validate41.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((((((key0 === "rank") || (key0 === "previous_rank")) || (key0 === "participant")) || (key0 === "total_score")) || (key0 === "correct_answers_count")) || (key0 === "total_correct_response_time_ms"))){
validate41.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.rank !== undefined){
let data0 = data.rank;
const _errs2 = errors;
if(!(((typeof data0 == "number") && (!(data0 % 1) && !isNaN(data0))) && (isFinite(data0)))){
validate41.errors = [{instancePath:instancePath+"/rank",schemaPath:"#/properties/rank/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs2){
if((typeof data0 == "number") && (isFinite(data0))){
if(data0 < 1 || isNaN(data0)){
validate41.errors = [{instancePath:instancePath+"/rank",schemaPath:"#/properties/rank/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.previous_rank !== undefined){
let data1 = data.previous_rank;
const _errs4 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate41.errors = [{instancePath:instancePath+"/previous_rank",schemaPath:"#/properties/previous_rank/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs4){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 < 1 || isNaN(data1)){
validate41.errors = [{instancePath:instancePath+"/previous_rank",schemaPath:"#/properties/previous_rank/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.participant !== undefined){
const _errs6 = errors;
if(!(validate35(data.participant, {instancePath:instancePath+"/participant",parentData:data,parentDataProperty:"participant",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate35.errors : vErrors.concat(validate35.errors);
errors = vErrors.length;
}
var valid0 = _errs6 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.total_score !== undefined){
let data3 = data.total_score;
const _errs7 = errors;
const _errs8 = errors;
if(!(((typeof data3 == "number") && (!(data3 % 1) && !isNaN(data3))) && (isFinite(data3)))){
validate41.errors = [{instancePath:instancePath+"/total_score",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs8){
if((typeof data3 == "number") && (isFinite(data3))){
if(data3 > 2147483647 || isNaN(data3)){
validate41.errors = [{instancePath:instancePath+"/total_score",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data3 < 0 || isNaN(data3)){
validate41.errors = [{instancePath:instancePath+"/total_score",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs7 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.correct_answers_count !== undefined){
let data4 = data.correct_answers_count;
const _errs10 = errors;
const _errs11 = errors;
if(!(((typeof data4 == "number") && (!(data4 % 1) && !isNaN(data4))) && (isFinite(data4)))){
validate41.errors = [{instancePath:instancePath+"/correct_answers_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs11){
if((typeof data4 == "number") && (isFinite(data4))){
if(data4 > 2147483647 || isNaN(data4)){
validate41.errors = [{instancePath:instancePath+"/correct_answers_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data4 < 0 || isNaN(data4)){
validate41.errors = [{instancePath:instancePath+"/correct_answers_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs10 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.total_correct_response_time_ms !== undefined){
let data5 = data.total_correct_response_time_ms;
const _errs13 = errors;
if(!(((typeof data5 == "number") && (!(data5 % 1) && !isNaN(data5))) && (isFinite(data5)))){
validate41.errors = [{instancePath:instancePath+"/total_correct_response_time_ms",schemaPath:"#/properties/total_correct_response_time_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs13){
if((typeof data5 == "number") && (isFinite(data5))){
if(data5 > 9007199254740991 || isNaN(data5)){
validate41.errors = [{instancePath:instancePath+"/total_correct_response_time_ms",schemaPath:"#/properties/total_correct_response_time_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data5 < 0 || isNaN(data5)){
validate41.errors = [{instancePath:instancePath+"/total_correct_response_time_ms",schemaPath:"#/properties/total_correct_response_time_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs13 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
}
}
else {
validate41.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate41.errors = vErrors;
return errors === 0;
}
validate41.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate40(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate40.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.entries === undefined) && (missing0 = "entries")) || ((data.ranked_participants_count === undefined) && (missing0 = "ranked_participants_count"))){
validate40.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "entries") || (key0 === "ranked_participants_count"))){
validate40.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.entries !== undefined){
let data0 = data.entries;
const _errs2 = errors;
if(errors === _errs2){
if(Array.isArray(data0)){
if(data0.length > 50){
validate40.errors = [{instancePath:instancePath+"/entries",schemaPath:"#/properties/entries/maxItems",keyword:"maxItems",params:{limit: 50},message:"must NOT have more than 50 items"}];
return false;
}
else {
var valid1 = true;
const len0 = data0.length;
for(let i0=0; i0<len0; i0++){
const _errs4 = errors;
if(!(validate41(data0[i0], {instancePath:instancePath+"/entries/" + i0,parentData:data0,parentDataProperty:i0,rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate41.errors : vErrors.concat(validate41.errors);
errors = vErrors.length;
}
var valid1 = _errs4 === errors;
if(!valid1){
break;
}
}
}
}
else {
validate40.errors = [{instancePath:instancePath+"/entries",schemaPath:"#/properties/entries/type",keyword:"type",params:{type: "array"},message:"must be array"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.ranked_participants_count !== undefined){
let data2 = data.ranked_participants_count;
const _errs5 = errors;
const _errs6 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate40.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs6){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 2147483647 || isNaN(data2)){
validate40.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate40.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate40.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate40.errors = vErrors;
return errors === 0;
}
validate40.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema73 = {"description":"Comment chọn lọc để hiển thị. Engine che (masked) text của đáp án đúng khi vòng chưa công bố để không lộ đáp án.","type":"object","additionalProperties":false,"required":["comment_id","participant","text_visibility"],"properties":{"comment_id":{"description":"Bằng event_id của PlatformEvent nguồn; dùng để dedup khi hiển thị.","$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"participant":{"$ref":"#/$defs/participant"},"text_visibility":{"type":"string","enum":["visible","masked"]},"text":{"type":"string","minLength":1,"maxLength":500},"verdict":{"description":"Kết quả chấm do Engine quyết định; vắng mặt nếu comment không thuộc vòng nào.","type":"string","enum":["correct","incorrect","ignored"]}},"if":{"properties":{"text_visibility":{"const":"visible"}},"required":["text_visibility"]},"then":{"required":["text"],"properties":{"text":true}},"else":{"properties":{"text":false}}};

function validate45(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate45.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
let valid0 = true;
const _errs2 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.text_visibility === undefined) && (missing0 = "text_visibility")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.text_visibility !== undefined){
if("visible" !== data.text_visibility){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs2 === errors;
errors = _errs1;
if(vErrors !== null){
if(_errs1){
vErrors.length = _errs1;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs4 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.text === undefined) && (missing1 = "text")){
validate45.errors = [{instancePath,schemaPath:"#/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs4 === errors;
valid0 = _valid0;
if(valid0){
var props0 = {};
props0.text = true;
props0.text_visibility = true;
}
ifClause0 = "then";
}
else {
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.text !== undefined){
validate45.errors = [{instancePath:instancePath+"/text",schemaPath:"#/else/properties/text/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid0 = _valid0;
if(valid0){
if(props0 !== true){
props0 = props0 || {};
props0.text = true;
}
}
ifClause0 = "else";
}
if(!valid0){
const err2 = {instancePath,schemaPath:"#/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate45.errors = vErrors;
return false;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((((data.comment_id === undefined) && (missing2 = "comment_id")) || ((data.participant === undefined) && (missing2 = "participant"))) || ((data.text_visibility === undefined) && (missing2 = "text_visibility"))){
validate45.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing2},message:"must have required property '"+missing2+"'"}];
return false;
}
else {
const _errs6 = errors;
for(const key0 in data){
if(!(((((key0 === "comment_id") || (key0 === "participant")) || (key0 === "text_visibility")) || (key0 === "text")) || (key0 === "verdict"))){
validate45.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs6 === errors){
if(data.comment_id !== undefined){
let data2 = data.comment_id;
const _errs7 = errors;
const _errs8 = errors;
if(errors === _errs8){
if(typeof data2 === "string"){
if(func2(data2) > 256){
validate45.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data2) < 1){
validate45.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate45.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs7 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.participant !== undefined){
const _errs10 = errors;
if(!(validate35(data.participant, {instancePath:instancePath+"/participant",parentData:data,parentDataProperty:"participant",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate35.errors : vErrors.concat(validate35.errors);
errors = vErrors.length;
}
var valid3 = _errs10 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.text_visibility !== undefined){
let data4 = data.text_visibility;
const _errs11 = errors;
if(typeof data4 !== "string"){
validate45.errors = [{instancePath:instancePath+"/text_visibility",schemaPath:"#/properties/text_visibility/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((data4 === "visible") || (data4 === "masked"))){
validate45.errors = [{instancePath:instancePath+"/text_visibility",schemaPath:"#/properties/text_visibility/enum",keyword:"enum",params:{allowedValues: schema73.properties.text_visibility.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid3 = _errs11 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.text !== undefined){
let data5 = data.text;
const _errs13 = errors;
if(errors === _errs13){
if(typeof data5 === "string"){
if(func2(data5) > 500){
validate45.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/maxLength",keyword:"maxLength",params:{limit: 500},message:"must NOT have more than 500 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate45.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate45.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs13 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.verdict !== undefined){
let data6 = data.verdict;
const _errs15 = errors;
if(typeof data6 !== "string"){
validate45.errors = [{instancePath:instancePath+"/verdict",schemaPath:"#/properties/verdict/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data6 === "correct") || (data6 === "incorrect")) || (data6 === "ignored"))){
validate45.errors = [{instancePath:instancePath+"/verdict",schemaPath:"#/properties/verdict/enum",keyword:"enum",params:{allowedValues: schema73.properties.verdict.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid3 = _errs15 === errors;
}
else {
var valid3 = true;
}
}
}
}
}
}
}
}
else {
validate45.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate45.errors = vErrors;
return errors === 0;
}
validate45.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema75 = {"type":"object","additionalProperties":false,"required":["is_ai_voice_enabled","current_job"],"properties":{"is_ai_voice_enabled":{"description":"true → Overlay phải hiển thị nhãn công bố giọng nói do AI tạo.","type":"boolean"},"current_job":{"oneOf":[{"$ref":"#/$defs/voice_job"},{"type":"null"}]}}};
const schema76 = {"type":"object","additionalProperties":false,"required":["voice_job_id","round_id","status"],"properties":{"voice_job_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"status":{"type":"string","enum":["queued","generating","playing","completed","failed","cancelled","timed_out"]},"voice_source":{"type":"string","enum":["openai_realtime","local_tts","prerecorded_clip"]}}};

function validate49(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate49.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.voice_job_id === undefined) && (missing0 = "voice_job_id")) || ((data.round_id === undefined) && (missing0 = "round_id"))) || ((data.status === undefined) && (missing0 = "status"))){
validate49.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((((key0 === "voice_job_id") || (key0 === "round_id")) || (key0 === "status")) || (key0 === "voice_source"))){
validate49.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.voice_job_id !== undefined){
let data0 = data.voice_job_id;
const _errs2 = errors;
const _errs3 = errors;
if(errors === _errs3){
if(typeof data0 === "string"){
if(func2(data0) > 256){
validate49.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate49.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate49.errors = [{instancePath:instancePath+"/voice_job_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.round_id !== undefined){
let data1 = data.round_id;
const _errs5 = errors;
const _errs6 = errors;
if(errors === _errs6){
if(typeof data1 === "string"){
if(func2(data1) > 256){
validate49.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data1) < 1){
validate49.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate49.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.status !== undefined){
let data2 = data.status;
const _errs8 = errors;
if(typeof data2 !== "string"){
validate49.errors = [{instancePath:instancePath+"/status",schemaPath:"#/properties/status/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((((((data2 === "queued") || (data2 === "generating")) || (data2 === "playing")) || (data2 === "completed")) || (data2 === "failed")) || (data2 === "cancelled")) || (data2 === "timed_out"))){
validate49.errors = [{instancePath:instancePath+"/status",schemaPath:"#/properties/status/enum",keyword:"enum",params:{allowedValues: schema76.properties.status.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.voice_source !== undefined){
let data3 = data.voice_source;
const _errs10 = errors;
if(typeof data3 !== "string"){
validate49.errors = [{instancePath:instancePath+"/voice_source",schemaPath:"#/properties/voice_source/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data3 === "openai_realtime") || (data3 === "local_tts")) || (data3 === "prerecorded_clip"))){
validate49.errors = [{instancePath:instancePath+"/voice_source",schemaPath:"#/properties/voice_source/enum",keyword:"enum",params:{allowedValues: schema76.properties.voice_source.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs10 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
else {
validate49.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate49.errors = vErrors;
return errors === 0;
}
validate49.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate48(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate48.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.is_ai_voice_enabled === undefined) && (missing0 = "is_ai_voice_enabled")) || ((data.current_job === undefined) && (missing0 = "current_job"))){
validate48.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "is_ai_voice_enabled") || (key0 === "current_job"))){
validate48.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.is_ai_voice_enabled !== undefined){
const _errs2 = errors;
if(typeof data.is_ai_voice_enabled !== "boolean"){
validate48.errors = [{instancePath:instancePath+"/is_ai_voice_enabled",schemaPath:"#/properties/is_ai_voice_enabled/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.current_job !== undefined){
let data1 = data.current_job;
const _errs4 = errors;
const _errs5 = errors;
let valid1 = false;
let passing0 = null;
const _errs6 = errors;
if(!(validate49(data1, {instancePath:instancePath+"/current_job",parentData:data,parentDataProperty:"current_job",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate49.errors : vErrors.concat(validate49.errors);
errors = vErrors.length;
}
var _valid0 = _errs6 === errors;
if(_valid0){
valid1 = true;
passing0 = 0;
}
const _errs7 = errors;
if(data1 !== null){
const err0 = {instancePath:instancePath+"/current_job",schemaPath:"#/properties/current_job/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs7 === errors;
if(_valid0 && valid1){
valid1 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid1 = true;
passing0 = 1;
}
}
if(!valid1){
const err1 = {instancePath:instancePath+"/current_job",schemaPath:"#/properties/current_job/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate48.errors = vErrors;
return false;
}
else {
errors = _errs5;
if(vErrors !== null){
if(_errs5){
vErrors.length = _errs5;
}
else {
vErrors = null;
}
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate48.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate48.errors = vErrors;
return errors === 0;
}
validate48.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema79 = {"type":"object","additionalProperties":false,"required":["platform","status"],"properties":{"platform":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform"},"status":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/connector_health"},"error_code":{"type":"string","pattern":"^[a-z][a-z0-9_]{0,63}$"}}};
const schema81 = {"type":"string","enum":["connected","degraded","reconnecting","unauthorized","unsupported","disconnected"]};
const pattern7 = new RegExp("^[a-z][a-z0-9_]{0,63}$", "u");

function validate52(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate52.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.platform === undefined) && (missing0 = "platform")) || ((data.status === undefined) && (missing0 = "status"))){
validate52.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "platform") || (key0 === "status")) || (key0 === "error_code"))){
validate52.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.platform !== undefined){
let data0 = data.platform;
const _errs2 = errors;
if(typeof data0 !== "string"){
validate52.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data0 === "youtube") || (data0 === "tiktok")) || (data0 === "simulator"))){
validate52.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/enum",keyword:"enum",params:{allowedValues: schema59.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.status !== undefined){
let data1 = data.status;
const _errs5 = errors;
if(typeof data1 !== "string"){
validate52.errors = [{instancePath:instancePath+"/status",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/connector_health/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((((data1 === "connected") || (data1 === "degraded")) || (data1 === "reconnecting")) || (data1 === "unauthorized")) || (data1 === "unsupported")) || (data1 === "disconnected"))){
validate52.errors = [{instancePath:instancePath+"/status",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/connector_health/enum",keyword:"enum",params:{allowedValues: schema81.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.error_code !== undefined){
let data2 = data.error_code;
const _errs8 = errors;
if(errors === _errs8){
if(typeof data2 === "string"){
if(!pattern7.test(data2)){
validate52.errors = [{instancePath:instancePath+"/error_code",schemaPath:"#/properties/error_code/pattern",keyword:"pattern",params:{pattern: "^[a-z][a-z0-9_]{0,63}$"},message:"must match pattern \""+"^[a-z][a-z0-9_]{0,63}$"+"\""}];
return false;
}
}
else {
validate52.errors = [{instancePath:instancePath+"/error_code",schemaPath:"#/properties/error_code/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate52.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate52.errors = vErrors;
return errors === 0;
}
validate52.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate20(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
/*# sourceURL="urn:live-quiz-studio:contracts:game-snapshot:v1" */;
let vErrors = null;
let errors = 0;
const evaluated0 = validate20.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
let valid0 = true;
const _errs2 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.session === undefined) && (missing0 = "session")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.session !== undefined){
let data0 = data.session;
const _errs4 = errors;
let valid2 = false;
const _errs5 = errors;
if(data0 !== null){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
var _valid1 = _errs5 === errors;
valid2 = valid2 || _valid1;
const _errs7 = errors;
if(errors === _errs7){
if(data0 && typeof data0 == "object" && !Array.isArray(data0)){
let missing1;
if((data0.session_state === undefined) && (missing1 = "session_state")){
const err2 = {};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
}
else {
if(data0.session_state !== undefined){
let data1 = data0.session_state;
if(!((data1 === "completed") || (data1 === "aborted"))){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
}
}
}
else {
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
var _valid1 = _errs7 === errors;
valid2 = valid2 || _valid1;
if(_valid1){
var props0 = {};
props0.session_state = true;
}
if(!valid2){
const err5 = {};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
}
else {
errors = _errs4;
if(vErrors !== null){
if(_errs4){
vErrors.length = _errs4;
}
else {
vErrors = null;
}
}
}
}
}
}
var _valid0 = _errs2 === errors;
errors = _errs1;
if(vErrors !== null){
if(_errs1){
vErrors.length = _errs1;
}
else {
vErrors = null;
}
}
if(_valid0){
const _errs10 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.round !== undefined){
if(data.round !== null){
validate20.errors = [{instancePath:instancePath+"/round",schemaPath:"#/then/properties/round/type",keyword:"type",params:{type: "null"},message:"must be null"}];
return false;
}
}
}
var _valid0 = _errs10 === errors;
valid0 = _valid0;
if(valid0){
var props1 = {};
props1.round = true;
props1.session = true;
}
}
if(!valid0){
const err6 = {instancePath,schemaPath:"#/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err6];
}
else {
vErrors.push(err6);
}
errors++;
validate20.errors = vErrors;
return false;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((((((((((((((data.schema_version === undefined) && (missing2 = "schema_version")) || ((data.message_type === undefined) && (missing2 = "message_type"))) || ((data.stream_id === undefined) && (missing2 = "stream_id"))) || ((data.sequence_number === undefined) && (missing2 = "sequence_number"))) || ((data.snapshot_version === undefined) && (missing2 = "snapshot_version"))) || ((data.generated_at === undefined) && (missing2 = "generated_at"))) || ((data.server_monotonic_ms === undefined) && (missing2 = "server_monotonic_ms"))) || ((data.session === undefined) && (missing2 = "session"))) || ((data.round === undefined) && (missing2 = "round"))) || ((data.leaderboard === undefined) && (missing2 = "leaderboard"))) || ((data.recent_comments === undefined) && (missing2 = "recent_comments"))) || ((data.voice === undefined) && (missing2 = "voice"))) || ((data.connectors === undefined) && (missing2 = "connectors"))){
validate20.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing2},message:"must have required property '"+missing2+"'"}];
return false;
}
else {
const _errs13 = errors;
for(const key0 in data){
if(!(func1.call(schema31.properties, key0))){
validate20.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs13 === errors){
if(data.schema_version !== undefined){
const _errs14 = errors;
if(1 !== data.schema_version){
validate20.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];
return false;
}
var valid5 = _errs14 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.message_type !== undefined){
const _errs15 = errors;
if("snapshot" !== data.message_type){
validate20.errors = [{instancePath:instancePath+"/message_type",schemaPath:"#/properties/message_type/const",keyword:"const",params:{allowedValue: "snapshot"},message:"must be equal to constant"}];
return false;
}
var valid5 = _errs15 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.stream_id !== undefined){
let data5 = data.stream_id;
const _errs16 = errors;
const _errs17 = errors;
if(errors === _errs17){
if(typeof data5 === "string"){
if(func2(data5) > 256){
validate20.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate20.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate20.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid5 = _errs16 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.sequence_number !== undefined){
let data6 = data.sequence_number;
const _errs19 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate20.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs19){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 9007199254740991 || isNaN(data6)){
validate20.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data6 < 0 || isNaN(data6)){
validate20.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid5 = _errs19 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.snapshot_version !== undefined){
let data7 = data.snapshot_version;
const _errs21 = errors;
if(!(((typeof data7 == "number") && (!(data7 % 1) && !isNaN(data7))) && (isFinite(data7)))){
validate20.errors = [{instancePath:instancePath+"/snapshot_version",schemaPath:"#/properties/snapshot_version/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs21){
if((typeof data7 == "number") && (isFinite(data7))){
if(data7 > 9007199254740991 || isNaN(data7)){
validate20.errors = [{instancePath:instancePath+"/snapshot_version",schemaPath:"#/properties/snapshot_version/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data7 < 1 || isNaN(data7)){
validate20.errors = [{instancePath:instancePath+"/snapshot_version",schemaPath:"#/properties/snapshot_version/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
}
var valid5 = _errs21 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.generated_at !== undefined){
let data8 = data.generated_at;
const _errs23 = errors;
const _errs24 = errors;
if(errors === _errs24){
if(errors === _errs24){
if(typeof data8 === "string"){
if(!pattern4.test(data8)){
validate20.errors = [{instancePath:instancePath+"/generated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];
return false;
}
else {
if(!(formats0.validate(data8))){
validate20.errors = [{instancePath:instancePath+"/generated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];
return false;
}
}
}
else {
validate20.errors = [{instancePath:instancePath+"/generated_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
}
var valid5 = _errs23 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.server_monotonic_ms !== undefined){
let data9 = data.server_monotonic_ms;
const _errs26 = errors;
const _errs27 = errors;
if(!(((typeof data9 == "number") && (!(data9 % 1) && !isNaN(data9))) && (isFinite(data9)))){
validate20.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs27){
if((typeof data9 == "number") && (isFinite(data9))){
if(data9 > 9007199254740991 || isNaN(data9)){
validate20.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data9 < 0 || isNaN(data9)){
validate20.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid5 = _errs26 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.session !== undefined){
let data10 = data.session;
const _errs29 = errors;
const _errs30 = errors;
let valid9 = false;
let passing0 = null;
const _errs31 = errors;
if(!(validate23(data10, {instancePath:instancePath+"/session",parentData:data,parentDataProperty:"session",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate23.errors : vErrors.concat(validate23.errors);
errors = vErrors.length;
}
var _valid2 = _errs31 === errors;
if(_valid2){
valid9 = true;
passing0 = 0;
}
const _errs32 = errors;
if(data10 !== null){
const err7 = {instancePath:instancePath+"/session",schemaPath:"#/properties/session/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err7];
}
else {
vErrors.push(err7);
}
errors++;
}
var _valid2 = _errs32 === errors;
if(_valid2 && valid9){
valid9 = false;
passing0 = [passing0, 1];
}
else {
if(_valid2){
valid9 = true;
passing0 = 1;
}
}
if(!valid9){
const err8 = {instancePath:instancePath+"/session",schemaPath:"#/properties/session/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err8];
}
else {
vErrors.push(err8);
}
errors++;
validate20.errors = vErrors;
return false;
}
else {
errors = _errs30;
if(vErrors !== null){
if(_errs30){
vErrors.length = _errs30;
}
else {
vErrors = null;
}
}
}
var valid5 = _errs29 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.round !== undefined){
let data11 = data.round;
const _errs34 = errors;
const _errs35 = errors;
let valid10 = false;
let passing1 = null;
const _errs36 = errors;
if(!(validate25(data11, {instancePath:instancePath+"/round",parentData:data,parentDataProperty:"round",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate25.errors : vErrors.concat(validate25.errors);
errors = vErrors.length;
}
var _valid3 = _errs36 === errors;
if(_valid3){
valid10 = true;
passing1 = 0;
}
const _errs37 = errors;
if(data11 !== null){
const err9 = {instancePath:instancePath+"/round",schemaPath:"#/properties/round/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err9];
}
else {
vErrors.push(err9);
}
errors++;
}
var _valid3 = _errs37 === errors;
if(_valid3 && valid10){
valid10 = false;
passing1 = [passing1, 1];
}
else {
if(_valid3){
valid10 = true;
passing1 = 1;
}
}
if(!valid10){
const err10 = {instancePath:instancePath+"/round",schemaPath:"#/properties/round/oneOf",keyword:"oneOf",params:{passingSchemas: passing1},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err10];
}
else {
vErrors.push(err10);
}
errors++;
validate20.errors = vErrors;
return false;
}
else {
errors = _errs35;
if(vErrors !== null){
if(_errs35){
vErrors.length = _errs35;
}
else {
vErrors = null;
}
}
}
var valid5 = _errs34 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.leaderboard !== undefined){
const _errs39 = errors;
if(!(validate40(data.leaderboard, {instancePath:instancePath+"/leaderboard",parentData:data,parentDataProperty:"leaderboard",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate40.errors : vErrors.concat(validate40.errors);
errors = vErrors.length;
}
var valid5 = _errs39 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.recent_comments !== undefined){
let data13 = data.recent_comments;
const _errs40 = errors;
if(errors === _errs40){
if(Array.isArray(data13)){
if(data13.length > 50){
validate20.errors = [{instancePath:instancePath+"/recent_comments",schemaPath:"#/properties/recent_comments/maxItems",keyword:"maxItems",params:{limit: 50},message:"must NOT have more than 50 items"}];
return false;
}
else {
var valid11 = true;
const len0 = data13.length;
for(let i0=0; i0<len0; i0++){
const _errs42 = errors;
if(!(validate45(data13[i0], {instancePath:instancePath+"/recent_comments/" + i0,parentData:data13,parentDataProperty:i0,rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate45.errors : vErrors.concat(validate45.errors);
errors = vErrors.length;
}
var valid11 = _errs42 === errors;
if(!valid11){
break;
}
}
}
}
else {
validate20.errors = [{instancePath:instancePath+"/recent_comments",schemaPath:"#/properties/recent_comments/type",keyword:"type",params:{type: "array"},message:"must be array"}];
return false;
}
}
var valid5 = _errs40 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.voice !== undefined){
const _errs43 = errors;
if(!(validate48(data.voice, {instancePath:instancePath+"/voice",parentData:data,parentDataProperty:"voice",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate48.errors : vErrors.concat(validate48.errors);
errors = vErrors.length;
}
var valid5 = _errs43 === errors;
}
else {
var valid5 = true;
}
if(valid5){
if(data.connectors !== undefined){
let data16 = data.connectors;
const _errs44 = errors;
if(errors === _errs44){
if(Array.isArray(data16)){
if(data16.length > 8){
validate20.errors = [{instancePath:instancePath+"/connectors",schemaPath:"#/properties/connectors/maxItems",keyword:"maxItems",params:{limit: 8},message:"must NOT have more than 8 items"}];
return false;
}
else {
var valid12 = true;
const len1 = data16.length;
for(let i1=0; i1<len1; i1++){
const _errs46 = errors;
if(!(validate52(data16[i1], {instancePath:instancePath+"/connectors/" + i1,parentData:data16,parentDataProperty:i1,rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate52.errors : vErrors.concat(validate52.errors);
errors = vErrors.length;
}
var valid12 = _errs46 === errors;
if(!valid12){
break;
}
}
}
}
else {
validate20.errors = [{instancePath:instancePath+"/connectors",schemaPath:"#/properties/connectors/type",keyword:"type",params:{type: "array"},message:"must be array"}];
return false;
}
}
var valid5 = _errs44 === errors;
}
else {
var valid5 = true;
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
else {
validate20.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate20.errors = vErrors;
return errors === 0;
}
validate20.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

export const validateOverlayDelta = validate54;
const schema82 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:overlay-delta:v1","title":"OverlayDelta","description":"Thay đổi tăng dần sau snapshot. Client chỉ apply khi stream_id khớp và sequence_number = last_applied + 1; nhỏ hơn hoặc bằng → bỏ qua (trùng); lớn hơn → gửi resync_request. Entity được thay thế nguyên khối (không merge field).","type":"object","additionalProperties":false,"required":["schema_version","message_type","stream_id","sequence_number","emitted_at","server_monotonic_ms","delta_type","payload"],"properties":{"schema_version":{"const":1},"message_type":{"const":"delta"},"stream_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"sequence_number":{"type":"integer","minimum":1,"maximum":9007199254740991},"emitted_at":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp"},"server_monotonic_ms":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms"},"delta_type":{"type":"string","enum":["session_updated","round_updated","round_timer_updated","answer_stats_updated","comment_added","leaderboard_updated","effect_triggered","voice_updated","connector_status_updated"]},"payload":{"type":"object"}},"allOf":[{"if":{"properties":{"delta_type":{"const":"session_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/session_updated"}}}},{"if":{"properties":{"delta_type":{"const":"round_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/round_updated"}}}},{"if":{"properties":{"delta_type":{"const":"round_timer_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/round_timer_updated"}}}},{"if":{"properties":{"delta_type":{"const":"answer_stats_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/answer_stats_updated"}}}},{"if":{"properties":{"delta_type":{"const":"comment_added"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/comment_added"}}}},{"if":{"properties":{"delta_type":{"const":"leaderboard_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/leaderboard_updated"}}}},{"if":{"properties":{"delta_type":{"const":"effect_triggered"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/effect_triggered"}}}},{"if":{"properties":{"delta_type":{"const":"voice_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/voice_updated"}}}},{"if":{"properties":{"delta_type":{"const":"connector_status_updated"}},"required":["delta_type"]},"then":{"properties":{"payload":{"$ref":"#/$defs/connector_status_updated"}}}}],"$defs":{"session_updated":{"type":"object","additionalProperties":false,"required":["session"],"properties":{"session":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/session"},{"type":"null"}]}}},"round_updated":{"description":"Thay toàn bộ round; null khi về idle.","type":"object","additionalProperties":false,"required":["round"],"properties":{"round":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/round"},{"type":"null"}]}}},"round_timer_updated":{"description":"Đổi deadline mà không gửi lại cả round (ví dụ đóng vòng thủ công).","type":"object","additionalProperties":false,"required":["round_id","timer"],"properties":{"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"timer":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/timer"},{"type":"null"}]}}},"answer_stats_updated":{"type":"object","additionalProperties":false,"required":["round_id","answer_stats"],"properties":{"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"answer_stats":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/answer_stats"}}},"comment_added":{"type":"object","additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/comment"}}},"leaderboard_updated":{"type":"object","additionalProperties":false,"required":["leaderboard"],"properties":{"leaderboard":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/leaderboard"}}},"effect_triggered":{"type":"object","additionalProperties":false,"required":["effect"],"properties":{"effect":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/effect"}}},"voice_updated":{"type":"object","additionalProperties":false,"required":["voice"],"properties":{"voice":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/voice"}}},"connector_status_updated":{"type":"object","additionalProperties":false,"required":["connector"],"properties":{"connector":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/connector"}}}}};
const schema83 = {"type":"object","additionalProperties":false,"required":["session"],"properties":{"session":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/session"},{"type":"null"}]}}};

function validate56(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate56.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((((data.session_id === undefined) && (missing0 = "session_id")) || ((data.session_state === undefined) && (missing0 = "session_state"))) || ((data.game_pack === undefined) && (missing0 = "game_pack"))) || ((data.completed_rounds_count === undefined) && (missing0 = "completed_rounds_count"))){
validate56.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((((key0 === "session_id") || (key0 === "session_state")) || (key0 === "game_pack")) || (key0 === "completed_rounds_count")) || (key0 === "total_questions_count"))){
validate56.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.session_id !== undefined){
let data0 = data.session_id;
const _errs2 = errors;
const _errs3 = errors;
if(errors === _errs3){
if(typeof data0 === "string"){
if(func2(data0) > 256){
validate56.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate56.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate56.errors = [{instancePath:instancePath+"/session_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.session_state !== undefined){
let data1 = data.session_state;
const _errs5 = errors;
if(typeof data1 !== "string"){
validate56.errors = [{instancePath:instancePath+"/session_state",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/session_state/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((data1 === "active") || (data1 === "paused")) || (data1 === "completed")) || (data1 === "aborted"))){
validate56.errors = [{instancePath:instancePath+"/session_state",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/session_state/enum",keyword:"enum",params:{allowedValues: schema39.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.game_pack !== undefined){
let data2 = data.game_pack;
const _errs8 = errors;
if(errors === _errs8){
if(data2 && typeof data2 == "object" && !Array.isArray(data2)){
let missing1;
if((((data2.game_pack_id === undefined) && (missing1 = "game_pack_id")) || ((data2.game_pack_version === undefined) && (missing1 = "game_pack_version"))) || ((data2.title === undefined) && (missing1 = "title"))){
validate56.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
else {
const _errs10 = errors;
for(const key1 in data2){
if(!(((key1 === "game_pack_id") || (key1 === "game_pack_version")) || (key1 === "title"))){
validate56.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs10 === errors){
if(data2.game_pack_id !== undefined){
let data3 = data2.game_pack_id;
const _errs11 = errors;
const _errs12 = errors;
if(errors === _errs12){
if(typeof data3 === "string"){
if(func2(data3) > 256){
validate56.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data3) < 1){
validate56.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate56.errors = [{instancePath:instancePath+"/game_pack/game_pack_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs11 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data2.game_pack_version !== undefined){
let data4 = data2.game_pack_version;
const _errs14 = errors;
const _errs15 = errors;
if(errors === _errs15){
if(typeof data4 === "string"){
if(!pattern5.test(data4)){
validate56.errors = [{instancePath:instancePath+"/game_pack/game_pack_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/pattern",keyword:"pattern",params:{pattern: "^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"},message:"must match pattern \""+"^(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})\\.(0|[1-9][0-9]{0,8})$"+"\""}];
return false;
}
}
else {
validate56.errors = [{instancePath:instancePath+"/game_pack/game_pack_version",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/semantic_version/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs14 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data2.title !== undefined){
let data5 = data2.title;
const _errs17 = errors;
if(errors === _errs17){
if(typeof data5 === "string"){
if(func2(data5) > 120){
validate56.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/maxLength",keyword:"maxLength",params:{limit: 120},message:"must NOT have more than 120 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate56.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate56.errors = [{instancePath:instancePath+"/game_pack/title",schemaPath:"#/properties/game_pack/properties/title/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs17 === errors;
}
else {
var valid3 = true;
}
}
}
}
}
}
else {
validate56.errors = [{instancePath:instancePath+"/game_pack",schemaPath:"#/properties/game_pack/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.completed_rounds_count !== undefined){
let data6 = data.completed_rounds_count;
const _errs19 = errors;
const _errs20 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate56.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs20){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 2147483647 || isNaN(data6)){
validate56.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data6 < 0 || isNaN(data6)){
validate56.errors = [{instancePath:instancePath+"/completed_rounds_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs19 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.total_questions_count !== undefined){
let data7 = data.total_questions_count;
const _errs22 = errors;
const _errs23 = errors;
if(!(((typeof data7 == "number") && (!(data7 % 1) && !isNaN(data7))) && (isFinite(data7)))){
validate56.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs23){
if((typeof data7 == "number") && (isFinite(data7))){
if(data7 > 2147483647 || isNaN(data7)){
validate56.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data7 < 0 || isNaN(data7)){
validate56.errors = [{instancePath:instancePath+"/total_questions_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs22 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
}
}
else {
validate56.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate56.errors = vErrors;
return errors === 0;
}
validate56.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate55(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate55.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.session === undefined) && (missing0 = "session")){
validate55.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "session")){
validate55.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.session !== undefined){
let data0 = data.session;
const _errs3 = errors;
let valid1 = false;
let passing0 = null;
const _errs4 = errors;
if(!(validate56(data0, {instancePath:instancePath+"/session",parentData:data,parentDataProperty:"session",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate56.errors : vErrors.concat(validate56.errors);
errors = vErrors.length;
}
var _valid0 = _errs4 === errors;
if(_valid0){
valid1 = true;
passing0 = 0;
}
const _errs5 = errors;
if(data0 !== null){
const err0 = {instancePath:instancePath+"/session",schemaPath:"#/properties/session/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs5 === errors;
if(_valid0 && valid1){
valid1 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid1 = true;
passing0 = 1;
}
}
if(!valid1){
const err1 = {instancePath:instancePath+"/session",schemaPath:"#/properties/session/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate55.errors = vErrors;
return false;
}
else {
errors = _errs3;
if(vErrors !== null){
if(_errs3){
vErrors.length = _errs3;
}
else {
vErrors = null;
}
}
}
}
}
}
}
else {
validate55.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate55.errors = vErrors;
return errors === 0;
}
validate55.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema91 = {"description":"Thay toàn bộ round; null khi về idle.","type":"object","additionalProperties":false,"required":["round"],"properties":{"round":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/round"},{"type":"null"}]}}};

function validate60(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate60.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
const _errs2 = errors;
let valid1 = true;
const _errs3 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.round_state === undefined) && (missing0 = "round_state")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.round_state !== undefined){
let data0 = data.round_state;
if(!((data0 === "announcing") || (data0 === "showing_result"))){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs3 === errors;
errors = _errs2;
if(vErrors !== null){
if(_errs2){
vErrors.length = _errs2;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.result === undefined) && (missing1 = "result")){
validate60.errors = [{instancePath,schemaPath:"#/allOf/0/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid1 = _valid0;
if(valid1){
var props0 = {};
props0.result = true;
props0.round_state = true;
}
ifClause0 = "then";
}
else {
const _errs6 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.result !== undefined){
validate60.errors = [{instancePath:instancePath+"/result",schemaPath:"#/allOf/0/else/properties/result/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs6 === errors;
valid1 = _valid0;
if(valid1){
if(props0 !== true){
props0 = props0 || {};
props0.result = true;
}
}
ifClause0 = "else";
}
if(!valid1){
const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate60.errors = vErrors;
return false;
}
var valid0 = _errs1 === errors;
if(valid0){
const _errs7 = errors;
const _errs8 = errors;
let valid4 = true;
const _errs9 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((data.round_state === undefined) && (missing2 = "round_state")){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
else {
if(data.round_state !== undefined){
let data2 = data.round_state;
if(!((data2 === "countdown") || (data2 === "accepting_answers"))){
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
}
}
var _valid1 = _errs9 === errors;
errors = _errs8;
if(vErrors !== null){
if(_errs8){
vErrors.length = _errs8;
}
else {
vErrors = null;
}
}
let ifClause1;
if(_valid1){
const _errs11 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.timer !== undefined){
if(!(validate26(data.timer, {instancePath:instancePath+"/timer",parentData:data,parentDataProperty:"timer",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate26.errors : vErrors.concat(validate26.errors);
errors = vErrors.length;
}
}
}
var _valid1 = _errs11 === errors;
valid4 = _valid1;
if(valid4){
var props1 = {};
props1.timer = true;
props1.round_state = true;
}
ifClause1 = "then";
}
else {
const _errs13 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.timer !== undefined){
if(data.timer !== null){
validate60.errors = [{instancePath:instancePath+"/timer",schemaPath:"#/allOf/1/else/properties/timer/type",keyword:"type",params:{type: "null"},message:"must be null"}];
return false;
}
}
}
var _valid1 = _errs13 === errors;
valid4 = _valid1;
if(valid4){
if(props1 !== true){
props1 = props1 || {};
props1.timer = true;
}
}
ifClause1 = "else";
}
if(!valid4){
const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: ifClause1},message:"must match \""+ifClause1+"\" schema"};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
validate60.errors = vErrors;
return false;
}
var valid0 = _errs7 === errors;
if(valid0){
if(props0 !== true && props1 !== undefined){
if(props1 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props1);
}
}
}
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing3;
if(((((((data.round_id === undefined) && (missing3 = "round_id")) || ((data.round_number === undefined) && (missing3 = "round_number"))) || ((data.round_state === undefined) && (missing3 = "round_state"))) || ((data.question === undefined) && (missing3 = "question"))) || ((data.timer === undefined) && (missing3 = "timer"))) || ((data.answer_stats === undefined) && (missing3 = "answer_stats"))){
validate60.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];
return false;
}
else {
const _errs16 = errors;
for(const key0 in data){
if(!(((((((key0 === "round_id") || (key0 === "round_number")) || (key0 === "round_state")) || (key0 === "question")) || (key0 === "timer")) || (key0 === "answer_stats")) || (key0 === "result"))){
validate60.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs16 === errors){
if(data.round_id !== undefined){
let data5 = data.round_id;
const _errs17 = errors;
const _errs18 = errors;
if(errors === _errs18){
if(typeof data5 === "string"){
if(func2(data5) > 256){
validate60.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate60.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate60.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid8 = _errs17 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.round_number !== undefined){
let data6 = data.round_number;
const _errs20 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate60.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs20){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 100000 || isNaN(data6)){
validate60.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/maximum",keyword:"maximum",params:{comparison: "<=", limit: 100000},message:"must be <= 100000"}];
return false;
}
else {
if(data6 < 1 || isNaN(data6)){
validate60.errors = [{instancePath:instancePath+"/round_number",schemaPath:"#/properties/round_number/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
}
var valid8 = _errs20 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.round_state !== undefined){
let data7 = data.round_state;
const _errs22 = errors;
if(typeof data7 !== "string"){
validate60.errors = [{instancePath:instancePath+"/round_state",schemaPath:"#/properties/round_state/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((((data7 === "preparing") || (data7 === "countdown")) || (data7 === "accepting_answers")) || (data7 === "scoring")) || (data7 === "announcing")) || (data7 === "showing_result"))){
validate60.errors = [{instancePath:instancePath+"/round_state",schemaPath:"#/properties/round_state/enum",keyword:"enum",params:{allowedValues: schema44.properties.round_state.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid8 = _errs22 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.question !== undefined){
const _errs24 = errors;
if(!(validate28(data.question, {instancePath:instancePath+"/question",parentData:data,parentDataProperty:"question",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate28.errors : vErrors.concat(validate28.errors);
errors = vErrors.length;
}
var valid8 = _errs24 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.timer !== undefined){
let data9 = data.timer;
const _errs25 = errors;
const _errs26 = errors;
let valid10 = false;
let passing0 = null;
const _errs27 = errors;
if(!(validate26(data9, {instancePath:instancePath+"/timer",parentData:data,parentDataProperty:"timer",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate26.errors : vErrors.concat(validate26.errors);
errors = vErrors.length;
}
var _valid2 = _errs27 === errors;
if(_valid2){
valid10 = true;
passing0 = 0;
}
const _errs28 = errors;
if(data9 !== null){
const err6 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err6];
}
else {
vErrors.push(err6);
}
errors++;
}
var _valid2 = _errs28 === errors;
if(_valid2 && valid10){
valid10 = false;
passing0 = [passing0, 1];
}
else {
if(_valid2){
valid10 = true;
passing0 = 1;
}
}
if(!valid10){
const err7 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err7];
}
else {
vErrors.push(err7);
}
errors++;
validate60.errors = vErrors;
return false;
}
else {
errors = _errs26;
if(vErrors !== null){
if(_errs26){
vErrors.length = _errs26;
}
else {
vErrors = null;
}
}
}
var valid8 = _errs25 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.answer_stats !== undefined){
const _errs30 = errors;
if(!(validate31(data.answer_stats, {instancePath:instancePath+"/answer_stats",parentData:data,parentDataProperty:"answer_stats",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate31.errors : vErrors.concat(validate31.errors);
errors = vErrors.length;
}
var valid8 = _errs30 === errors;
}
else {
var valid8 = true;
}
if(valid8){
if(data.result !== undefined){
const _errs31 = errors;
if(!(validate33(data.result, {instancePath:instancePath+"/result",parentData:data,parentDataProperty:"result",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate33.errors : vErrors.concat(validate33.errors);
errors = vErrors.length;
}
var valid8 = _errs31 === errors;
}
else {
var valid8 = true;
}
}
}
}
}
}
}
}
}
}
else {
validate60.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate60.errors = vErrors;
return errors === 0;
}
validate60.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate59(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate59.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.round === undefined) && (missing0 = "round")){
validate59.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "round")){
validate59.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.round !== undefined){
let data0 = data.round;
const _errs3 = errors;
let valid1 = false;
let passing0 = null;
const _errs4 = errors;
if(!(validate60(data0, {instancePath:instancePath+"/round",parentData:data,parentDataProperty:"round",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate60.errors : vErrors.concat(validate60.errors);
errors = vErrors.length;
}
var _valid0 = _errs4 === errors;
if(_valid0){
valid1 = true;
passing0 = 0;
}
const _errs5 = errors;
if(data0 !== null){
const err0 = {instancePath:instancePath+"/round",schemaPath:"#/properties/round/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs5 === errors;
if(_valid0 && valid1){
valid1 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid1 = true;
passing0 = 1;
}
}
if(!valid1){
const err1 = {instancePath:instancePath+"/round",schemaPath:"#/properties/round/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate59.errors = vErrors;
return false;
}
else {
errors = _errs3;
if(vErrors !== null){
if(_errs3){
vErrors.length = _errs3;
}
else {
vErrors = null;
}
}
}
}
}
}
}
else {
validate59.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate59.errors = vErrors;
return errors === 0;
}
validate59.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema94 = {"description":"Đổi deadline mà không gửi lại cả round (ví dụ đóng vòng thủ công).","type":"object","additionalProperties":false,"required":["round_id","timer"],"properties":{"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"timer":{"oneOf":[{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/timer"},{"type":"null"}]}}};

function validate69(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate69.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.phase === undefined) && (missing0 = "phase")) || ((data.starts_at_monotonic_ms === undefined) && (missing0 = "starts_at_monotonic_ms"))) || ((data.ends_at_monotonic_ms === undefined) && (missing0 = "ends_at_monotonic_ms"))){
validate69.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "phase") || (key0 === "starts_at_monotonic_ms")) || (key0 === "ends_at_monotonic_ms"))){
validate69.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.phase !== undefined){
let data0 = data.phase;
const _errs2 = errors;
if(typeof data0 !== "string"){
validate69.errors = [{instancePath:instancePath+"/phase",schemaPath:"#/properties/phase/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((data0 === "countdown") || (data0 === "accepting_answers"))){
validate69.errors = [{instancePath:instancePath+"/phase",schemaPath:"#/properties/phase/enum",keyword:"enum",params:{allowedValues: schema45.properties.phase.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.starts_at_monotonic_ms !== undefined){
let data1 = data.starts_at_monotonic_ms;
const _errs4 = errors;
const _errs5 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate69.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs5){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 > 9007199254740991 || isNaN(data1)){
validate69.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data1 < 0 || isNaN(data1)){
validate69.errors = [{instancePath:instancePath+"/starts_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.ends_at_monotonic_ms !== undefined){
let data2 = data.ends_at_monotonic_ms;
const _errs7 = errors;
const _errs8 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate69.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs8){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 9007199254740991 || isNaN(data2)){
validate69.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate69.errors = [{instancePath:instancePath+"/ends_at_monotonic_ms",schemaPath:"#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs7 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate69.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate69.errors = vErrors;
return errors === 0;
}
validate69.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate68(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate68.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.round_id === undefined) && (missing0 = "round_id")) || ((data.timer === undefined) && (missing0 = "timer"))){
validate68.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "round_id") || (key0 === "timer"))){
validate68.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.round_id !== undefined){
let data0 = data.round_id;
const _errs2 = errors;
const _errs3 = errors;
if(errors === _errs3){
if(typeof data0 === "string"){
if(func2(data0) > 256){
validate68.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate68.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate68.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.timer !== undefined){
let data1 = data.timer;
const _errs5 = errors;
const _errs6 = errors;
let valid2 = false;
let passing0 = null;
const _errs7 = errors;
if(!(validate69(data1, {instancePath:instancePath+"/timer",parentData:data,parentDataProperty:"timer",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate69.errors : vErrors.concat(validate69.errors);
errors = vErrors.length;
}
var _valid0 = _errs7 === errors;
if(_valid0){
valid2 = true;
passing0 = 0;
}
const _errs8 = errors;
if(data1 !== null){
const err0 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs8 === errors;
if(_valid0 && valid2){
valid2 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid2 = true;
passing0 = 1;
}
}
if(!valid2){
const err1 = {instancePath:instancePath+"/timer",schemaPath:"#/properties/timer/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate68.errors = vErrors;
return false;
}
else {
errors = _errs6;
if(vErrors !== null){
if(_errs6){
vErrors.length = _errs6;
}
else {
vErrors = null;
}
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate68.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate68.errors = vErrors;
return errors === 0;
}
validate68.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema99 = {"type":"object","additionalProperties":false,"required":["round_id","answer_stats"],"properties":{"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"answer_stats":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/answer_stats"}}};

function validate73(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate73.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((((data.unique_participants_count === undefined) && (missing0 = "unique_participants_count")) || ((data.accepted_comment_count === undefined) && (missing0 = "accepted_comment_count"))) || ((data.correct_users_count === undefined) && (missing0 = "correct_users_count"))){
validate73.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "unique_participants_count") || (key0 === "accepted_comment_count")) || (key0 === "correct_users_count"))){
validate73.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.unique_participants_count !== undefined){
let data0 = data.unique_participants_count;
const _errs2 = errors;
const _errs3 = errors;
if(!(((typeof data0 == "number") && (!(data0 % 1) && !isNaN(data0))) && (isFinite(data0)))){
validate73.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs3){
if((typeof data0 == "number") && (isFinite(data0))){
if(data0 > 2147483647 || isNaN(data0)){
validate73.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data0 < 0 || isNaN(data0)){
validate73.errors = [{instancePath:instancePath+"/unique_participants_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.accepted_comment_count !== undefined){
let data1 = data.accepted_comment_count;
const _errs5 = errors;
const _errs6 = errors;
if(!(((typeof data1 == "number") && (!(data1 % 1) && !isNaN(data1))) && (isFinite(data1)))){
validate73.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs6){
if((typeof data1 == "number") && (isFinite(data1))){
if(data1 > 2147483647 || isNaN(data1)){
validate73.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data1 < 0 || isNaN(data1)){
validate73.errors = [{instancePath:instancePath+"/accepted_comment_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.correct_users_count !== undefined){
let data2 = data.correct_users_count;
const _errs8 = errors;
const _errs9 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate73.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs9){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 2147483647 || isNaN(data2)){
validate73.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate73.errors = [{instancePath:instancePath+"/correct_users_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate73.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate73.errors = vErrors;
return errors === 0;
}
validate73.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate72(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate72.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.round_id === undefined) && (missing0 = "round_id")) || ((data.answer_stats === undefined) && (missing0 = "answer_stats"))){
validate72.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "round_id") || (key0 === "answer_stats"))){
validate72.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.round_id !== undefined){
let data0 = data.round_id;
const _errs2 = errors;
const _errs3 = errors;
if(errors === _errs3){
if(typeof data0 === "string"){
if(func2(data0) > 256){
validate72.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data0) < 1){
validate72.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate72.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.answer_stats !== undefined){
const _errs5 = errors;
if(!(validate73(data.answer_stats, {instancePath:instancePath+"/answer_stats",parentData:data,parentDataProperty:"answer_stats",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate73.errors : vErrors.concat(validate73.errors);
errors = vErrors.length;
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate72.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate72.errors = vErrors;
return errors === 0;
}
validate72.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema105 = {"type":"object","additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/comment"}}};

function validate77(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate77.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
let valid0 = true;
const _errs2 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.text_visibility === undefined) && (missing0 = "text_visibility")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.text_visibility !== undefined){
if("visible" !== data.text_visibility){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs2 === errors;
errors = _errs1;
if(vErrors !== null){
if(_errs1){
vErrors.length = _errs1;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs4 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.text === undefined) && (missing1 = "text")){
validate77.errors = [{instancePath,schemaPath:"#/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs4 === errors;
valid0 = _valid0;
if(valid0){
var props0 = {};
props0.text = true;
props0.text_visibility = true;
}
ifClause0 = "then";
}
else {
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.text !== undefined){
validate77.errors = [{instancePath:instancePath+"/text",schemaPath:"#/else/properties/text/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid0 = _valid0;
if(valid0){
if(props0 !== true){
props0 = props0 || {};
props0.text = true;
}
}
ifClause0 = "else";
}
if(!valid0){
const err2 = {instancePath,schemaPath:"#/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate77.errors = vErrors;
return false;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((((data.comment_id === undefined) && (missing2 = "comment_id")) || ((data.participant === undefined) && (missing2 = "participant"))) || ((data.text_visibility === undefined) && (missing2 = "text_visibility"))){
validate77.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing2},message:"must have required property '"+missing2+"'"}];
return false;
}
else {
const _errs6 = errors;
for(const key0 in data){
if(!(((((key0 === "comment_id") || (key0 === "participant")) || (key0 === "text_visibility")) || (key0 === "text")) || (key0 === "verdict"))){
validate77.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs6 === errors){
if(data.comment_id !== undefined){
let data2 = data.comment_id;
const _errs7 = errors;
const _errs8 = errors;
if(errors === _errs8){
if(typeof data2 === "string"){
if(func2(data2) > 256){
validate77.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data2) < 1){
validate77.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate77.errors = [{instancePath:instancePath+"/comment_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs7 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.participant !== undefined){
const _errs10 = errors;
if(!(validate35(data.participant, {instancePath:instancePath+"/participant",parentData:data,parentDataProperty:"participant",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate35.errors : vErrors.concat(validate35.errors);
errors = vErrors.length;
}
var valid3 = _errs10 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.text_visibility !== undefined){
let data4 = data.text_visibility;
const _errs11 = errors;
if(typeof data4 !== "string"){
validate77.errors = [{instancePath:instancePath+"/text_visibility",schemaPath:"#/properties/text_visibility/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((data4 === "visible") || (data4 === "masked"))){
validate77.errors = [{instancePath:instancePath+"/text_visibility",schemaPath:"#/properties/text_visibility/enum",keyword:"enum",params:{allowedValues: schema73.properties.text_visibility.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid3 = _errs11 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.text !== undefined){
let data5 = data.text;
const _errs13 = errors;
if(errors === _errs13){
if(typeof data5 === "string"){
if(func2(data5) > 500){
validate77.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/maxLength",keyword:"maxLength",params:{limit: 500},message:"must NOT have more than 500 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate77.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate77.errors = [{instancePath:instancePath+"/text",schemaPath:"#/properties/text/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs13 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.verdict !== undefined){
let data6 = data.verdict;
const _errs15 = errors;
if(typeof data6 !== "string"){
validate77.errors = [{instancePath:instancePath+"/verdict",schemaPath:"#/properties/verdict/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data6 === "correct") || (data6 === "incorrect")) || (data6 === "ignored"))){
validate77.errors = [{instancePath:instancePath+"/verdict",schemaPath:"#/properties/verdict/enum",keyword:"enum",params:{allowedValues: schema73.properties.verdict.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid3 = _errs15 === errors;
}
else {
var valid3 = true;
}
}
}
}
}
}
}
}
else {
validate77.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate77.errors = vErrors;
return errors === 0;
}
validate77.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate76(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate76.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.comment === undefined) && (missing0 = "comment")){
validate76.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "comment")){
validate76.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.comment !== undefined){
if(!(validate77(data.comment, {instancePath:instancePath+"/comment",parentData:data,parentDataProperty:"comment",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate77.errors : vErrors.concat(validate77.errors);
errors = vErrors.length;
}
}
}
}
}
else {
validate76.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate76.errors = vErrors;
return errors === 0;
}
validate76.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema108 = {"type":"object","additionalProperties":false,"required":["leaderboard"],"properties":{"leaderboard":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/leaderboard"}}};

function validate82(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate82.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.entries === undefined) && (missing0 = "entries")) || ((data.ranked_participants_count === undefined) && (missing0 = "ranked_participants_count"))){
validate82.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "entries") || (key0 === "ranked_participants_count"))){
validate82.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.entries !== undefined){
let data0 = data.entries;
const _errs2 = errors;
if(errors === _errs2){
if(Array.isArray(data0)){
if(data0.length > 50){
validate82.errors = [{instancePath:instancePath+"/entries",schemaPath:"#/properties/entries/maxItems",keyword:"maxItems",params:{limit: 50},message:"must NOT have more than 50 items"}];
return false;
}
else {
var valid1 = true;
const len0 = data0.length;
for(let i0=0; i0<len0; i0++){
const _errs4 = errors;
if(!(validate41(data0[i0], {instancePath:instancePath+"/entries/" + i0,parentData:data0,parentDataProperty:i0,rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate41.errors : vErrors.concat(validate41.errors);
errors = vErrors.length;
}
var valid1 = _errs4 === errors;
if(!valid1){
break;
}
}
}
}
else {
validate82.errors = [{instancePath:instancePath+"/entries",schemaPath:"#/properties/entries/type",keyword:"type",params:{type: "array"},message:"must be array"}];
return false;
}
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.ranked_participants_count !== undefined){
let data2 = data.ranked_participants_count;
const _errs5 = errors;
const _errs6 = errors;
if(!(((typeof data2 == "number") && (!(data2 % 1) && !isNaN(data2))) && (isFinite(data2)))){
validate82.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs6){
if((typeof data2 == "number") && (isFinite(data2))){
if(data2 > 2147483647 || isNaN(data2)){
validate82.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 2147483647},message:"must be <= 2147483647"}];
return false;
}
else {
if(data2 < 0 || isNaN(data2)){
validate82.errors = [{instancePath:instancePath+"/ranked_participants_count",schemaPath:"#/$defs/count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate82.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate82.errors = vErrors;
return errors === 0;
}
validate82.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate81(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate81.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.leaderboard === undefined) && (missing0 = "leaderboard")){
validate81.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "leaderboard")){
validate81.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.leaderboard !== undefined){
if(!(validate82(data.leaderboard, {instancePath:instancePath+"/leaderboard",parentData:data,parentDataProperty:"leaderboard",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate82.errors : vErrors.concat(validate82.errors);
errors = vErrors.length;
}
}
}
}
}
else {
validate81.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate81.errors = vErrors;
return errors === 0;
}
validate81.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema111 = {"type":"object","additionalProperties":false,"required":["effect"],"properties":{"effect":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/effect"}}};
const schema112 = {"description":"Hiệu ứng một lần. Client dedup theo effect_id; snapshot không chứa effect nên reconnect không phát lại.","type":"object","additionalProperties":false,"required":["effect_id","effect_type"],"properties":{"effect_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"effect_type":{"type":"string","enum":["round_started","time_up","correct_answer","winner_revealed","gift_received"]},"round_id":{"$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"participant":{"$ref":"#/$defs/participant"},"gift":{"type":"object","additionalProperties":false,"required":["gift_name","gift_count"],"properties":{"gift_name":{"type":"string","minLength":1,"maxLength":128},"gift_count":{"type":"integer","minimum":1,"maximum":1000000}}}},"if":{"properties":{"effect_type":{"const":"gift_received"}},"required":["effect_type"]},"then":{"required":["gift","participant"],"properties":{"gift":true,"participant":true}},"else":{"properties":{"gift":false}}};

function validate87(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate87.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
let valid0 = true;
const _errs2 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.effect_type === undefined) && (missing0 = "effect_type")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.effect_type !== undefined){
if("gift_received" !== data.effect_type){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs2 === errors;
errors = _errs1;
if(vErrors !== null){
if(_errs1){
vErrors.length = _errs1;
}
else {
vErrors = null;
}
}
let ifClause0;
if(_valid0){
const _errs4 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if(((data.gift === undefined) && (missing1 = "gift")) || ((data.participant === undefined) && (missing1 = "participant"))){
validate87.errors = [{instancePath,schemaPath:"#/then/required",keyword:"required",params:{missingProperty: missing1},message:"must have required property '"+missing1+"'"}];
return false;
}
}
var _valid0 = _errs4 === errors;
valid0 = _valid0;
if(valid0){
var props0 = {};
props0.gift = true;
props0.participant = true;
props0.effect_type = true;
}
ifClause0 = "then";
}
else {
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.gift !== undefined){
validate87.errors = [{instancePath:instancePath+"/gift",schemaPath:"#/else/properties/gift/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
}
var _valid0 = _errs5 === errors;
valid0 = _valid0;
if(valid0){
if(props0 !== true){
props0 = props0 || {};
props0.gift = true;
}
}
ifClause0 = "else";
}
if(!valid0){
const err2 = {instancePath,schemaPath:"#/if",keyword:"if",params:{failingKeyword: ifClause0},message:"must match \""+ifClause0+"\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate87.errors = vErrors;
return false;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if(((data.effect_id === undefined) && (missing2 = "effect_id")) || ((data.effect_type === undefined) && (missing2 = "effect_type"))){
validate87.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing2},message:"must have required property '"+missing2+"'"}];
return false;
}
else {
const _errs6 = errors;
for(const key0 in data){
if(!(((((key0 === "effect_id") || (key0 === "effect_type")) || (key0 === "round_id")) || (key0 === "participant")) || (key0 === "gift"))){
validate87.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs6 === errors){
if(data.effect_id !== undefined){
let data2 = data.effect_id;
const _errs7 = errors;
const _errs8 = errors;
if(errors === _errs8){
if(typeof data2 === "string"){
if(func2(data2) > 256){
validate87.errors = [{instancePath:instancePath+"/effect_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data2) < 1){
validate87.errors = [{instancePath:instancePath+"/effect_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate87.errors = [{instancePath:instancePath+"/effect_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs7 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.effect_type !== undefined){
let data3 = data.effect_type;
const _errs10 = errors;
if(typeof data3 !== "string"){
validate87.errors = [{instancePath:instancePath+"/effect_type",schemaPath:"#/properties/effect_type/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((((data3 === "round_started") || (data3 === "time_up")) || (data3 === "correct_answer")) || (data3 === "winner_revealed")) || (data3 === "gift_received"))){
validate87.errors = [{instancePath:instancePath+"/effect_type",schemaPath:"#/properties/effect_type/enum",keyword:"enum",params:{allowedValues: schema112.properties.effect_type.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid3 = _errs10 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.round_id !== undefined){
let data4 = data.round_id;
const _errs12 = errors;
const _errs13 = errors;
if(errors === _errs13){
if(typeof data4 === "string"){
if(func2(data4) > 256){
validate87.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data4) < 1){
validate87.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate87.errors = [{instancePath:instancePath+"/round_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid3 = _errs12 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.participant !== undefined){
const _errs15 = errors;
if(!(validate35(data.participant, {instancePath:instancePath+"/participant",parentData:data,parentDataProperty:"participant",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate35.errors : vErrors.concat(validate35.errors);
errors = vErrors.length;
}
var valid3 = _errs15 === errors;
}
else {
var valid3 = true;
}
if(valid3){
if(data.gift !== undefined){
let data6 = data.gift;
const _errs16 = errors;
if(errors === _errs16){
if(data6 && typeof data6 == "object" && !Array.isArray(data6)){
let missing3;
if(((data6.gift_name === undefined) && (missing3 = "gift_name")) || ((data6.gift_count === undefined) && (missing3 = "gift_count"))){
validate87.errors = [{instancePath:instancePath+"/gift",schemaPath:"#/properties/gift/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];
return false;
}
else {
const _errs18 = errors;
for(const key1 in data6){
if(!((key1 === "gift_name") || (key1 === "gift_count"))){
validate87.errors = [{instancePath:instancePath+"/gift",schemaPath:"#/properties/gift/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key1},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs18 === errors){
if(data6.gift_name !== undefined){
let data7 = data6.gift_name;
const _errs19 = errors;
if(errors === _errs19){
if(typeof data7 === "string"){
if(func2(data7) > 128){
validate87.errors = [{instancePath:instancePath+"/gift/gift_name",schemaPath:"#/properties/gift/properties/gift_name/maxLength",keyword:"maxLength",params:{limit: 128},message:"must NOT have more than 128 characters"}];
return false;
}
else {
if(func2(data7) < 1){
validate87.errors = [{instancePath:instancePath+"/gift/gift_name",schemaPath:"#/properties/gift/properties/gift_name/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate87.errors = [{instancePath:instancePath+"/gift/gift_name",schemaPath:"#/properties/gift/properties/gift_name/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs19 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data6.gift_count !== undefined){
let data8 = data6.gift_count;
const _errs21 = errors;
if(!(((typeof data8 == "number") && (!(data8 % 1) && !isNaN(data8))) && (isFinite(data8)))){
validate87.errors = [{instancePath:instancePath+"/gift/gift_count",schemaPath:"#/properties/gift/properties/gift_count/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs21){
if((typeof data8 == "number") && (isFinite(data8))){
if(data8 > 1000000 || isNaN(data8)){
validate87.errors = [{instancePath:instancePath+"/gift/gift_count",schemaPath:"#/properties/gift/properties/gift_count/maximum",keyword:"maximum",params:{comparison: "<=", limit: 1000000},message:"must be <= 1000000"}];
return false;
}
else {
if(data8 < 1 || isNaN(data8)){
validate87.errors = [{instancePath:instancePath+"/gift/gift_count",schemaPath:"#/properties/gift/properties/gift_count/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
}
var valid6 = _errs21 === errors;
}
else {
var valid6 = true;
}
}
}
}
}
else {
validate87.errors = [{instancePath:instancePath+"/gift",schemaPath:"#/properties/gift/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
var valid3 = _errs16 === errors;
}
else {
var valid3 = true;
}
}
}
}
}
}
}
}
else {
validate87.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate87.errors = vErrors;
return errors === 0;
}
validate87.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate86(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate86.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.effect === undefined) && (missing0 = "effect")){
validate86.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "effect")){
validate86.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.effect !== undefined){
if(!(validate87(data.effect, {instancePath:instancePath+"/effect",parentData:data,parentDataProperty:"effect",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate87.errors : vErrors.concat(validate87.errors);
errors = vErrors.length;
}
}
}
}
}
else {
validate86.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate86.errors = vErrors;
return errors === 0;
}
validate86.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema115 = {"type":"object","additionalProperties":false,"required":["voice"],"properties":{"voice":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/voice"}}};

function validate92(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate92.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.is_ai_voice_enabled === undefined) && (missing0 = "is_ai_voice_enabled")) || ((data.current_job === undefined) && (missing0 = "current_job"))){
validate92.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!((key0 === "is_ai_voice_enabled") || (key0 === "current_job"))){
validate92.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.is_ai_voice_enabled !== undefined){
const _errs2 = errors;
if(typeof data.is_ai_voice_enabled !== "boolean"){
validate92.errors = [{instancePath:instancePath+"/is_ai_voice_enabled",schemaPath:"#/properties/is_ai_voice_enabled/type",keyword:"type",params:{type: "boolean"},message:"must be boolean"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.current_job !== undefined){
let data1 = data.current_job;
const _errs4 = errors;
const _errs5 = errors;
let valid1 = false;
let passing0 = null;
const _errs6 = errors;
if(!(validate49(data1, {instancePath:instancePath+"/current_job",parentData:data,parentDataProperty:"current_job",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate49.errors : vErrors.concat(validate49.errors);
errors = vErrors.length;
}
var _valid0 = _errs6 === errors;
if(_valid0){
valid1 = true;
passing0 = 0;
}
const _errs7 = errors;
if(data1 !== null){
const err0 = {instancePath:instancePath+"/current_job",schemaPath:"#/properties/current_job/oneOf/1/type",keyword:"type",params:{type: "null"},message:"must be null"};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
var _valid0 = _errs7 === errors;
if(_valid0 && valid1){
valid1 = false;
passing0 = [passing0, 1];
}
else {
if(_valid0){
valid1 = true;
passing0 = 1;
}
}
if(!valid1){
const err1 = {instancePath:instancePath+"/current_job",schemaPath:"#/properties/current_job/oneOf",keyword:"oneOf",params:{passingSchemas: passing0},message:"must match exactly one schema in oneOf"};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
validate92.errors = vErrors;
return false;
}
else {
errors = _errs5;
if(vErrors !== null){
if(_errs5){
vErrors.length = _errs5;
}
else {
vErrors = null;
}
}
}
var valid0 = _errs4 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
else {
validate92.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate92.errors = vErrors;
return errors === 0;
}
validate92.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate91(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate91.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.voice === undefined) && (missing0 = "voice")){
validate91.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "voice")){
validate91.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.voice !== undefined){
if(!(validate92(data.voice, {instancePath:instancePath+"/voice",parentData:data,parentDataProperty:"voice",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate92.errors : vErrors.concat(validate92.errors);
errors = vErrors.length;
}
}
}
}
}
else {
validate91.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate91.errors = vErrors;
return errors === 0;
}
validate91.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

const schema117 = {"type":"object","additionalProperties":false,"required":["connector"],"properties":{"connector":{"$ref":"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/connector"}}};

function validate97(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate97.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if(((data.platform === undefined) && (missing0 = "platform")) || ((data.status === undefined) && (missing0 = "status"))){
validate97.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(((key0 === "platform") || (key0 === "status")) || (key0 === "error_code"))){
validate97.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.platform !== undefined){
let data0 = data.platform;
const _errs2 = errors;
if(typeof data0 !== "string"){
validate97.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data0 === "youtube") || (data0 === "tiktok")) || (data0 === "simulator"))){
validate97.errors = [{instancePath:instancePath+"/platform",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/platform/enum",keyword:"enum",params:{allowedValues: schema59.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs2 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.status !== undefined){
let data1 = data.status;
const _errs5 = errors;
if(typeof data1 !== "string"){
validate97.errors = [{instancePath:instancePath+"/status",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/connector_health/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((((((data1 === "connected") || (data1 === "degraded")) || (data1 === "reconnecting")) || (data1 === "unauthorized")) || (data1 === "unsupported")) || (data1 === "disconnected"))){
validate97.errors = [{instancePath:instancePath+"/status",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/connector_health/enum",keyword:"enum",params:{allowedValues: schema81.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid0 = _errs5 === errors;
}
else {
var valid0 = true;
}
if(valid0){
if(data.error_code !== undefined){
let data2 = data.error_code;
const _errs8 = errors;
if(errors === _errs8){
if(typeof data2 === "string"){
if(!pattern7.test(data2)){
validate97.errors = [{instancePath:instancePath+"/error_code",schemaPath:"#/properties/error_code/pattern",keyword:"pattern",params:{pattern: "^[a-z][a-z0-9_]{0,63}$"},message:"must match pattern \""+"^[a-z][a-z0-9_]{0,63}$"+"\""}];
return false;
}
}
else {
validate97.errors = [{instancePath:instancePath+"/error_code",schemaPath:"#/properties/error_code/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid0 = _errs8 === errors;
}
else {
var valid0 = true;
}
}
}
}
}
}
else {
validate97.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate97.errors = vErrors;
return errors === 0;
}
validate97.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate96(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
let vErrors = null;
let errors = 0;
const evaluated0 = validate96.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.connector === undefined) && (missing0 = "connector")){
validate96.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing0},message:"must have required property '"+missing0+"'"}];
return false;
}
else {
const _errs1 = errors;
for(const key0 in data){
if(!(key0 === "connector")){
validate96.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs1 === errors){
if(data.connector !== undefined){
if(!(validate97(data.connector, {instancePath:instancePath+"/connector",parentData:data,parentDataProperty:"connector",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate97.errors : vErrors.concat(validate97.errors);
errors = vErrors.length;
}
}
}
}
}
else {
validate96.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate96.errors = vErrors;
return errors === 0;
}
validate96.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};


function validate54(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
/*# sourceURL="urn:live-quiz-studio:contracts:overlay-delta:v1" */;
let vErrors = null;
let errors = 0;
const evaluated0 = validate54.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
const _errs2 = errors;
let valid1 = true;
const _errs3 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.delta_type === undefined) && (missing0 = "delta_type")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("session_updated" !== data.delta_type){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs3 === errors;
errors = _errs2;
if(vErrors !== null){
if(_errs2){
vErrors.length = _errs2;
}
else {
vErrors = null;
}
}
if(_valid0){
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate55(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate55.errors : vErrors.concat(validate55.errors);
errors = vErrors.length;
}
}
}
var _valid0 = _errs5 === errors;
valid1 = _valid0;
if(valid1){
var props0 = {};
props0.payload = true;
props0.delta_type = true;
}
}
if(!valid1){
const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs1 === errors;
if(valid0){
const _errs7 = errors;
const _errs8 = errors;
let valid4 = true;
const _errs9 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing1;
if((data.delta_type === undefined) && (missing1 = "delta_type")){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("round_updated" !== data.delta_type){
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
}
}
var _valid1 = _errs9 === errors;
errors = _errs8;
if(vErrors !== null){
if(_errs8){
vErrors.length = _errs8;
}
else {
vErrors = null;
}
}
if(_valid1){
const _errs11 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate59(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate59.errors : vErrors.concat(validate59.errors);
errors = vErrors.length;
}
}
}
var _valid1 = _errs11 === errors;
valid4 = _valid1;
if(valid4){
var props1 = {};
props1.payload = true;
props1.delta_type = true;
}
}
if(!valid4){
const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs7 === errors;
if(valid0){
if(props0 !== true && props1 !== undefined){
if(props1 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props1);
}
}
const _errs13 = errors;
const _errs14 = errors;
let valid7 = true;
const _errs15 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((data.delta_type === undefined) && (missing2 = "delta_type")){
const err6 = {};
if(vErrors === null){
vErrors = [err6];
}
else {
vErrors.push(err6);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("round_timer_updated" !== data.delta_type){
const err7 = {};
if(vErrors === null){
vErrors = [err7];
}
else {
vErrors.push(err7);
}
errors++;
}
}
}
}
var _valid2 = _errs15 === errors;
errors = _errs14;
if(vErrors !== null){
if(_errs14){
vErrors.length = _errs14;
}
else {
vErrors = null;
}
}
if(_valid2){
const _errs17 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate68(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate68.errors : vErrors.concat(validate68.errors);
errors = vErrors.length;
}
}
}
var _valid2 = _errs17 === errors;
valid7 = _valid2;
if(valid7){
var props2 = {};
props2.payload = true;
props2.delta_type = true;
}
}
if(!valid7){
const err8 = {instancePath,schemaPath:"#/allOf/2/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err8];
}
else {
vErrors.push(err8);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs13 === errors;
if(valid0){
if(props0 !== true && props2 !== undefined){
if(props2 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props2);
}
}
const _errs19 = errors;
const _errs20 = errors;
let valid10 = true;
const _errs21 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing3;
if((data.delta_type === undefined) && (missing3 = "delta_type")){
const err9 = {};
if(vErrors === null){
vErrors = [err9];
}
else {
vErrors.push(err9);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("answer_stats_updated" !== data.delta_type){
const err10 = {};
if(vErrors === null){
vErrors = [err10];
}
else {
vErrors.push(err10);
}
errors++;
}
}
}
}
var _valid3 = _errs21 === errors;
errors = _errs20;
if(vErrors !== null){
if(_errs20){
vErrors.length = _errs20;
}
else {
vErrors = null;
}
}
if(_valid3){
const _errs23 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate72(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate72.errors : vErrors.concat(validate72.errors);
errors = vErrors.length;
}
}
}
var _valid3 = _errs23 === errors;
valid10 = _valid3;
if(valid10){
var props3 = {};
props3.payload = true;
props3.delta_type = true;
}
}
if(!valid10){
const err11 = {instancePath,schemaPath:"#/allOf/3/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err11];
}
else {
vErrors.push(err11);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs19 === errors;
if(valid0){
if(props0 !== true && props3 !== undefined){
if(props3 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props3);
}
}
const _errs25 = errors;
const _errs26 = errors;
let valid13 = true;
const _errs27 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing4;
if((data.delta_type === undefined) && (missing4 = "delta_type")){
const err12 = {};
if(vErrors === null){
vErrors = [err12];
}
else {
vErrors.push(err12);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("comment_added" !== data.delta_type){
const err13 = {};
if(vErrors === null){
vErrors = [err13];
}
else {
vErrors.push(err13);
}
errors++;
}
}
}
}
var _valid4 = _errs27 === errors;
errors = _errs26;
if(vErrors !== null){
if(_errs26){
vErrors.length = _errs26;
}
else {
vErrors = null;
}
}
if(_valid4){
const _errs29 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate76(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate76.errors : vErrors.concat(validate76.errors);
errors = vErrors.length;
}
}
}
var _valid4 = _errs29 === errors;
valid13 = _valid4;
if(valid13){
var props4 = {};
props4.payload = true;
props4.delta_type = true;
}
}
if(!valid13){
const err14 = {instancePath,schemaPath:"#/allOf/4/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err14];
}
else {
vErrors.push(err14);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs25 === errors;
if(valid0){
if(props0 !== true && props4 !== undefined){
if(props4 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props4);
}
}
const _errs31 = errors;
const _errs32 = errors;
let valid16 = true;
const _errs33 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing5;
if((data.delta_type === undefined) && (missing5 = "delta_type")){
const err15 = {};
if(vErrors === null){
vErrors = [err15];
}
else {
vErrors.push(err15);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("leaderboard_updated" !== data.delta_type){
const err16 = {};
if(vErrors === null){
vErrors = [err16];
}
else {
vErrors.push(err16);
}
errors++;
}
}
}
}
var _valid5 = _errs33 === errors;
errors = _errs32;
if(vErrors !== null){
if(_errs32){
vErrors.length = _errs32;
}
else {
vErrors = null;
}
}
if(_valid5){
const _errs35 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate81(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate81.errors : vErrors.concat(validate81.errors);
errors = vErrors.length;
}
}
}
var _valid5 = _errs35 === errors;
valid16 = _valid5;
if(valid16){
var props5 = {};
props5.payload = true;
props5.delta_type = true;
}
}
if(!valid16){
const err17 = {instancePath,schemaPath:"#/allOf/5/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err17];
}
else {
vErrors.push(err17);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs31 === errors;
if(valid0){
if(props0 !== true && props5 !== undefined){
if(props5 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props5);
}
}
const _errs37 = errors;
const _errs38 = errors;
let valid19 = true;
const _errs39 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing6;
if((data.delta_type === undefined) && (missing6 = "delta_type")){
const err18 = {};
if(vErrors === null){
vErrors = [err18];
}
else {
vErrors.push(err18);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("effect_triggered" !== data.delta_type){
const err19 = {};
if(vErrors === null){
vErrors = [err19];
}
else {
vErrors.push(err19);
}
errors++;
}
}
}
}
var _valid6 = _errs39 === errors;
errors = _errs38;
if(vErrors !== null){
if(_errs38){
vErrors.length = _errs38;
}
else {
vErrors = null;
}
}
if(_valid6){
const _errs41 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate86(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate86.errors : vErrors.concat(validate86.errors);
errors = vErrors.length;
}
}
}
var _valid6 = _errs41 === errors;
valid19 = _valid6;
if(valid19){
var props6 = {};
props6.payload = true;
props6.delta_type = true;
}
}
if(!valid19){
const err20 = {instancePath,schemaPath:"#/allOf/6/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err20];
}
else {
vErrors.push(err20);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs37 === errors;
if(valid0){
if(props0 !== true && props6 !== undefined){
if(props6 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props6);
}
}
const _errs43 = errors;
const _errs44 = errors;
let valid22 = true;
const _errs45 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing7;
if((data.delta_type === undefined) && (missing7 = "delta_type")){
const err21 = {};
if(vErrors === null){
vErrors = [err21];
}
else {
vErrors.push(err21);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("voice_updated" !== data.delta_type){
const err22 = {};
if(vErrors === null){
vErrors = [err22];
}
else {
vErrors.push(err22);
}
errors++;
}
}
}
}
var _valid7 = _errs45 === errors;
errors = _errs44;
if(vErrors !== null){
if(_errs44){
vErrors.length = _errs44;
}
else {
vErrors = null;
}
}
if(_valid7){
const _errs47 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate91(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate91.errors : vErrors.concat(validate91.errors);
errors = vErrors.length;
}
}
}
var _valid7 = _errs47 === errors;
valid22 = _valid7;
if(valid22){
var props7 = {};
props7.payload = true;
props7.delta_type = true;
}
}
if(!valid22){
const err23 = {instancePath,schemaPath:"#/allOf/7/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err23];
}
else {
vErrors.push(err23);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs43 === errors;
if(valid0){
if(props0 !== true && props7 !== undefined){
if(props7 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props7);
}
}
const _errs49 = errors;
const _errs50 = errors;
let valid25 = true;
const _errs51 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing8;
if((data.delta_type === undefined) && (missing8 = "delta_type")){
const err24 = {};
if(vErrors === null){
vErrors = [err24];
}
else {
vErrors.push(err24);
}
errors++;
}
else {
if(data.delta_type !== undefined){
if("connector_status_updated" !== data.delta_type){
const err25 = {};
if(vErrors === null){
vErrors = [err25];
}
else {
vErrors.push(err25);
}
errors++;
}
}
}
}
var _valid8 = _errs51 === errors;
errors = _errs50;
if(vErrors !== null){
if(_errs50){
vErrors.length = _errs50;
}
else {
vErrors = null;
}
}
if(_valid8){
const _errs53 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.payload !== undefined){
if(!(validate96(data.payload, {instancePath:instancePath+"/payload",parentData:data,parentDataProperty:"payload",rootData,dynamicAnchors}))){
vErrors = vErrors === null ? validate96.errors : vErrors.concat(validate96.errors);
errors = vErrors.length;
}
}
}
var _valid8 = _errs53 === errors;
valid25 = _valid8;
if(valid25){
var props8 = {};
props8.payload = true;
props8.delta_type = true;
}
}
if(!valid25){
const err26 = {instancePath,schemaPath:"#/allOf/8/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err26];
}
else {
vErrors.push(err26);
}
errors++;
validate54.errors = vErrors;
return false;
}
var valid0 = _errs49 === errors;
if(valid0){
if(props0 !== true && props8 !== undefined){
if(props8 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props8);
}
}
}
}
}
}
}
}
}
}
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing9;
if(((((((((data.schema_version === undefined) && (missing9 = "schema_version")) || ((data.message_type === undefined) && (missing9 = "message_type"))) || ((data.stream_id === undefined) && (missing9 = "stream_id"))) || ((data.sequence_number === undefined) && (missing9 = "sequence_number"))) || ((data.emitted_at === undefined) && (missing9 = "emitted_at"))) || ((data.server_monotonic_ms === undefined) && (missing9 = "server_monotonic_ms"))) || ((data.delta_type === undefined) && (missing9 = "delta_type"))) || ((data.payload === undefined) && (missing9 = "payload"))){
validate54.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing9},message:"must have required property '"+missing9+"'"}];
return false;
}
else {
const _errs55 = errors;
for(const key0 in data){
if(!((((((((key0 === "schema_version") || (key0 === "message_type")) || (key0 === "stream_id")) || (key0 === "sequence_number")) || (key0 === "emitted_at")) || (key0 === "server_monotonic_ms")) || (key0 === "delta_type")) || (key0 === "payload"))){
validate54.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs55 === errors){
if(data.schema_version !== undefined){
const _errs56 = errors;
if(1 !== data.schema_version){
validate54.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];
return false;
}
var valid28 = _errs56 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.message_type !== undefined){
const _errs57 = errors;
if("delta" !== data.message_type){
validate54.errors = [{instancePath:instancePath+"/message_type",schemaPath:"#/properties/message_type/const",keyword:"const",params:{allowedValue: "delta"},message:"must be equal to constant"}];
return false;
}
var valid28 = _errs57 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.stream_id !== undefined){
let data20 = data.stream_id;
const _errs58 = errors;
const _errs59 = errors;
if(errors === _errs59){
if(typeof data20 === "string"){
if(func2(data20) > 256){
validate54.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data20) < 1){
validate54.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate54.errors = [{instancePath:instancePath+"/stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid28 = _errs58 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.sequence_number !== undefined){
let data21 = data.sequence_number;
const _errs61 = errors;
if(!(((typeof data21 == "number") && (!(data21 % 1) && !isNaN(data21))) && (isFinite(data21)))){
validate54.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs61){
if((typeof data21 == "number") && (isFinite(data21))){
if(data21 > 9007199254740991 || isNaN(data21)){
validate54.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data21 < 1 || isNaN(data21)){
validate54.errors = [{instancePath:instancePath+"/sequence_number",schemaPath:"#/properties/sequence_number/minimum",keyword:"minimum",params:{comparison: ">=", limit: 1},message:"must be >= 1"}];
return false;
}
}
}
}
var valid28 = _errs61 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.emitted_at !== undefined){
let data22 = data.emitted_at;
const _errs63 = errors;
const _errs64 = errors;
if(errors === _errs64){
if(errors === _errs64){
if(typeof data22 === "string"){
if(!pattern4.test(data22)){
validate54.errors = [{instancePath:instancePath+"/emitted_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/pattern",keyword:"pattern",params:{pattern: "Z$"},message:"must match pattern \""+"Z$"+"\""}];
return false;
}
else {
if(!(formats0.validate(data22))){
validate54.errors = [{instancePath:instancePath+"/emitted_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/format",keyword:"format",params:{format: "date-time"},message:"must match format \""+"date-time"+"\""}];
return false;
}
}
}
else {
validate54.errors = [{instancePath:instancePath+"/emitted_at",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/utc_timestamp/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
}
var valid28 = _errs63 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.server_monotonic_ms !== undefined){
let data23 = data.server_monotonic_ms;
const _errs66 = errors;
const _errs67 = errors;
if(!(((typeof data23 == "number") && (!(data23 % 1) && !isNaN(data23))) && (isFinite(data23)))){
validate54.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs67){
if((typeof data23 == "number") && (isFinite(data23))){
if(data23 > 9007199254740991 || isNaN(data23)){
validate54.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data23 < 0 || isNaN(data23)){
validate54.errors = [{instancePath:instancePath+"/server_monotonic_ms",schemaPath:"urn:live-quiz-studio:contracts:shared:game-view:v1#/$defs/monotonic_ms/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid28 = _errs66 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.delta_type !== undefined){
let data24 = data.delta_type;
const _errs69 = errors;
if(typeof data24 !== "string"){
validate54.errors = [{instancePath:instancePath+"/delta_type",schemaPath:"#/properties/delta_type/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((((((((data24 === "session_updated") || (data24 === "round_updated")) || (data24 === "round_timer_updated")) || (data24 === "answer_stats_updated")) || (data24 === "comment_added")) || (data24 === "leaderboard_updated")) || (data24 === "effect_triggered")) || (data24 === "voice_updated")) || (data24 === "connector_status_updated"))){
validate54.errors = [{instancePath:instancePath+"/delta_type",schemaPath:"#/properties/delta_type/enum",keyword:"enum",params:{allowedValues: schema82.properties.delta_type.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid28 = _errs69 === errors;
}
else {
var valid28 = true;
}
if(valid28){
if(data.payload !== undefined){
let data25 = data.payload;
const _errs71 = errors;
if(!(data25 && typeof data25 == "object" && !Array.isArray(data25))){
validate54.errors = [{instancePath:instancePath+"/payload",schemaPath:"#/properties/payload/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
var valid28 = _errs71 === errors;
}
else {
var valid28 = true;
}
}
}
}
}
}
}
}
}
}
}
else {
validate54.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate54.errors = vErrors;
return errors === 0;
}
validate54.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};

export const validateStateSyncClientMessage = validate100;
const schema124 = {"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"urn:live-quiz-studio:contracts:state-sync-client-message:v1","title":"StateSyncClientMessage","description":"Message từ Overlay/Control UI lên WebSocket state stream. Không chứa command game; command đi qua GameCommand.","type":"object","additionalProperties":false,"required":["schema_version","message_type"],"properties":{"schema_version":{"const":1},"message_type":{"type":"string","enum":["hello","resync_request"]},"last_stream_id":{"description":"hello: stream_id client đang giữ (nếu có).","$ref":"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id"},"last_applied_sequence_number":{"description":"Sequence cuối cùng client đã apply. Server replay delta nếu còn trong buffer, ngược lại gửi snapshot.","type":"integer","minimum":0,"maximum":9007199254740991},"resync_reason":{"type":"string","enum":["sequence_gap","stream_changed","apply_failed"]}},"allOf":[{"if":{"properties":{"message_type":{"const":"hello"}},"required":["message_type"]},"then":{"properties":{"resync_reason":false},"dependentRequired":{"last_stream_id":["last_applied_sequence_number"],"last_applied_sequence_number":["last_stream_id"]}}},{"if":{"properties":{"message_type":{"const":"resync_request"}},"required":["message_type"]},"then":{"required":["last_stream_id","last_applied_sequence_number","resync_reason"],"properties":{"last_stream_id":true,"last_applied_sequence_number":true,"resync_reason":true}}}]};

function validate100(data, {instancePath="", parentData, parentDataProperty, rootData=data, dynamicAnchors={}}={}){
/*# sourceURL="urn:live-quiz-studio:contracts:state-sync-client-message:v1" */;
let vErrors = null;
let errors = 0;
const evaluated0 = validate100.evaluated;
if(evaluated0.dynamicProps){
evaluated0.props = undefined;
}
if(evaluated0.dynamicItems){
evaluated0.items = undefined;
}
const _errs1 = errors;
const _errs2 = errors;
let valid1 = true;
const _errs3 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing0;
if((data.message_type === undefined) && (missing0 = "message_type")){
const err0 = {};
if(vErrors === null){
vErrors = [err0];
}
else {
vErrors.push(err0);
}
errors++;
}
else {
if(data.message_type !== undefined){
if("hello" !== data.message_type){
const err1 = {};
if(vErrors === null){
vErrors = [err1];
}
else {
vErrors.push(err1);
}
errors++;
}
}
}
}
var _valid0 = _errs3 === errors;
errors = _errs2;
if(vErrors !== null){
if(_errs2){
vErrors.length = _errs2;
}
else {
vErrors = null;
}
}
if(_valid0){
const _errs5 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
if(data.resync_reason !== undefined){
var valid3 = false;
validate100.errors = [{instancePath:instancePath+"/resync_reason",schemaPath:"#/allOf/0/then/properties/resync_reason/false schema",keyword:"false schema",params:{},message:"boolean schema is false"}];
return false;
}
else {
var valid3 = true;
}
if(valid3){
let missing1;
if(data.last_stream_id !== undefined && ((data.last_applied_sequence_number === undefined) && (missing1 = "last_applied_sequence_number"))){
validate100.errors = [{instancePath,schemaPath:"#/allOf/0/then/dependentRequired",keyword:"dependentRequired",params:{property: "last_stream_id",
    missingProperty: missing1,
    depsCount: 1,
    deps: "last_applied_sequence_number"},message:"must have property last_applied_sequence_number when property last_stream_id is present"}];
return false;
}
else {
if(data.last_applied_sequence_number !== undefined && ((data.last_stream_id === undefined) && (missing1 = "last_stream_id"))){
validate100.errors = [{instancePath,schemaPath:"#/allOf/0/then/dependentRequired",keyword:"dependentRequired",params:{property: "last_applied_sequence_number",
    missingProperty: missing1,
    depsCount: 1,
    deps: "last_stream_id"},message:"must have property last_stream_id when property last_applied_sequence_number is present"}];
return false;
}
}
}
}
var _valid0 = _errs5 === errors;
valid1 = _valid0;
if(valid1){
var props0 = {};
props0.resync_reason = true;
props0.message_type = true;
}
}
if(!valid1){
const err2 = {instancePath,schemaPath:"#/allOf/0/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err2];
}
else {
vErrors.push(err2);
}
errors++;
validate100.errors = vErrors;
return false;
}
var valid0 = _errs1 === errors;
if(valid0){
const _errs6 = errors;
const _errs7 = errors;
let valid4 = true;
const _errs8 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing2;
if((data.message_type === undefined) && (missing2 = "message_type")){
const err3 = {};
if(vErrors === null){
vErrors = [err3];
}
else {
vErrors.push(err3);
}
errors++;
}
else {
if(data.message_type !== undefined){
if("resync_request" !== data.message_type){
const err4 = {};
if(vErrors === null){
vErrors = [err4];
}
else {
vErrors.push(err4);
}
errors++;
}
}
}
}
var _valid1 = _errs8 === errors;
errors = _errs7;
if(vErrors !== null){
if(_errs7){
vErrors.length = _errs7;
}
else {
vErrors = null;
}
}
if(_valid1){
const _errs10 = errors;
if(data && typeof data == "object" && !Array.isArray(data)){
let missing3;
if((((data.last_stream_id === undefined) && (missing3 = "last_stream_id")) || ((data.last_applied_sequence_number === undefined) && (missing3 = "last_applied_sequence_number"))) || ((data.resync_reason === undefined) && (missing3 = "resync_reason"))){
validate100.errors = [{instancePath,schemaPath:"#/allOf/1/then/required",keyword:"required",params:{missingProperty: missing3},message:"must have required property '"+missing3+"'"}];
return false;
}
}
var _valid1 = _errs10 === errors;
valid4 = _valid1;
if(valid4){
var props1 = {};
props1.last_stream_id = true;
props1.last_applied_sequence_number = true;
props1.resync_reason = true;
props1.message_type = true;
}
}
if(!valid4){
const err5 = {instancePath,schemaPath:"#/allOf/1/if",keyword:"if",params:{failingKeyword: "then"},message:"must match \"then\" schema"};
if(vErrors === null){
vErrors = [err5];
}
else {
vErrors.push(err5);
}
errors++;
validate100.errors = vErrors;
return false;
}
var valid0 = _errs6 === errors;
if(valid0){
if(props0 !== true && props1 !== undefined){
if(props1 === true){
props0 = true;
}
else {
props0 = props0 || {};
Object.assign(props0, props1);
}
}
}
}
if(errors === 0){
if(data && typeof data == "object" && !Array.isArray(data)){
let missing4;
if(((data.schema_version === undefined) && (missing4 = "schema_version")) || ((data.message_type === undefined) && (missing4 = "message_type"))){
validate100.errors = [{instancePath,schemaPath:"#/required",keyword:"required",params:{missingProperty: missing4},message:"must have required property '"+missing4+"'"}];
return false;
}
else {
const _errs11 = errors;
for(const key0 in data){
if(!(((((key0 === "schema_version") || (key0 === "message_type")) || (key0 === "last_stream_id")) || (key0 === "last_applied_sequence_number")) || (key0 === "resync_reason"))){
validate100.errors = [{instancePath,schemaPath:"#/additionalProperties",keyword:"additionalProperties",params:{additionalProperty: key0},message:"must NOT have additional properties"}];
return false;
break;
}
}
if(_errs11 === errors){
if(data.schema_version !== undefined){
const _errs12 = errors;
if(1 !== data.schema_version){
validate100.errors = [{instancePath:instancePath+"/schema_version",schemaPath:"#/properties/schema_version/const",keyword:"const",params:{allowedValue: 1},message:"must be equal to constant"}];
return false;
}
var valid6 = _errs12 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.message_type !== undefined){
let data4 = data.message_type;
const _errs13 = errors;
if(typeof data4 !== "string"){
validate100.errors = [{instancePath:instancePath+"/message_type",schemaPath:"#/properties/message_type/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!((data4 === "hello") || (data4 === "resync_request"))){
validate100.errors = [{instancePath:instancePath+"/message_type",schemaPath:"#/properties/message_type/enum",keyword:"enum",params:{allowedValues: schema124.properties.message_type.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid6 = _errs13 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.last_stream_id !== undefined){
let data5 = data.last_stream_id;
const _errs15 = errors;
const _errs16 = errors;
if(errors === _errs16){
if(typeof data5 === "string"){
if(func2(data5) > 256){
validate100.errors = [{instancePath:instancePath+"/last_stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/maxLength",keyword:"maxLength",params:{limit: 256},message:"must NOT have more than 256 characters"}];
return false;
}
else {
if(func2(data5) < 1){
validate100.errors = [{instancePath:instancePath+"/last_stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/minLength",keyword:"minLength",params:{limit: 1},message:"must NOT have fewer than 1 characters"}];
return false;
}
}
}
else {
validate100.errors = [{instancePath:instancePath+"/last_stream_id",schemaPath:"urn:live-quiz-studio:contracts:shared:game-vocabulary:v1#/$defs/opaque_id/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
}
var valid6 = _errs15 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.last_applied_sequence_number !== undefined){
let data6 = data.last_applied_sequence_number;
const _errs18 = errors;
if(!(((typeof data6 == "number") && (!(data6 % 1) && !isNaN(data6))) && (isFinite(data6)))){
validate100.errors = [{instancePath:instancePath+"/last_applied_sequence_number",schemaPath:"#/properties/last_applied_sequence_number/type",keyword:"type",params:{type: "integer"},message:"must be integer"}];
return false;
}
if(errors === _errs18){
if((typeof data6 == "number") && (isFinite(data6))){
if(data6 > 9007199254740991 || isNaN(data6)){
validate100.errors = [{instancePath:instancePath+"/last_applied_sequence_number",schemaPath:"#/properties/last_applied_sequence_number/maximum",keyword:"maximum",params:{comparison: "<=", limit: 9007199254740991},message:"must be <= 9007199254740991"}];
return false;
}
else {
if(data6 < 0 || isNaN(data6)){
validate100.errors = [{instancePath:instancePath+"/last_applied_sequence_number",schemaPath:"#/properties/last_applied_sequence_number/minimum",keyword:"minimum",params:{comparison: ">=", limit: 0},message:"must be >= 0"}];
return false;
}
}
}
}
var valid6 = _errs18 === errors;
}
else {
var valid6 = true;
}
if(valid6){
if(data.resync_reason !== undefined){
let data7 = data.resync_reason;
const _errs20 = errors;
if(typeof data7 !== "string"){
validate100.errors = [{instancePath:instancePath+"/resync_reason",schemaPath:"#/properties/resync_reason/type",keyword:"type",params:{type: "string"},message:"must be string"}];
return false;
}
if(!(((data7 === "sequence_gap") || (data7 === "stream_changed")) || (data7 === "apply_failed"))){
validate100.errors = [{instancePath:instancePath+"/resync_reason",schemaPath:"#/properties/resync_reason/enum",keyword:"enum",params:{allowedValues: schema124.properties.resync_reason.enum},message:"must be equal to one of the allowed values"}];
return false;
}
var valid6 = _errs20 === errors;
}
else {
var valid6 = true;
}
}
}
}
}
}
}
}
else {
validate100.errors = [{instancePath,schemaPath:"#/type",keyword:"type",params:{type: "object"},message:"must be object"}];
return false;
}
}
validate100.errors = vErrors;
return errors === 0;
}
validate100.evaluated = {"props":true,"dynamicProps":false,"dynamicItems":false};
