<?php

declare(strict_types=1);

namespace Parity\Tests;

use AratKruglik\WayForPay\Http\Controllers\WebhookController;
use AratKruglik\WayForPay\WayForPayServiceProvider;
use Orchestra\Testbench\TestCase as Orchestra;

class TestCase extends Orchestra
{
    public const BASE_CONFIG = [
        'merchant_account' => 'test_merch_n1',
        'merchant_domain' => 'www.market.ua',
        'secret_key' => 'flk3409refn54t54t*FNJRET',
        'timeout' => 30,
        'default_hold_timeout' => null,
        'debug' => false,
    ];

    protected function getPackageProviders($app): array
    {
        return [WayForPayServiceProvider::class];
    }

    protected function defineEnvironment($app): void
    {
        foreach (self::BASE_CONFIG as $key => $value) {
            $app['config']->set("wayforpay.{$key}", $value);
        }
    }

    protected function defineRoutes($router): void
    {
        // No route group: a package user registers the route outside the `web` group to avoid CSRF.
        $router->post('/wayforpay/webhook', WebhookController::class);
    }
}
