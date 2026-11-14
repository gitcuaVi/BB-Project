//! Table tests: bảng ví dụ chấm đáp án của kế hoạch tổng mục 8.1 và các trường hợp biên,
//! chạy qua public API (`Normalizer::for_question` + `normalize_answer_key`).

use live_quiz_domain::{
    AnswerKey, AnswerNormalizer, ChoiceKey, Normalizer, NumberLocale, QuestionType,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn is_match(
    question_type: QuestionType,
    locale: NumberLocale,
    key: &AnswerKey,
    comment: &str,
) -> Result<bool, Box<dyn std::error::Error>> {
    let normalizer = Normalizer::for_question(question_type, locale);
    let expected = normalizer.normalize_answer_key(question_type, key)?;
    Ok(normalizer
        .normalize(comment)
        .is_ok_and(|normalized| normalized == expected))
}

fn check_table(
    question_type: QuestionType,
    locale: NumberLocale,
    key: &AnswerKey,
    table: &[(&str, bool, &str)],
) -> TestResult {
    for (comment, expected, reason) in table {
        assert_eq!(
            is_match(question_type, locale, key, comment)?,
            *expected,
            "{question_type:?} {key:?} vs {comment:?}: {reason}"
        );
    }
    Ok(())
}

#[test]
fn exact_word_plan_table_for_lighter() -> TestResult {
    let key = AnswerKey::Text("LIGHTER".to_owned());
    check_table(
        QuestionType::ExactWord,
        NumberLocale::Plain,
        &key,
        &[
            ("lighter", true, "không phân biệt hoa/thường"),
            (" LIGHTER ", true, "bỏ khoảng trắng hai đầu"),
            ("\tLighter\n", true, "tab/xuống dòng hai đầu"),
            ("a lighter", false, "có từ thừa"),
            ("lightr", false, "thiếu ký tự"),
            ("light er", false, "có khoảng trắng ở giữa"),
            ("bật lửa", false, "không khớp đáp án"),
            ("đáp án lighter", false, "có nội dung thừa"),
            ("lighter.", false, "dấu câu không bị bỏ"),
            ("lighter 🔥", false, "emoji không bị bỏ"),
            ("", false, "chuỗi rỗng"),
            ("   ", false, "chỉ có khoảng trắng"),
            ("LIGHTERS", false, "thừa ký tự"),
        ],
    )
}

#[test]
fn exact_word_vietnamese_and_unicode_table() -> TestResult {
    let key = AnswerKey::Text("BẬT LỬA".to_owned());
    check_table(
        QuestionType::ExactWord,
        NumberLocale::Plain,
        &key,
        &[
            ("bật lửa", true, "chữ thường dựng sẵn"),
            (
                "ba\u{0323}\u{0302}t lu\u{031B}\u{0309}a",
                true,
                "dấu tổ hợp (NFD)",
            ),
            ("BẬT LỬA", true, "đúng nguyên văn"),
            ("bat lua", false, "mất dấu"),
            ("bật lữa", false, "sai dấu"),
            ("bật\u{00A0}lửa", false, "NBSP ở giữa khác dấu cách"),
            ("bật  lửa", false, "hai dấu cách"),
        ],
    )
}

#[test]
fn image_word_follows_exact_word_rules() -> TestResult {
    let key = AnswerKey::Text("CAT".to_owned());
    check_table(
        QuestionType::ImageWord,
        NumberLocale::Plain,
        &key,
        &[
            ("cat", true, "hoa/thường"),
            (" Cat ", true, "trim"),
            ("cats", false, "thừa ký tự"),
            ("c a t", false, "khoảng trắng giữa"),
        ],
    )
}

#[test]
fn multiple_choice_table() -> TestResult {
    let key = AnswerKey::Choice(ChoiceKey::B);
    check_table(
        QuestionType::MultipleChoice,
        NumberLocale::Plain,
        &key,
        &[
            ("b", true, "chữ thường"),
            (" B ", true, "trim"),
            ("A", false, "sai lựa chọn"),
            ("B.", false, "có dấu câu"),
            ("đáp án B", false, "có chữ thừa"),
            ("Ｂ", false, "chữ full-width"),
            ("BB", false, "lặp chữ"),
        ],
    )
}

#[test]
fn exact_number_table_per_locale() -> TestResult {
    let key = AnswerKey::Number("1234.5".to_owned());
    check_table(
        QuestionType::ExactNumber,
        NumberLocale::Plain,
        &key,
        &[
            ("1234.5", true, "nguyên văn"),
            ("01234.50", true, "số 0 thừa"),
            ("1,234.5", false, "plain không cho phân cách hàng nghìn"),
            ("1234,5", false, "plain dùng dấu chấm thập phân"),
            ("1234", false, "khác giá trị"),
        ],
    )?;
    check_table(
        QuestionType::ExactNumber,
        NumberLocale::English,
        &key,
        &[
            ("1,234.5", true, "phân cách hàng nghìn"),
            ("1234.50", true, "không phân cách"),
            ("12,34.5", false, "nhóm sai"),
        ],
    )?;
    check_table(
        QuestionType::ExactNumber,
        NumberLocale::Vietnamese,
        &key,
        &[
            ("1.234,5", true, "định dạng Việt Nam"),
            ("1234,5", true, "không phân cách"),
            ("1234.5", false, "dấu chấm là phân cách hàng nghìn"),
        ],
    )
}
