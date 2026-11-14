//! Property tests: normalizer không panic với mọi Unicode input (kể cả emoji, ký tự tổ hợp,
//! control character), luôn deterministic và idempotent. Input sinh bằng seed cố định.

mod support;

use live_quiz_domain::normalization::{
    ExactNumberNormalizer, ExactWordNormalizer, MAX_NORMALIZATION_INPUT_BYTES,
};
use live_quiz_domain::{
    AnswerNormalizer, NormalizationRejection, Normalizer, NumberLocale, QuestionType,
};
use support::{for_each_case, tricky_text};

const CASES: u64 = 5_000;
const QUESTION_TYPES: [QuestionType; 4] = [
    QuestionType::ExactWord,
    QuestionType::MultipleChoice,
    QuestionType::ExactNumber,
    QuestionType::ImageWord,
];
const LOCALES: [NumberLocale; 3] = [
    NumberLocale::Plain,
    NumberLocale::English,
    NumberLocale::Vietnamese,
];
const PADDING: &[&str] = &["", " ", "\t", "\u{00A0}", "\u{3000}", " \n "];

#[test]
fn never_panics_and_is_deterministic() {
    for_each_case(CASES, |seed, rng| {
        let input = tricky_text(rng);
        for question_type in QUESTION_TYPES {
            for locale in LOCALES {
                let normalizer = Normalizer::for_question(question_type, locale);
                assert_eq!(
                    normalizer.normalize(&input),
                    normalizer.normalize(&input),
                    "seed {seed}, input {input:?}"
                );
            }
        }
    });
}

#[test]
fn exact_word_output_is_trimmed_non_empty_and_idempotent() {
    for_each_case(CASES, |seed, rng| {
        let input = tricky_text(rng);
        if let Ok(normalized) = ExactWordNormalizer.normalize(&input) {
            let text = normalized.as_str();
            assert!(!text.is_empty(), "seed {seed}, input {input:?}");
            assert_eq!(text.trim(), text, "seed {seed}, input {input:?}");
            assert_eq!(
                ExactWordNormalizer.normalize(text),
                Ok(normalized.clone()),
                "seed {seed}, input {input:?}"
            );
        }
    });
}

#[test]
fn exact_word_ignores_only_surrounding_whitespace() {
    for_each_case(CASES, |seed, rng| {
        let input = tricky_text(rng);
        let padding = rng.pick(PADDING);
        let padded = format!("{padding}{input}{padding}");
        assert_eq!(
            ExactWordNormalizer.normalize(&padded),
            ExactWordNormalizer.normalize(&input),
            "seed {seed}, input {input:?}"
        );
    });
}

#[test]
fn exact_number_output_is_canonical() {
    for_each_case(CASES, |seed, rng| {
        let input = tricky_text(rng);
        let locale = LOCALES[rng.below(LOCALES.len())];
        if let Ok(normalized) = ExactNumberNormalizer::new(locale).normalize(&input) {
            assert_eq!(
                ExactNumberNormalizer::normalize_canonical(normalized.as_str()),
                Ok(normalized.clone()),
                "seed {seed}, input {input:?}, locale {locale:?}"
            );
        }
    });
}

#[test]
fn integers_match_regardless_of_leading_zeros() {
    for_each_case(CASES, |seed, rng| {
        let value = rng.next_u64() % 1_000_000_000_000;
        let padded = format!("{}{value}", "0".repeat(rng.below(5)));
        let normalizer = ExactNumberNormalizer::new(NumberLocale::Plain);
        assert_eq!(
            normalizer.normalize(&padded),
            normalizer.normalize(&value.to_string()),
            "seed {seed}"
        );
    });
}

#[test]
fn input_limit_applies_to_every_normalizer_at_the_byte_boundary() {
    let at_limit = "8".repeat(MAX_NORMALIZATION_INPUT_BYTES);
    let over_limit = "8".repeat(MAX_NORMALIZATION_INPUT_BYTES + 1);
    for question_type in QUESTION_TYPES {
        let normalizer = Normalizer::for_question(question_type, NumberLocale::Plain);
        assert_ne!(
            normalizer.normalize(&at_limit),
            Err(NormalizationRejection::InputTooLong)
        );
        assert_eq!(
            normalizer.normalize(&over_limit),
            Err(NormalizationRejection::InputTooLong)
        );
    }
}
