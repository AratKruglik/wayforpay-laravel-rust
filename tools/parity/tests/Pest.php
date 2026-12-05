<?php

declare(strict_types=1);

use Parity\Tests\TestCase;

uses(TestCase::class)->in(__DIR__);

const FIXTURES_DIR = __DIR__ . '/../../../tests/fixtures';

// Scenario directories are rebuilt on every full run so renamed scenarios leave no stale files.
foreach (['requests', 'forms', 'webhook', 'webhook_errors'] as $dir) {
    $path = FIXTURES_DIR . '/' . $dir;
    if (!is_dir($path)) {
        mkdir($path, 0777, true);
    }
    foreach (glob($path . '/*.json') as $file) {
        unlink($file);
    }
}

function writeFixture(string $relativePath, mixed $data): void
{
    $json = json_encode(
        $data,
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR,
        // Room for the fixture's own levels around the deepest payload `json_decode` accepts.
        1024
    );
    file_put_contents(FIXTURES_DIR . '/' . $relativePath, $json . "\n");
}
