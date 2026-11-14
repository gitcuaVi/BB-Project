<?php

declare(strict_types=1);

namespace Tests\Feature\Catalog;

final class QuestionAuthoringTest extends CatalogTestCase
{
    /** @return list<string> */
    private function prompts(string $packId): array
    {
        $list = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/questions");
        $this->assertContract($list, 'catalog-question-list-response');
        $this->assertSame(range(1, count($list->json('entries'))), array_column($list->json('entries'), 'position'));

        return array_values(array_map(fn (array $entry): string => (string) $entry['question']['prompt'], $list->json('entries')));
    }

    public function test_saved_question_matches_the_package_question_contract(): void
    {
        $packId = $this->createGamePack();
        $response = $this->postQuestion($packId, self::exactWord());
        $response->assertCreated();
        $this->assertContract($response, 'catalog-question-response');
        $this->assertSame('LIGHTER', $response->json('entry.question.answer'));
        $this->assertNotEmpty($response->json('entry.question.question_id'));
    }

    public function test_positions_stay_contiguous_on_insert_move_and_delete(): void
    {
        $packId = $this->createGamePack();
        $this->postQuestion($packId, self::exactWord(['prompt' => 'A']))->assertCreated();
        $this->postQuestion($packId, self::exactWord(['prompt' => 'B']))->assertCreated();
        $this->postQuestion($packId, self::exactWord(['prompt' => 'C']), 1)->assertCreated();
        $this->assertSame(['C', 'A', 'B'], $this->prompts($packId));

        $list = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/questions")->json('entries');
        $c = $list[0]['question']['question_id'];
        $this->withToken($this->editorToken)->putJson("/v1/catalog/questions/{$c}", ['schema_version' => 1, 'position' => 3, 'question' => self::exactWord(['prompt' => 'C'])])->assertOk();
        $this->assertSame(['A', 'B', 'C'], $this->prompts($packId));

        $a = $list[1]['question']['question_id'];
        $this->withToken($this->editorToken)->deleteJson("/v1/catalog/questions/{$a}")->assertNoContent();
        $this->assertSame(['B', 'C'], $this->prompts($packId));
    }

    public function test_exact_word_answer_must_be_non_empty_and_trimmed(): void
    {
        $packId = $this->createGamePack();
        $this->assertCloudError($this->postQuestion($packId, self::exactWord(['answer' => ''])), 400, 'invalid_request');
        $this->assertCloudError($this->postQuestion($packId, self::exactWord(['answer' => ' LIGHTER'])), 400, 'invalid_request');
    }

    public function test_display_pattern_must_match_the_answer(): void
    {
        $packId = $this->createGamePack();
        foreach ([
            'L_G___' => 'one cell per answer character',
            'L_X____' => 'reveals a character',
            'LIGHTER' => 'hide at least one character',
        ] as $pattern => $reason) {
            $response = $this->postQuestion($packId, self::exactWord(['display_pattern' => $pattern]));
            $this->assertCloudError($response, 422, 'question_invalid');
            $this->assertStringContainsString($reason, (string) $response->json('error.message'));
        }
        $this->postQuestion($packId, self::exactWord(['display_pattern' => 'l_g____']))->assertCreated();
        $phrase = self::exactWord(['answer' => 'ICE CREAM', 'display_pattern' => 'I__ C____']);
        $this->postQuestion($packId, $phrase)->assertCreated();
        $this->assertCloudError($this->postQuestion($packId, [...$phrase, 'display_pattern' => 'I___C____']), 422, 'question_invalid');
    }

    public function test_vietnamese_display_pattern_counts_graphemes(): void
    {
        $packId = $this->createGamePack();
        $decomposed = "ba\u{0323}\u{0302}t lu\u{031B}\u{0309}a";
        $this->postQuestion($packId, self::exactWord(['answer' => 'BẬT LỬA', 'display_pattern' => "B__ {$decomposed}"]))->assertStatus(422);
        $this->postQuestion($packId, self::exactWord(['answer' => 'BẬT LỬA', 'display_pattern' => 'B_T L__']))->assertCreated();
    }

    public function test_multiple_choice_answer_must_be_an_existing_choice(): void
    {
        $packId = $this->createGamePack();
        $choice = ['question_type' => 'multiple_choice', 'prompt' => 'Cái ghế?', 'answer' => 'C', 'choices' => [['choice_key' => 'A', 'label' => 'TABLE'], ['choice_key' => 'B', 'label' => 'CHAIR']], 'duration_ms' => 8000, 'base_score' => 80, 'difficulty' => 'easy', 'is_enabled' => true];
        $this->assertCloudError($this->postQuestion($packId, $choice), 422, 'question_invalid');
        $duplicateKeys = [...$choice, 'answer' => 'A', 'choices' => [['choice_key' => 'A', 'label' => 'X'], ['choice_key' => 'A', 'label' => 'Y']]];
        $this->assertCloudError($this->postQuestion($packId, $duplicateKeys), 422, 'question_invalid');
        $this->assertCloudError($this->postQuestion($packId, [...$choice, 'answer' => 'B', 'display_pattern' => 'B']), 422, 'question_invalid');
        $this->postQuestion($packId, [...$choice, 'answer' => 'B'])->assertCreated();
    }

    public function test_image_word_must_reference_an_asset_of_the_same_game_pack(): void
    {
        $packId = $this->createGamePack();
        $otherPack = $this->createGamePack();
        $foreignAsset = $this->uploadPng($otherPack);
        $image = self::exactWord(['question_type' => 'image_word', 'answer' => 'CAT', 'display_pattern' => 'C__', 'image_asset_id' => $foreignAsset]);
        $this->assertCloudError($this->postQuestion($packId, $image), 422, 'question_invalid');

        $this->postQuestion($packId, [...$image, 'image_asset_id' => $this->uploadPng($packId)])->assertCreated();
    }
}
