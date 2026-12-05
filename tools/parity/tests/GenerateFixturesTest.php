<?php

declare(strict_types=1);

use AratKruglik\WayForPay\Domain\AccountTransfer;
use AratKruglik\WayForPay\Domain\Card;
use AratKruglik\WayForPay\Domain\CardToken;
use AratKruglik\WayForPay\Domain\Client;
use AratKruglik\WayForPay\Domain\CompensationAccount;
use AratKruglik\WayForPay\Domain\CompensationCard;
use AratKruglik\WayForPay\Domain\CurrencyRates;
use AratKruglik\WayForPay\Domain\Merchant;
use AratKruglik\WayForPay\Domain\Partner;
use AratKruglik\WayForPay\Domain\Product;
use AratKruglik\WayForPay\Domain\Transaction;
use AratKruglik\WayForPay\Events\WayForPayCallbackReceived;
use AratKruglik\WayForPay\Exceptions\SignatureMismatchException;
use AratKruglik\WayForPay\Exceptions\WayForPayException;
use AratKruglik\WayForPay\Services\Concerns\HandlesApiResponse;
use AratKruglik\WayForPay\Services\MmsService;
use AratKruglik\WayForPay\Services\SignatureGenerator;
use AratKruglik\WayForPay\Services\WayForPayService;
use Illuminate\Support\Facades\Config;
use Illuminate\Support\Facades\Event;
use Illuminate\Support\Facades\Http;
use Parity\Tests\TestCase;

const SECRET_KEY = 'flk3409refn54t54t*FNJRET';
const MMS_METHODS = ['addPartner', 'partnerInfo', 'updatePartner', 'addMerchant', 'merchantInfo', 'merchantBalance'];
const VALID_IBAN = 'UA213223130000026007233566001';

final class ParseResponseHarness
{
    use HandlesApiResponse;

    public function run(string $errorPrefix = 'API', ?string $returnKey = null): array|string
    {
        return $this->parseResponse(Http::asJson()->post('https://api.wayforpay.com/api', []), $errorPrefix, $returnKey);
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------------------------

function minimalTransaction(array $overrides = []): array
{
    return array_merge([
        'orderReference' => 'ORD-1001',
        'amount' => 100.0,
        'currency' => 'UAH',
        'orderDate' => 1700000000,
        'products' => [['name' => 'Test product', 'price' => 100.0, 'count' => 1]],
    ], $overrides);
}

function fullClient(): array
{
    return [
        'nameFirst' => 'Тарас',
        'nameLast' => 'Шевченко',
        'email' => 'taras@example.com',
        'phone' => '+380501234567',
        'address' => 'вул. Хрещатик, 1',
        'city' => 'Київ',
        'country' => 'UA',
    ];
}

function fullTransaction(array $overrides = []): array
{
    return array_merge([
        'orderReference' => 'ORD-ПОВНИЙ-1',
        'amount' => 400.48,
        'currency' => 'UAH',
        'orderDate' => 1700000000,
        'client' => fullClient(),
        'paymentSystems' => 'card;googlePay;applePay',
        'defaultPaymentSystem' => 'card',
        'orderTimeout' => 3600,
        'orderLifetime' => 7200,
        'regularMode' => 'monthly',
        'regularOn' => '1',
        'dateNext' => '01.01.2027',
        'dateEnd' => '01.01.2028',
        'regularCount' => 12,
        'regularAmount' => 99.99,
        'products' => [
            ['name' => 'Футболка "Козак" <XL> & \'вишиванка\'', 'price' => 199.99, 'count' => 2],
            ['name' => 'Book/Книга 😀', 'price' => 0.5, 'count' => 1],
        ],
    ], $overrides);
}

function fullCard(): array
{
    return [
        'cardNumber' => '4111 1111 1111 1111',
        'expMonth' => '12',
        'expYear' => '29',
        'cvv' => '123',
        'holderName' => 'TARAS SHEVCHENKO',
    ];
}

function minimalCard(): array
{
    return ['cardNumber' => '4111111111111111', 'expMonth' => '01', 'expYear' => '30', 'cvv' => '999'];
}

function compensationCard(): array
{
    return ['cardNumber' => '5555 5555 5555 4444', 'expMonth' => '06', 'expYear' => '28', 'cvv' => '321', 'holderName' => 'PARTNER HOLDER'];
}

function compensationAccount(): array
{
    return ['iban' => VALID_IBAN, 'okpo' => '12345678', 'name' => 'ТОВ "Ромашка"', 'mfo' => '322313'];
}

function okResponse(array $extra = []): array
{
    return ['status' => 200, 'json' => array_merge(['reasonCode' => 1100, 'reason' => 'Ok'], $extra)];
}

function wfpTransactionResponse(string $orderReference, string $status = 'Approved', int $reasonCode = 1100, string $reason = 'Ok'): array
{
    return ['status' => 200, 'json' => [
        'merchantAccount' => 'test_merch_n1',
        'orderReference' => $orderReference,
        'merchantSignature' => 'b3a4f5d1e6c7b8a9f0e1d2c3b4a5f6e7',
        'amount' => 100,
        'currency' => 'UAH',
        'authCode' => '541963',
        'createdDate' => 1700000100,
        'processingDate' => 1700000105,
        'cardPan' => '41****1111',
        'cardType' => 'Visa',
        'issuerBankCountry' => 'Ukraine',
        'issuerBankName' => 'Privatbank',
        'recToken' => 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee',
        'transactionStatus' => $status,
        'reason' => $reason,
        'reasonCode' => $reasonCode,
        'fee' => 2.1,
        'paymentSystem' => 'card',
    ]];
}

function ratesResponse(string $body, int $status = 200): array
{
    return ['status' => $status, 'body' => $body];
}

// ---------------------------------------------------------------------------------------------
// Request scenarios: server-to-server JSON calls.
// ---------------------------------------------------------------------------------------------

function requestScenarios(): array
{
    $s = [];

    $s['create_invoice_minimal'] = ['call' => 'createInvoice', 'args' => ['transaction' => minimalTransaction()],
        'fake' => okResponse(['invoiceUrl' => 'https://secure.wayforpay.com/invoice/i1c2d3e4f5', 'qrCode' => 'https://secure.wayforpay.com/qr/i1c2d3e4f5'])];
    $s['create_invoice_full'] = ['call' => 'createInvoice', 'args' => [
        'transaction' => fullTransaction(),
        'returnUrl' => 'https://shop.example.com/return',
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ], 'fake' => okResponse(['invoiceUrl' => 'https://secure.wayforpay.com/invoice/i9f8e7d6c5', 'qrCode' => 'https://secure.wayforpay.com/qr/i9f8e7d6c5'])];
    $s['create_invoice_service_url_not_validated'] = ['call' => 'createInvoice', 'args' => [
        'transaction' => minimalTransaction(),
        'serviceUrl' => 'not a url',
    ], 'fake' => okResponse(['invoiceUrl' => 'https://secure.wayforpay.com/invoice/x'])];
    $s['create_invoice_error_hold_timeout_not_allowed'] = ['call' => 'createInvoice', 'args' => [
        'transaction' => minimalTransaction(['holdTimeout' => 3600]),
    ], 'fake' => okResponse()];
    $s['create_invoice_error_no_products'] = ['call' => 'createInvoice', 'args' => [
        'transaction' => minimalTransaction(['products' => []]),
    ], 'fake' => okResponse()];

    $s['remove_invoice_minimal'] = ['call' => 'removeInvoice', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['merchantAccount' => 'test_merch_n1', 'reasonCode' => 1100, 'reason' => 'Ok']]];

    $s['charge_minimal'] = ['call' => 'charge', 'args' => ['transaction' => minimalTransaction(), 'card' => minimalCard()],
        'fake' => wfpTransactionResponse('ORD-1001')];
    $s['charge_full'] = ['call' => 'charge', 'args' => [
        'transaction' => fullTransaction(),
        'card' => fullCard(),
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ], 'fake' => wfpTransactionResponse('ORD-ПОВНИЙ-1')];
    $s['charge_float_edge_amounts'] = ['call' => 'charge', 'args' => [
        'transaction' => minimalTransaction([
            'orderReference' => 'ORD-FLOAT',
            'amount' => 0.1 + 0.2,
            'products' => [
                ['name' => 'Big', 'price' => 1e15, 'count' => 1],
                ['name' => 'Odd', 'price' => 1234567.891, 'count' => 3],
                ['name' => 'Tiny', 'price' => 1e-7, 'count' => 1],
                ['name' => 'Whole', 'price' => 100.0, 'count' => 1],
            ],
        ]),
        'card' => minimalCard(),
    ], 'fake' => wfpTransactionResponse('ORD-FLOAT')];
    $s['charge_error_hold_timeout_not_allowed'] = ['call' => 'charge', 'args' => [
        'transaction' => minimalTransaction(['holdTimeout' => 3600]),
        'card' => minimalCard(),
    ], 'fake' => okResponse()];
    $s['charge_error_no_products'] = ['call' => 'charge', 'args' => [
        'transaction' => minimalTransaction(['products' => []]),
        'card' => minimalCard(),
    ], 'fake' => okResponse()];
    $s['charge_error_declined_with_reason'] = ['call' => 'charge', 'args' => [
        'transaction' => minimalTransaction(),
        'card' => minimalCard(),
    ], 'fake' => wfpTransactionResponse('ORD-1001', 'Declined', 1101, 'Declined To Card Issuer')];

    $s['hold_charge_minimal'] = ['call' => 'holdCharge', 'args' => ['transaction' => minimalTransaction(), 'card' => minimalCard()],
        'fake' => wfpTransactionResponse('ORD-1001', 'WaitingAuthComplete')];
    $s['hold_charge_full'] = ['call' => 'holdCharge', 'args' => [
        'transaction' => fullTransaction(['holdTimeout' => 3600]),
        'card' => fullCard(),
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ], 'fake' => wfpTransactionResponse('ORD-ПОВНИЙ-1', 'WaitingAuthComplete')];
    $s['hold_charge_default_hold_timeout'] = ['call' => 'holdCharge', 'config' => ['default_hold_timeout' => 600], 'args' => [
        'transaction' => minimalTransaction(),
        'card' => minimalCard(),
    ], 'fake' => wfpTransactionResponse('ORD-1001', 'WaitingAuthComplete')];
    $s['hold_charge_transaction_hold_timeout_overrides_default'] = ['call' => 'holdCharge', 'config' => ['default_hold_timeout' => 600], 'args' => [
        'transaction' => minimalTransaction(['holdTimeout' => 1728000]),
        'card' => minimalCard(),
    ], 'fake' => wfpTransactionResponse('ORD-1001', 'WaitingAuthComplete')];
    $s['hold_charge_pending_reason_code'] = ['call' => 'holdCharge', 'args' => [
        'transaction' => minimalTransaction(),
        'card' => minimalCard(),
    ], 'fake' => wfpTransactionResponse('ORD-1001', 'WaitingAmountConfirm', 5105, 'Waiting amount confirm')];
    $s['hold_charge_error_default_hold_timeout_below_min'] = ['call' => 'holdCharge', 'config' => ['default_hold_timeout' => 59], 'args' => [
        'transaction' => minimalTransaction(),
        'card' => minimalCard(),
    ], 'fake' => okResponse()];
    $s['hold_charge_error_default_hold_timeout_above_max'] = ['call' => 'holdCharge', 'config' => ['default_hold_timeout' => 1728001], 'args' => [
        'transaction' => minimalTransaction(),
        'card' => minimalCard(),
    ], 'fake' => okResponse()];

    $token = ['recToken' => 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee'];
    $s['charge_with_token_minimal'] = ['call' => 'chargeWithToken', 'args' => ['transaction' => minimalTransaction(), 'token' => $token],
        'fake' => wfpTransactionResponse('ORD-1001')];
    $s['charge_with_token_full'] = ['call' => 'chargeWithToken', 'args' => [
        'transaction' => fullTransaction(),
        'token' => $token,
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ], 'fake' => wfpTransactionResponse('ORD-ПОВНИЙ-1')];
    $s['charge_with_token_error_hold_timeout_not_allowed'] = ['call' => 'chargeWithToken', 'args' => [
        'transaction' => minimalTransaction(['holdTimeout' => 3600]),
        'token' => $token,
    ], 'fake' => okResponse()];
    $s['hold_charge_with_token_minimal'] = ['call' => 'holdChargeWithToken', 'args' => ['transaction' => minimalTransaction(), 'token' => $token],
        'fake' => wfpTransactionResponse('ORD-1001', 'WaitingAuthComplete')];
    $s['hold_charge_with_token_full'] = ['call' => 'holdChargeWithToken', 'args' => [
        'transaction' => fullTransaction(['holdTimeout' => 120]),
        'token' => $token,
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ], 'fake' => wfpTransactionResponse('ORD-ПОВНИЙ-1', 'WaitingAuthComplete')];

    $s['check_status_minimal'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => wfpTransactionResponse('ORD-1001')];
    $s['check_status_unknown_reason_code'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'reasonCode' => 9999, 'reason' => 'Something new']]];
    $s['check_status_reason_code_string_ok'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'reasonCode' => '1100', 'reason' => 'Ok']]];
    $s['check_status_without_reason_code'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'transactionStatus' => 'InProcessing']]];
    $s['check_status_error_http_500'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 500, 'body' => 'Internal Server Error']];
    $s['check_status_error_http_404_json'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 404, 'body' => '{"reasonCode":1100,"reason":"Ok"}']];
    $s['check_status_error_declined_with_reason'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'reasonCode' => 1101, 'reason' => 'Declined To Card Issuer']]];
    $s['check_status_error_declined_without_reason'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'reasonCode' => 1104]]];
    $s['check_status_error_declined_reason_code_string'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'json' => ['orderReference' => 'ORD-1001', 'reasonCode' => '1124', 'reason' => 'Signature mismatch']]];
    $s['check_status_error_non_json_body'] = ['call' => 'checkStatus', 'args' => ['orderReference' => 'ORD-1001'],
        'fake' => ['status' => 200, 'body' => '<html>Service temporarily unavailable</html>']];

    $s['get_currency_rates_minimal'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"REASON":"Ok","RATESDATE":1700000000,"RATES":{"USD":41.5,"EUR":44.75,"PLN":10.2,"GBP":52}}')];
    $s['get_currency_rates_full'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000, 'currency' => 'usd'],
        'fake' => ratesResponse('{"REASONCODE":1100,"REASON":"Ok","RATESDATE":1700000000,"RATES":{"USD":41.5,"EUR":44.75}}')];
    $s['get_currency_rates_lowercase_keys'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"reasonCode":"1100","reason":"Ok","RATESDATE":"1700000000","RATES":{"usd":41,"eur":44.75}}')];
    $s['get_currency_rates_missing_rates'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000}')];
    $s['get_currency_rates_currency_not_in_response'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000, 'currency' => 'GBP'],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000,"RATES":{"USD":41.5}}')];
    $s['get_currency_rates_error_order_date'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 0], 'fake' => okResponse()];
    $s['get_currency_rates_error_currency_code'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000, 'currency' => 'US'], 'fake' => okResponse()];
    $s['get_currency_rates_error_currency_code_trailing_newline'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000, 'currency' => "USD\n"], 'fake' => okResponse()];
    $s['get_currency_rates_error_http_500'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('Bad Gateway', 502)];
    $s['get_currency_rates_error_non_json_body'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('not json')];
    $s['get_currency_rates_error_reason_uppercase'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1124,"REASON":"Signature mismatch"}')];
    $s['get_currency_rates_error_reason_missing'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"reasonCode":1109}')];
    $s['get_currency_rates_error_reason_empty'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1109,"REASON":""}')];
    $s['get_currency_rates_error_reason_code_missing'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"RATESDATE":1700000000,"RATES":{"USD":41.5}}')];
    $s['get_currency_rates_error_unknown_reason_code'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":9999,"REASON":"Unknown"}')];
    $s['get_currency_rates_error_rates_date_missing'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATES":{"USD":41.5}}')];
    $s['get_currency_rates_error_rates_date_non_numeric'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":"yesterday","RATES":{"USD":41.5}}')];
    $s['get_currency_rates_error_rates_date_zero'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":0,"RATES":{"USD":41.5}}')];
    $s['get_currency_rates_error_rates_not_array'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000,"RATES":"USD=41.5"}')];
    $s['get_currency_rates_error_rate_not_number'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000,"RATES":{"USD":"41.5"}}')];
    $s['get_currency_rates_error_negative_rate'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000,"RATES":{"USD":-1.5}}')];
    $s['get_currency_rates_error_bad_currency_key'] = ['call' => 'getCurrencyRates', 'args' => ['orderDate' => 1700000000],
        'fake' => ratesResponse('{"REASONCODE":1100,"RATESDATE":1700000000,"RATES":{"US":41.5}}')];

    $s['refund_minimal'] = ['call' => 'refund', 'args' => [
        'orderReference' => 'ORD-1001', 'amount' => 50.0, 'currency' => 'UAH', 'comment' => 'Повернення коштів / "refund"',
    ], 'fake' => ['status' => 200, 'json' => ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD-1001', 'transactionStatus' => 'Refunded', 'reasonCode' => 1100, 'reason' => 'Ok']]];
    $s['refund_fractional_amount'] = ['call' => 'refund', 'args' => [
        'orderReference' => 'ORD-1001', 'amount' => 99.99, 'currency' => 'USD', 'comment' => 'partial',
    ], 'fake' => okResponse(['transactionStatus' => 'Refunded'])];

    $s['cancel_hold_minimal'] = ['call' => 'cancelHold', 'args' => ['orderReference' => 'ORD-1001', 'amount' => 100.0, 'currency' => 'UAH'],
        'fake' => okResponse(['transactionStatus' => 'Voided'])];
    $s['cancel_hold_full'] = ['call' => 'cancelHold', 'args' => ['orderReference' => 'ORD-1001', 'amount' => 100.5, 'currency' => 'EUR', 'comment' => 'Скасовано клієнтом'],
        'fake' => okResponse(['transactionStatus' => 'Voided'])];

    $s['p2p_credit_minimal'] = ['call' => 'p2pCredit', 'args' => [
        'orderReference' => 'P2P-1', 'amount' => 250.0, 'currency' => 'UAH', 'cardBeneficiary' => '4111111111111111',
    ], 'fake' => okResponse(['transactionStatus' => 'Approved'])];
    $s['p2p_credit_full'] = ['call' => 'p2pCredit', 'args' => [
        'orderReference' => 'P2P-2', 'amount' => 250.75, 'currency' => 'UAH', 'cardBeneficiary' => '', 'rec2Token' => 'rec2-token-123',
    ], 'fake' => okResponse(['transactionStatus' => 'Approved'])];

    $s['settle_minimal'] = ['call' => 'settle', 'args' => ['orderReference' => 'ORD-1001', 'amount' => 100.0, 'currency' => 'UAH'],
        'fake' => okResponse(['transactionStatus' => 'Approved'])];
    $s['settle_full'] = ['call' => 'settle', 'args' => [
        'orderReference' => 'ORD-1001', 'amount' => 80.5, 'currency' => 'UAH',
        'products' => [['name' => 'Чай "Lipton"', 'price' => 40.25, 'count' => 2], ['name' => 'Cup', 'price' => 0.0, 'count' => 1]],
    ], 'fake' => okResponse(['transactionStatus' => 'Approved'])];
    $s['settle_empty_products'] = ['call' => 'settle', 'args' => ['orderReference' => 'ORD-1001', 'amount' => 100.0, 'currency' => 'UAH', 'products' => []],
        'fake' => okResponse(['transactionStatus' => 'Approved'])];
    // Not representable in a typed Rust API (Vec<Product>); recorded for completeness.
    $s['settle_error_non_product'] = ['call' => 'settle', 'args' => ['orderReference' => 'ORD-1001', 'amount' => 100.0, 'currency' => 'UAH', 'products' => ['not a product']],
        'fake' => okResponse()];

    $s['verify_card_error_logic'] = ['call' => 'verifyCard', 'args' => ['orderReference' => 'ORD-1001'], 'fake' => okResponse()];

    $regularOk = ['status' => 200, 'json' => ['reasonCode' => 4100, 'reason' => 'Ok']];
    $s['suspend_recurring_minimal'] = ['call' => 'suspendRecurring', 'args' => ['orderReference' => 'REG-1'], 'fake' => $regularOk];
    $s['resume_recurring_minimal'] = ['call' => 'resumeRecurring', 'args' => ['orderReference' => 'REG-1'], 'fake' => $regularOk];
    $s['remove_recurring_minimal'] = ['call' => 'removeRecurring', 'args' => ['orderReference' => 'REG-1'], 'fake' => $regularOk];
    $s['suspend_recurring_error_not_found'] = ['call' => 'suspendRecurring', 'args' => ['orderReference' => 'REG-404'],
        'fake' => ['status' => 200, 'json' => ['reasonCode' => 4101]]];

    $s['p2p_account_minimal'] = ['call' => 'p2pAccount', 'args' => ['transfer' => [
        'orderReference' => 'P2A-1', 'amount' => 1500.0, 'currency' => 'UAH', 'iban' => VALID_IBAN, 'okpo' => '12345678', 'accountName' => 'ТОВ "Ромашка"',
    ]], 'fake' => okResponse(['transactionStatus' => 'Approved'])];
    $s['p2p_account_full'] = ['call' => 'p2pAccount', 'args' => ['transfer' => [
        'orderReference' => 'P2A-2', 'amount' => 1500.55, 'currency' => 'UAH', 'iban' => VALID_IBAN, 'okpo' => '1234567890', 'accountName' => 'ФОП Іваненко',
        'description' => 'Виплата за договором №5', 'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
        'recipientLastName' => 'Іваненко', 'recipientPhone' => '+380501234567', 'recipientEmail' => 'ivanenko@example.com',
    ]], 'fake' => okResponse(['transactionStatus' => 'Approved'])];

    $s['add_partner_minimal'] = ['call' => 'addPartner', 'args' => ['partner' => [
        'partnerCode' => 'partner_1', 'site' => 'https://partner.example.com', 'phone' => '+380501234567', 'email' => 'partner@example.com',
    ]], 'fake' => okResponse(['partnerCode' => 'partner_1'])];
    $s['add_partner_full'] = ['call' => 'addPartner', 'args' => ['partner' => [
        'partnerCode' => 'partner_2', 'site' => 'https://partner.example.com/shop', 'phone' => '+38 (050) 123-45-67', 'email' => 'partner2@example.com',
        'description' => 'Партнер "Альфа"', 'compensationCard' => compensationCard(), 'compensationAccount' => compensationAccount(),
        'compensationCardToken' => 'comp-token-1',
    ]], 'fake' => okResponse(['partnerCode' => 'partner_2'])];

    $s['partner_info_minimal'] = ['call' => 'partnerInfo', 'args' => ['partnerCode' => 'partner_1'],
        'fake' => okResponse(['partnerCode' => 'partner_1', 'site' => 'https://partner.example.com', 'status' => 'ACTIVE'])];

    $s['update_partner_minimal'] = ['call' => 'updatePartner', 'args' => ['partnerCode' => 'partner_1', 'updates' => ['phone' => '+380671112233']],
        'fake' => okResponse()];
    $s['update_partner_full'] = ['call' => 'updatePartner', 'args' => ['partnerCode' => 'partner_1', 'updates' => [
        'notAllowed' => 'dropped',
        'merchantAccount' => 'hijack',
        'compensationAccountName' => 'ТОВ "Бета"',
        'site' => 'https://partner.example.com/new',
        'phone' => '+380671112233',
        'email' => 'new@example.com',
        'description' => 'Оновлено',
        'compensationCardNumber' => '5555555555554444',
        'compensationCardExpYear' => '28',
        'compensationCardExpMonth' => '06',
        'compensationCardCvv' => '321',
        'compensationCardHolder' => 'NEW HOLDER',
        'compensationCardToken' => 'comp-token-2',
        'compensationAccount' => '26007233566001',
        'compensationAccountIban' => VALID_IBAN,
        'compensationAccountMfo' => '322313',
        'compensationAccountOkpo' => '12345678',
        'merchantAccountEdit' => 'hijack',
    ]], 'fake' => okResponse()];

    $s['add_merchant_minimal'] = ['call' => 'addMerchant', 'args' => ['merchant' => [
        'site' => 'https://merchant.example.com', 'phone' => '+380501234567', 'email' => 'merchant@example.com',
    ]], 'fake' => okResponse(['merchantAccount' => 'merchant_example_com', 'secretKey' => 'abc123'])];
    $s['add_merchant_full'] = ['call' => 'addMerchant', 'args' => ['merchant' => [
        'site' => 'https://merchant.example.com', 'phone' => '+380501234567', 'email' => 'merchant@example.com',
        'description' => 'Магазин "Гамма"', 'compensationCard' => compensationCard(), 'compensationAccount' => compensationAccount(),
        'compensationCardToken' => 'comp-token-3',
    ]], 'fake' => okResponse(['merchantAccount' => 'merchant_example_com', 'secretKey' => 'abc123'])];

    $s['merchant_info_minimal'] = ['call' => 'merchantInfo', 'args' => ['merchantAccountInfo' => 'merchant_example_com', 'secretKey' => 'sub-secret'],
        'fake' => okResponse(['merchantAccount' => 'merchant_example_com', 'status' => 'ACTIVE'])];

    $s['merchant_balance_minimal'] = ['call' => 'merchantBalance', 'args' => [],
        'fake' => okResponse(['balance' => 15234.56, 'currency' => 'UAH'])];
    $s['merchant_balance_full'] = ['call' => 'merchantBalance', 'args' => ['toDate' => '01.12.2026'],
        'fake' => okResponse(['balance' => 15234.56, 'currency' => 'UAH'])];
    $s['merchant_balance_to_date_trailing_newline'] = ['call' => 'merchantBalance', 'args' => ['toDate' => "01.12.2026\n"],
        'fake' => okResponse(['balance' => 0, 'currency' => 'UAH'])];
    $s['merchant_balance_error_to_date'] = ['call' => 'merchantBalance', 'args' => ['toDate' => '2026-12-01'], 'fake' => okResponse()];
    $s['merchant_balance_error_http_500'] = ['call' => 'merchantBalance', 'args' => [],
        'fake' => ['status' => 500, 'body' => '{"error":"internal"}']];
    $s['merchant_balance_error_declined_without_reason'] = ['call' => 'merchantBalance', 'args' => [],
        'fake' => ['status' => 200, 'json' => ['reasonCode' => 1125]]];
    $s['merchant_balance_error_non_json_body'] = ['call' => 'merchantBalance', 'args' => [],
        'fake' => ['status' => 200, 'body' => '']];

    $s['parse_response_return_key'] = ['call' => 'parseResponse', 'args' => ['errorPrefix' => 'Test', 'returnKey' => 'url'],
        'fake' => okResponse(['url' => 'https://secure.wayforpay.com/page?vkh=abc'])];
    $s['parse_response_error_missing_return_key'] = ['call' => 'parseResponse', 'args' => ['errorPrefix' => 'Test', 'returnKey' => 'url'],
        'fake' => ['status' => 200, 'json' => ['reasonCode' => 5100, 'reason' => 'Wait 3ds data']]];
    $s['parse_response_error_missing_return_key_without_reason_code'] = ['call' => 'parseResponse', 'args' => ['errorPrefix' => 'Test', 'returnKey' => 'url'],
        'fake' => ['status' => 200, 'json' => ['status' => 'ok']]];
    $s['parse_response_error_missing_return_key_unknown_reason_code'] = ['call' => 'parseResponse', 'args' => ['errorPrefix' => 'Test', 'returnKey' => 'url'],
        'fake' => ['status' => 200, 'json' => ['reasonCode' => 9999]]];

    return $s;
}

// ---------------------------------------------------------------------------------------------
// Form scenarios: browser form-POST payloads.
// ---------------------------------------------------------------------------------------------

function formScenarios(): array
{
    $s = [];

    $s['purchase_minimal'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction()]];
    $s['purchase_full'] = ['call' => 'purchase', 'args' => [
        'transaction' => fullTransaction(),
        'returnUrl' => 'https://shop.example.com/return?order=1&lang=uk',
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ]];
    $s['purchase_escapes_cyrillic_and_quotes'] = ['call' => 'purchase', 'args' => [
        'transaction' => minimalTransaction(['products' => [['name' => 'Чай "O\'Neil" <1>', 'price' => 100.0, 'count' => 1]]]),
    ]];
    $s['purchase_return_url_empty_string'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(), 'returnUrl' => '', 'serviceUrl' => '']];
    $s['purchase_return_url_zero_string'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(), 'returnUrl' => '0', 'serviceUrl' => '0']];
    $s['purchase_error_hold_timeout_not_allowed'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(['holdTimeout' => 3600])]];
    $s['purchase_error_no_products'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(['products' => []])]];
    $s['purchase_error_invalid_return_url'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(), 'returnUrl' => 'ftp://shop.example.com/return']];
    $s['purchase_error_invalid_service_url'] = ['call' => 'purchase', 'args' => ['transaction' => minimalTransaction(), 'serviceUrl' => 'not a url']];

    $s['hold_minimal'] = ['call' => 'hold', 'args' => ['transaction' => minimalTransaction()]];
    $s['hold_full'] = ['call' => 'hold', 'args' => [
        'transaction' => fullTransaction(['holdTimeout' => 3600]),
        'returnUrl' => 'https://shop.example.com/return',
        'serviceUrl' => 'https://shop.example.com/wayforpay/webhook',
    ]];
    $s['hold_default_hold_timeout'] = ['call' => 'hold', 'config' => ['default_hold_timeout' => 600], 'args' => ['transaction' => minimalTransaction()]];
    $s['hold_error_default_hold_timeout_out_of_range'] = ['call' => 'hold', 'config' => ['default_hold_timeout' => 30], 'args' => ['transaction' => minimalTransaction()]];

    $s['verify_minimal'] = ['call' => 'verify', 'args' => ['orderReference' => 'VERIFY-1', 'returnUrl' => 'https://shop.example.com/return']];
    $s['verify_full'] = ['call' => 'verify', 'args' => [
        'orderReference' => 'VERIFY-ПОВНИЙ', 'returnUrl' => 'https://shop.example.com/return', 'serviceUrl' => 'https://shop.example.com/wayforpay/webhook', 'currency' => 'USD',
    ]];
    $s['verify_error_empty_order_reference'] = ['call' => 'verify', 'args' => ['orderReference' => "  \t", 'returnUrl' => 'https://shop.example.com/return']];
    $s['verify_error_order_reference_too_long'] = ['call' => 'verify', 'args' => ['orderReference' => str_repeat('Ї', 33), 'returnUrl' => 'https://shop.example.com/return']];
    $s['verify_error_invalid_currency'] = ['call' => 'verify', 'args' => ['orderReference' => 'VERIFY-1', 'returnUrl' => 'https://shop.example.com/return', 'currency' => 'uah']];
    $s['verify_error_invalid_return_url'] = ['call' => 'verify', 'args' => ['orderReference' => 'VERIFY-1', 'returnUrl' => 'javascript:alert(1)']];
    $s['verify_error_invalid_service_url'] = ['call' => 'verify', 'args' => ['orderReference' => 'VERIFY-1', 'returnUrl' => 'https://shop.example.com/return', 'serviceUrl' => 'mailto:a@example.com']];
    $s['verify_error_service_url_empty_string'] = ['call' => 'verify', 'args' => ['orderReference' => 'VERIFY-1', 'returnUrl' => 'https://shop.example.com/return', 'serviceUrl' => '']];

    return $s;
}

// ---------------------------------------------------------------------------------------------
// Webhook scenarios: raw HTTP bodies posted to WebhookController.
// ---------------------------------------------------------------------------------------------

function webhookPayload(array $overrides = [], array $remove = []): array
{
    $data = array_merge([
        'merchantAccount' => 'test_merch_n1',
        'orderReference' => 'ORD123',
        'merchantSignature' => null,
        'amount' => '100.00',
        'currency' => 'UAH',
        'authCode' => '541963',
        'email' => 'client@example.com',
        'phone' => '380501234567',
        'createdDate' => 1700000100,
        'processingDate' => 1700000105,
        'cardPan' => '41****1111',
        'cardType' => 'Visa',
        'issuerBankCountry' => 'Ukraine',
        'issuerBankName' => 'Privatbank',
        'recToken' => '',
        'transactionStatus' => 'Approved',
        'reason' => 'Ok',
        'reasonCode' => 1100,
        'fee' => 2.1,
        'paymentSystem' => 'card',
    ], $overrides);

    foreach ($remove as $key) {
        unset($data[$key]);
    }

    return $data;
}

function signWebhook(array $data): array
{
    $generator = new SignatureGenerator(SECRET_KEY);
    $params = [];
    foreach (['merchantAccount', 'orderReference', 'amount', 'currency', 'authCode', 'cardPan', 'transactionStatus', 'reasonCode'] as $field) {
        $params[$field] = $data[$field] ?? '';
    }
    if (array_key_exists('merchantSignature', $data) && $data['merchantSignature'] === null) {
        $data['merchantSignature'] = $generator->generateForServiceUrl($params);
    }

    return $data;
}

function jsonBody(array $data): string
{
    // WayForPay sends plain JSON; floats keep their fraction so `100.0` reaches the decoder as a float.
    return json_encode(signWebhook($data), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR);
}

function urlencodedBody(array $data): string
{
    $pairs = [];
    foreach ($data as $key => $value) {
        $pairs[] = rawurlencode((string) $key) . '=' . rawurlencode((string) $value);
    }

    return implode('&', $pairs);
}

const MULTIPART_BOUNDARY = '----WayForPayParityBoundary7MA4YWxkTrZu0gW';

function multipartBody(array $fields): string
{
    $body = '';
    foreach ($fields as $name => $value) {
        $body .= '--' . MULTIPART_BOUNDARY . "\r\n"
            . 'Content-Disposition: form-data; name="' . $name . "\"\r\n\r\n"
            . $value . "\r\n";
    }

    return $body . '--' . MULTIPART_BOUNDARY . "--\r\n";
}

function webhookScenarios(): array
{
    $json = 'application/json';
    $form = 'application/x-www-form-urlencoded';
    $multipart = 'multipart/form-data; boundary=' . MULTIPART_BOUNDARY;
    $signedStrings = fn(array $overrides = []) => array_map(fn($v) => (string) $v, signWebhook(webhookPayload($overrides)));

    $s = [];
    $s['json_body'] = [$json, jsonBody(webhookPayload())];
    $s['json_amount_int'] = [$json, jsonBody(webhookPayload(['amount' => 100]))];
    $s['json_amount_float'] = [$json, jsonBody(webhookPayload(['amount' => 100.5]))];
    $s['json_amount_float_whole'] = [$json, jsonBody(webhookPayload(['amount' => 100.0]))];
    $s['json_amount_float_long'] = [$json, jsonBody(webhookPayload(['amount' => 0.1 + 0.2]))];
    $s['json_amount_string'] = [$json, jsonBody(webhookPayload(['amount' => '100.00']))];
    $s['json_reason_code_int'] = [$json, jsonBody(webhookPayload(['reasonCode' => 1100]))];
    $s['json_reason_code_string'] = [$json, jsonBody(webhookPayload(['reasonCode' => '1100']))];
    $s['json_reason_code_null'] = [$json, jsonBody(webhookPayload(['reasonCode' => null]))];
    $s['json_optional_signature_fields_missing'] = [$json, jsonBody(webhookPayload([], ['amount', 'currency', 'authCode', 'cardPan', 'reasonCode']))];
    $s['json_numeric_order_reference'] = [$json, jsonBody(webhookPayload(['orderReference' => 12345, 'transactionStatus' => 'Approved']))];
    $s['json_cyrillic_order_reference'] = [$json, jsonBody(webhookPayload(['orderReference' => 'ЗАМ-1/"x"']))];
    $s['json_body_without_content_type'] = ['', jsonBody(webhookPayload())];
    $s['json_body_text_plain'] = ['text/plain', jsonBody(webhookPayload(['amount' => 100.5]))];
    $s['json_bad_signature'] = [$json, jsonBody(webhookPayload(['merchantSignature' => 'invalid_signature_here']))];
    $s['json_signature_for_other_amount'] = [$json, json_encode(array_merge(signWebhook(webhookPayload(['amount' => 100])), ['amount' => '100.00']), JSON_UNESCAPED_SLASHES)];
    $s['json_missing_merchant_account'] = [$json, jsonBody(webhookPayload([], ['merchantAccount']))];
    $s['json_missing_order_reference'] = [$json, jsonBody(webhookPayload([], ['orderReference']))];
    $s['json_missing_transaction_status'] = [$json, jsonBody(webhookPayload([], ['transactionStatus']))];
    $s['json_missing_merchant_signature'] = [$json, jsonBody(webhookPayload([], ['merchantSignature']))];
    $s['json_empty_order_reference'] = [$json, jsonBody(webhookPayload(['orderReference' => '']))];
    $s['json_non_scalar_transaction_status'] = [$json, jsonBody(webhookPayload(['transactionStatus' => ['Approved'], 'merchantSignature' => 'not-checked']))];
    $s['json_list_body'] = [$json, '[1,2,3]'];
    $s['json_scalar_body'] = [$json, '"merchantAccount"'];
    $s['empty_body'] = [$json, ''];
    $s['empty_body_without_content_type'] = ['', ''];
    $s['invalid_json'] = [$json, '{"merchantAccount":"test_merch_n1","orderReference":'];
    $s['form_urlencoded'] = [$form, urlencodedBody($signedStrings())];
    $s['form_urlencoded_bad_signature'] = [$form, urlencodedBody(array_merge($signedStrings(), ['merchantSignature' => 'nope']))];
    $s['form_urlencoded_json_as_key'] = [$form, jsonBody(webhookPayload())];
    $s['form_urlencoded_json_as_key_float_amount'] = [$form, jsonBody(webhookPayload(['amount' => 100.5]))];
    // `array_key_first` branch of decodeWebhookPayload: the content is not JSON, but the first form key is.
    $flatPayload = webhookPayload(['amount' => '100'], ['email', 'fee']);
    $s['form_urlencoded_json_key_with_equals'] = [$form, jsonBody($flatPayload) . '='];
    $s['form_urlencoded_json_key_with_equals_mangled_dots'] = [$form, jsonBody(webhookPayload()) . '='];
    // Whitespace and empty strings reach the package untouched: the generator runs without TrimStrings and
    // ConvertEmptyStringsToNull, which the default Testbench kernel would otherwise apply globally.
    $padded = ['reason' => '  padded  ', 'cardType' => ''];
    $s['json_padded_fields'] = [$json, jsonBody(webhookPayload($padded))];
    $s['form_urlencoded_padded_fields'] = [$form, urlencodedBody($signedStrings($padded))];
    $s['multipart_padded_fields'] = [$multipart, multipartBody($signedStrings($padded))];
    $paddedSignatureField = ['authCode' => ' 541963 '];
    $s['json_padded_signature_field'] = [$json, jsonBody(webhookPayload($paddedSignatureField))];
    $s['form_urlencoded_padded_signature_field'] = [$form, urlencodedBody($signedStrings($paddedSignatureField))];
    $s['multipart_padded_signature_field'] = [$multipart, multipartBody($signedStrings($paddedSignatureField))];
    $s['multipart'] = [$multipart, multipartBody($signedStrings())];
    $s['multipart_missing_field'] = [$multipart, multipartBody(array_diff_key($signedStrings(), ['transactionStatus' => true]))];
    // json_decode's default depth is 512: a scalar may sit inside at most 511 arrays or objects.
    $s['json_depth_512'] = [$json, jsonBody(webhookPayload(['nested' => nestedList(510)]))];
    $s['json_depth_513'] = [$json, jsonBody(webhookPayload(['nested' => nestedList(511)]))];

    return $s;
}

function nestedList(int $levels): array
{
    $value = 1;
    for ($i = 0; $i < $levels; $i++) {
        $value = [$value];
    }

    return $value;
}

/**
 * Webhooks whose PHP outcome is not a plain package response: a callback listener that throws, or a 500 from an
 * error PHP raises. Each scenario is `[content type, raw body, listener exception or null]`.
 */
function webhookErrorScenarios(): array
{
    $json = 'application/json';
    $form = 'application/x-www-form-urlencoded';
    $signed = fn(array $overrides) => json_encode(signWebhook(webhookPayload($overrides)), JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR);

    $s = [];
    $s['listener_wayforpay_exception'] = [$json, jsonBody(webhookPayload()), ['WayForPayException', 'Order ORD123 is already processed']];
    $s['listener_signature_mismatch_exception'] = [$json, jsonBody(webhookPayload()), ['SignatureMismatchException', 'Listener rejected the signature']];
    $s['listener_runtime_exception'] = [$json, jsonBody(webhookPayload()), ['RuntimeException', 'Listener failed']];
    // A required field that is an array fails `is_scalar` before the signature is computed.
    $s['json_array_merchant_signature'] = [$json, $signed(['merchantSignature' => ['abc']]), null];
    // An array in a signature field reaches `implode`, whose "Array to string conversion" warning Laravel throws.
    $s['json_array_amount'] = [$json, $signed(['amount' => ['100.00']]), null];
    $s['json_object_reason_code'] = [$json, $signed(['reasonCode' => ['code' => 1100]]), null];
    $s['form_urlencoded_array_amount'] = [$form, 'merchantAccount=test_merch_n1&orderReference=ORD123&transactionStatus=Approved&merchantSignature=abc&amount[]=1', null];

    return $s;
}

// ---------------------------------------------------------------------------------------------
// Runners
// ---------------------------------------------------------------------------------------------

function buildTransaction(array $args): Transaction
{
    $products = $args['products'] ?? [];
    unset($args['products']);
    if (isset($args['client'])) {
        $args['client'] = new Client(...$args['client']);
    }
    $transaction = new Transaction(...$args);
    $transaction->setProducts(array_map(fn(array $p) => new Product(...$p), $products));

    return $transaction;
}

function buildMmsEntity(string $class, array $args): object
{
    if (isset($args['compensationCard'])) {
        $args['compensationCard'] = new CompensationCard(...$args['compensationCard']);
    }
    if (isset($args['compensationAccount'])) {
        $args['compensationAccount'] = new CompensationAccount(...$args['compensationAccount']);
    }

    return new $class(...$args);
}

function buildArgs(array $args): array
{
    foreach ($args as $name => $value) {
        $args[$name] = match ($name) {
            'transaction' => buildTransaction($value),
            'card' => new Card(...$value),
            'token' => new CardToken(...$value),
            'transfer' => new AccountTransfer(...$value),
            'partner' => buildMmsEntity(Partner::class, $value),
            'merchant' => buildMmsEntity(Merchant::class, $value),
            'products' => array_map(fn($p) => is_array($p) ? new Product(...$p) : $p, $value),
            default => $value,
        };
    }

    return $args;
}

function applyConfig(array $overrides): array
{
    $config = array_merge(TestCase::BASE_CONFIG, $overrides);
    foreach ($config as $key => $value) {
        Config::set("wayforpay.{$key}", $value);
    }

    return $config;
}

function describeError(Throwable $e): array
{
    $error = ['class' => (new ReflectionClass($e))->getShortName(), 'message' => $e->getMessage()];
    if ($e instanceof WayForPayException) {
        $error['reason_code'] = $e->getReasonCode()?->value;
        $error['response_data'] = $e->getResponseData();
    }

    return $error;
}

function normalizeResult(mixed $result): mixed
{
    if ($result instanceof CurrencyRates) {
        return ['ratesDate' => $result->ratesDate, 'rates' => (object) $result->rates];
    }

    return $result;
}

function namedDataset(array $scenarios, bool $spread = false): array
{
    $dataset = [];
    foreach ($scenarios as $name => $scenario) {
        $dataset[$name] = $spread ? [$name, ...$scenario] : [$name, $scenario];
    }

    return $dataset;
}

function fakeResponseBody(array $fake): string
{
    return array_key_exists('json', $fake)
        ? json_encode($fake['json'], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)
        : $fake['body'];
}

// ---------------------------------------------------------------------------------------------
// Fixture writers
// ---------------------------------------------------------------------------------------------

test('php string conversions', function () {
    $inputs = [
        0.0, 1.0, 100.0, 100.5, 99.99, 0.1 + 0.2, 1e15, 1e-7, 1234567.891, 0.30000000000000004, -1.5, 1e21,
        0.5, -0.0, 1e14, 1e16, 123456789012345.67, 1 / 3, 1e-5, 1e-4, 0.0001234, 2.5e-10, 41.5, 400.48, 199.99, 1500.55, 250.75, 15234.56,
        PHP_FLOAT_EPSILON, 1.7976931348623157e308, 9007199254740993.0,
        0, 1, 100, -5, 1100, 1700000000, PHP_INT_MAX, PHP_INT_MIN,
        '100', '100.00', '1e3', ' 100', '0100', '', 'abc',
        'Тарас', '/', 'https://example.com/a/b', '😀', '"quoted"', "it's", '<>&', '€', "line\nbreak\ttab", "\u{7f}\u{1}", 'Ї' . str_repeat('x', 3),
        true, false, null,
        [1, 2.5, 'a', null, true],
        ['name' => 'Київ', 'nested' => ['price' => 100.0, 'list' => ['/', '😀']]],
        [],
    ];

    $rows = [];
    foreach ($inputs as $input) {
        $row = ['input' => $input];
        if (!is_array($input)) {
            $row['php_string'] = (string) $input;
        } else {
            $row['php_string'] = @(string) $input;
        }
        $row['json_encode'] = json_encode($input);
        $rows[] = $row;
    }

    writeFixture('php_strings.json', $rows);
    expect($rows)->not->toBeEmpty();
});

test('php parse_str', function () {
    $inputs = [
        'a=1&b=2', 'a.b=1&c d=2', ' lead=1', '  =1', 'a[b]=1&a[c]=2', 'a[]=1&a[]=2', 'a[b=1', 'a.b[c=1',
        'a[b][c=1', 'a[b]x=1', 'a[ b]=1', 'a.b[c.d]=1', 'x=1&x=2', '=1&&b', 'a+b=c+d&e%20f=%41%zz',
        '0=x&1=y', 'a[]=1&a[x]=2', 'a=1&a[b]=2', 'a[b]=1&a=2', 'a[%5B]=1', 'a[b][]=1&a[b][]=2',
        '{"merchantAccount":"test_merch_n1","amount":100.5}', '{"merchantAccount":"x"}=', '', '&',
        'a[]=1&a[5]=2&a[]=3', 'é=%C3%A9',
    ];
    $rows = [];
    foreach ($inputs as $input) {
        parse_str($input, $result);
        $rows[] = ['input' => $input, 'result' => json_encode($result, JSON_FORCE_OBJECT | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)];
    }

    writeFixture('parse_str.json', $rows);
    expect($rows)->not->toBeEmpty();
});

test('php parse_str limits', function () {
    $inputs = [
        str_repeat('a[]=1&', 1500),
        str_repeat('=x&', 999) . 'b=1&c=2',
        str_repeat('k&&', 999) . 'k1=1&k2=2',
        'a[9223372036854775807]=x&a[]=y&a[b]=z',
        'a[3]=x&a[]=y&a[1]=z&a[]=w',
    ];
    $rows = [];
    foreach ($inputs as $input) {
        @parse_str($input, $result);
        $rows[] = ['input' => $input, 'result' => json_encode($result, JSON_FORCE_OBJECT | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR)];
    }

    writeFixture('parse_str_limits.json', ['max_input_vars' => (int) ini_get('max_input_vars'), 'rows' => $rows]);
    expect($rows)->not->toBeEmpty();
});

test('json_decode then string cast', function () {
    $inputs = ['9223372036854775807', '9223372036854775808', '18446744073709551615', '18446744073709551616', '-9223372036854775809'];
    $rows = array_map(fn(string $json) => ['json' => $json, 'php_string' => (string) json_decode($json, true)], $inputs);

    writeFixture('json_decode_strings.json', $rows);
    expect($rows)->not->toBeEmpty();
});

test('html escaping', function () {
    $inputs = [
        'plain', 'Чай "Lipton"', "it's", '<script>alert(1)</script>', 'a & b', '&amp;', '&#039;', '&foo;', 'Київ', '😀',
        "line\nbreak", '', '100', '99.99', 'https://shop.example.com/return?order=1&lang=uk', '`backtick`', "tab\there", '\\',
    ];
    $rows = array_map(fn(string $input) => ['input' => $input, 'escaped' => htmlspecialchars($input, ENT_QUOTES, 'UTF-8')], $inputs);

    writeFixture('html.json', $rows);
    expect($rows)->not->toBeEmpty();
});

test('php filters and regexes', function () {
    $urls = [
        'https://example.com', 'http://example.com', 'https://example.com/path?x=1&y=2#frag', 'https://shop.example.com/return',
        'https://user:pass@example.com', 'https://user@example.com', 'http://user:p@ss@example.com', 'http://user@:80',
        'https://example.com:8080/p', 'https://example.com:0', 'https://example.com:65535', 'https://example.com:65536',
        'https://example.com:99999', 'https://example.com:abc', 'https://example.com:',
        'http://localhost', 'http://localhost:3000/webhook', 'http://127.0.0.1', 'http://256.256.256.256', 'http://1.2.3',
        'http://[::1]/', 'http://[2001:db8::1]:8080/path', 'http://[::1', 'http://[g::1]/', 'http://[127.0.0.1]/',
        'ftp://example.com/file', 'mailto:user@example.com', 'news:comp.lang.php', 'file:///etc/passwd', 'javascript:alert(1)',
        'data:text/plain,hello', 'tel:+380501234567', 'urn:isbn:0451450523',
        'https://пример.укр', 'https://xn--e1afmkfd.xn--j1amh', 'https://example.com/путь', 'https://example.com/%D0%BF',
        'example.com', 'www.example.com', '//example.com', '/relative/path', 'http:/example.com', 'http:example.com', 'h://x', '1http://x',
        'https://exa mple.com', 'https://example.com/pa th', ' https://example.com', 'https://example.com ', "https://example.com\n", "https://example.com\t",
        'https://-example.com', 'https://example-.com', 'https://exa_mple.com', 'https://example..com', 'https://.example.com', 'https://example.com.',
        'https://' . str_repeat('a', 63) . '.com', 'https://' . str_repeat('a', 64) . '.com', 'https://' . str_repeat('a.', 127) . 'com',
        'https://example.com?query', 'https://example.com#', 'https://example.com/%zz', 'HTTPS://EXAMPLE.COM', 'Http://Example.com',
        'http://', 'https://', 'http:///path', '', ' ', 'http://a', 'http://a.b-c.d', 'http://1.2.3.4:80/x?y#z', "https://exam\0ple.com",
        'https://example.com/<script>', 'https://example.com/"quote"', "https://example.com/'single'", 'https://example.com/{x}',
    ];
    $emails = [
        'user@example.com', 'taras@example.com', 'first.last@example.co.uk', 'user+tag@example.com', 'USER@EXAMPLE.COM',
        'user@localhost', 'user@example', 'user@[127.0.0.1]', 'user@[IPv6:2001:db8::1]', 'user@[300.0.0.1]', 'user@123.123.123.123',
        '"quoted"@example.com', '"quoted space"@example.com', '"a\\"b"@example.com', 'тарас@приклад.укр', 'user@пример.рф', 'тарас@example.com',
        'user@xn--e1afmkfd.xn--p1ai', str_repeat('a', 64) . '@example.com', str_repeat('a', 65) . '@example.com',
        'user@' . str_repeat('a', 63) . '.com', 'user@' . str_repeat('a', 64) . '.com',
        str_repeat('a', 64) . '@' . str_repeat('b', 63) . '.' . str_repeat('c', 63) . '.' . str_repeat('d', 57) . '.com',
        str_repeat('a', 64) . '@' . str_repeat('b', 63) . '.' . str_repeat('c', 63) . '.' . str_repeat('d', 58) . '.com',
        '.user@example.com', 'user.@example.com', 'us..er@example.com', 'user@-example.com', 'user@example-.com', 'user@exa_mple.com',
        'user@@example.com', '@example.com', 'user@', 'user', '', ' ', 'user @example.com', "user@example.com\n", 'user@example.com ',
        "o'reilly@example.com", 'user!#$%&*+/=?^_`{|}~@example.com', 'user@example..com', 'user@.example.com', 'user@example.c',
        'user@example.123', 'a@b.co', 'user(comment)@example.com', 'user@sub.sub.sub.example.com', 'ivanenko@example.com',
    ];

    $regexes = [
        '/\D/' => ['4111 1111 1111 1111', '4111-1111-1111-1111', '٤١١١', '４１１１', "4111\n1111", '4111111111111111'],
        '/^[A-Za-z0-9._:\-]+$/D' => ['aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee', 'abc-123_.:', 'abc def', 'токен', 'a/b', 'a+b'],
        '/^[A-Z]{2,3}$/' => ['UA', 'UKR', 'ua', 'U', 'UKRA', 'УК'],
        '/^[A-Z]{2}\d{2}[A-Z0-9]{4,30}$/' => [VALID_IBAN, 'UA21', 'UA21' . str_repeat('1', 31), 'UA٢١3223130000026007233566001', 'ua213223130000026007233566001'],
        '/^\d{8}$|^\d{10}$|^\d{14}$/' => ['12345678', '1234567890', '12345678901234', '123456789', '١٢٣٤٥٦٧٨', '１２３４５６７８'],
        '/^\d{6}$/' => ['322313', '32231', '٣٢٢٣١٣'],
        '/^[A-Z]{3}$/D' => ['USD', 'usd', 'US', 'USDT', 'ДОЛ'],
        '/^(0[1-9]|1[0-2])$/' => ['01', '12', '13', '00', '1', '09', '٠١'],
        '/^\d{2}$/' => ['29', '2', '299', '٢٩'],
        '/^\d{3,4}$/' => ['123', '1234', '12', '12345', '١٢٣'],
        '/^\+?[\d\s\-()]{6,20}$/' => [
            '+380501234567', '+38 (050) 123-45-67', '12345', "+380\t501234567", "+380\x0b501234567", "+380\f501234567", "+380\r501234567",
            "+380\u{a0}501234567", "+380\u{2003}501234567", '+380٥٠١٢٣٤٥٦٧', '++380501234567', '+' . str_repeat('1', 20), str_repeat('1', 21), '380501234567',
        ],
        '/^\d{2}\.\d{2}\.\d{4}$/' => ['01.12.2026', '1.12.2026', '01-12-2026', '01.12.26', '01.12.2026x', '٠١.١٢.٢٠٢٦'],
        '/^[A-Za-z]{3}$/D' => ['usd', 'USD', 'Usd', 'us', 'usdx', 'уса'],
    ];

    $regexRows = [];
    foreach ($regexes as $pattern => $inputs) {
        $base = $inputs[0];
        $all = array_merge($inputs, ["{$base}\n", "{$base}\r\n", "{$base}\n\n", "\n{$base}", "{$base} ", " {$base}", "{$base}\r", '']);
        foreach (array_values(array_unique($all)) as $input) {
            $row = ['pattern' => $pattern, 'input' => $input, 'matches' => preg_match($pattern, $input) === 1];
            if ($pattern === '/\D/') {
                $row['replaced'] = preg_replace($pattern, '', $input);
            }
            $regexRows[] = $row;
        }
    }

    $data = [
        'url' => array_map(fn(string $u) => ['input' => $u, 'valid' => filter_var($u, FILTER_VALIDATE_URL) !== false], $urls),
        'email' => array_map(fn(string $e) => ['input' => $e, 'valid' => filter_var($e, FILTER_VALIDATE_EMAIL) !== false], $emails),
        'regex' => $regexRows,
    ];

    writeFixture('filters.json', $data);
    expect($data['url'])->not->toBeEmpty();
});

test('signatures', function () {
    $generator = new SignatureGenerator(SECRET_KEY);
    $purchase = fn(array $o = []) => array_merge([
        'merchantAccount' => 'test_merch_n1', 'merchantDomainName' => 'www.market.ua', 'orderReference' => 'DH783023', 'orderDate' => 1415379863,
        'amount' => 1547.36, 'currency' => 'UAH', 'productName' => ['Процессор Intel Core i5-4670 3.4GHz', 'Память Kingston DDR3-1600 4096MB PC3-12800'],
        'productCount' => [1, 1], 'productPrice' => [1000, 547.36],
    ], $o);
    $serviceUrl = fn(array $o = []) => array_merge([
        'merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD123', 'amount' => '100.00', 'currency' => 'UAH',
        'authCode' => '123456', 'cardPan' => '4111****1111', 'transactionStatus' => 'Approved', 'reasonCode' => '1100',
    ], $o);
    $charge = fn(array $o = []) => array_merge([
        'merchantAccount' => 'test_merch_n1', 'merchantDomainName' => 'www.market.ua', 'orderReference' => 'ORD-1001', 'orderDate' => 1700000000,
        'amount' => 100.0, 'currency' => 'UAH', 'card' => '4111111111111111', 'expMonth' => '12', 'expYear' => '29', 'cardCvv' => '123',
        'cardHolder' => 'TARAS SHEVCHENKO', 'productName' => ['Test product'], 'productCount' => [1], 'productPrice' => [100.0],
    ], $o);

    $cases = [
        ['generate', ['a', 'b', 'c']],
        ['generate', ['test_merch_n1', 100.0, 1, true, false, null, '', 'Київ']],
        ['generate', []],
        ['generateForPurchase', $purchase()],
        ['generateForPurchase', $purchase(['productName' => ['Футболка "Козак" <XL> & \'вишиванка\'', 'Book/Книга 😀'], 'productPrice' => [199.99, 0.5], 'productCount' => [2, 1]])],
    ];
    foreach ([100.0, 99.99, 0.1 + 0.2, 1e15, 1234567.891, 1e21, 0.5, 1e-7, 100, 1e14, 123456789012345.67, -0.0] as $amount) {
        $cases[] = ['generateForPurchase', $purchase(['amount' => $amount, 'productPrice' => [$amount], 'productName' => ['X'], 'productCount' => [1]])];
        $cases[] = ['generateForRefund', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD-1001', 'amount' => $amount, 'currency' => 'UAH']];
    }
    array_push(
        $cases,
        ['generateForCheckStatus', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD-1001']],
        ['generateForCurrencyRates', ['merchantAccount' => 'test_merch_n1', 'orderDate' => 1700000000]],
        ['generateForRemoveInvoice', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD-1001']],
        ['generateForP2PCredit', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'P2P-1', 'amount' => 250.0, 'currency' => 'UAH', 'cardBeneficiary' => '4111111111111111', 'rec2Token' => null]],
        ['generateForP2PCredit', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'P2P-2', 'amount' => 250.75, 'currency' => 'UAH', 'cardBeneficiary' => '', 'rec2Token' => 'rec2-token-123']],
        ['generateForSettle', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD-1001', 'amount' => 80.5, 'currency' => 'UAH']],
        ['generateForVerify', ['merchantAccount' => 'test_merch_n1', 'merchantDomainName' => 'www.market.ua', 'orderReference' => 'ORD_VERIFY_SIG', 'amount' => 0, 'currency' => 'UAH']],
        ['generateForCharge', $charge()],
        ['generateForCharge', $charge(['cardHolder' => null])],
        ['generateForCharge', array_diff_key($charge(), ['card' => 1, 'expMonth' => 1, 'expYear' => 1, 'cardCvv' => 1, 'cardHolder' => 1]) + ['recToken' => 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee']],
        ['generateForCharge', $charge(['amount' => 0.1 + 0.2, 'productName' => ['Big', 'Odd'], 'productPrice' => [1e15, 1234567.891], 'productCount' => [1, 3]])],
        ['generateForServiceUrl', $serviceUrl()],
        ['generateForServiceUrl', $serviceUrl(['amount' => 100])],
        ['generateForServiceUrl', $serviceUrl(['amount' => 100.5])],
        ['generateForServiceUrl', $serviceUrl(['amount' => 100.0])],
        ['generateForServiceUrl', $serviceUrl(['amount' => 0.1 + 0.2])],
        ['generateForServiceUrl', $serviceUrl(['reasonCode' => 1100])],
        ['generateForServiceUrl', $serviceUrl(['reasonCode' => null, 'authCode' => null])],
        ['generateForServiceUrl', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'ORD123']],
        ['generateForServiceUrl', []],
        ['generateResponseSignature', ['orderReference' => 'ORD123', 'status' => 'accept', 'time' => 1700000000]],
        ['generateResponseSignature', ['orderReference' => '12345', 'status' => 'accept', 'time' => 1415379863]],
        ['generateResponseSignature', ['orderReference' => 'ЗАМ-1/"x"', 'status' => 'accept', 'time' => 1700000000]],
        ['generateForAddPartner', ['merchantAccount' => 'test_merch_n1', 'partnerCode' => 'partner_1', 'phone' => '+380501234567', 'email' => 'partner@example.com']],
        ['generateForPartnerInfo', ['merchantAccount' => 'test_merch_n1', 'partnerCode' => 'partner_1']],
        ['generateForUpdatePartner', ['merchantAccount' => 'test_merch_n1', 'partnerCode' => 'partner_1']],
        ['generateForAddMerchant', ['merchantAccount' => 'test_merch_n1', 'site' => 'https://merchant.example.com', 'phone' => '+380501234567', 'email' => 'merchant@example.com']],
        ['generateForMerchantBalance', ['merchantAccount' => 'test_merch_n1']],
        ['generateForP2pAccount', ['merchantAccount' => 'test_merch_n1', 'orderReference' => 'P2A-1', 'amount' => 1500.55, 'currency' => 'UAH', 'iban' => VALID_IBAN, 'okpo' => '12345678', 'accountName' => 'ТОВ "Ромашка"']],
    );

    $rows = [];
    foreach ($cases as [$method, $data]) {
        $expected = match ($method) {
            'generate' => $generator->generate($data),
            'generateResponseSignature' => $generator->generateResponseSignature(...array_values($data)),
            default => $generator->{$method}($data),
        };
        $rows[] = ['method' => $method, 'data' => $data, 'expected' => $expected];
    }

    writeFixture('signatures.json', $rows);
    expect($rows)->not->toBeEmpty();
});

test('request fixture', function (string $name, array $scenario) {
    $config = applyConfig($scenario['config'] ?? []);
    $fake = $scenario['fake'];
    $body = fakeResponseBody($fake);
    Http::fake(['*' => Http::response($body, $fake['status'])]);

    $result = null;
    $error = null;
    try {
        $args = buildArgs($scenario['args']);
        $result = match (true) {
            $scenario['call'] === 'parseResponse' => (new ParseResponseHarness())->run(...$args),
            in_array($scenario['call'], MMS_METHODS, true) => app(MmsService::class)->{$scenario['call']}(...$args),
            default => app(WayForPayService::class)->{$scenario['call']}(...$args),
        };
    } catch (Throwable $e) {
        $error = describeError($e);
    }

    $sent = Http::recorded()->map(fn(array $pair) => [
        'method' => $pair[0]->method(),
        'url' => $pair[0]->url(),
        'content_type' => $pair[0]->header('Content-Type')[0] ?? null,
        'body' => $pair[0]->body(),
    ])->values()->all();

    writeFixture("requests/{$name}.json", [
        'call' => $scenario['call'],
        'args' => (object) $scenario['args'],
        'config' => $config,
        'fake_response' => ['status' => $fake['status'], 'body' => $body],
        'sent' => $sent,
        'result' => normalizeResult($result),
        'error' => $error,
    ]);

    expect($result !== null || $error !== null)->toBeTrue();
})->with(fn() => namedDataset(requestScenarios()));

test('form fixture', function (string $name, array $scenario) {
    applyConfig($scenario['config'] ?? []);
    Http::fake();
    $dataMethod = ['purchase' => 'getPurchaseFormData', 'hold' => 'getHoldFormData', 'verify' => 'getVerifyFormData'][$scenario['call']];

    $html = null;
    $formData = null;
    $error = null;
    try {
        $service = app(WayForPayService::class);
        $html = $service->{$scenario['call']}(...buildArgs($scenario['args']));
        $formData = $service->{$dataMethod}(...buildArgs($scenario['args']));
    } catch (Throwable $e) {
        $error = describeError($e);
    }

    writeFixture("forms/{$name}.json", [
        'call' => $scenario['call'],
        'data_call' => $dataMethod,
        'args' => (object) $scenario['args'],
        'config' => array_merge(TestCase::BASE_CONFIG, $scenario['config'] ?? []),
        'html' => $html,
        'form_data' => $formData,
        'error' => $error,
    ]);

    Http::assertNothingSent();
    expect($html !== null || $error !== null)->toBeTrue();
})->with(fn() => namedDataset(formScenarios()));

/** Posts `$rawBody` to the webhook route, rebuilding the request the way the PHP SAPI fills it. */
function postWebhook(TestCase $test, string $contentType, string $rawBody): Illuminate\Testing\TestResponse
{
    // Application middleware (TrimStrings, ConvertEmptyStringsToNull) is not package behaviour.
    $test->withoutMiddleware();

    // Rebuild the request the way the PHP SAPI does: form bodies fill $_POST (with `.`/space
    // mangled to `_` by parse_str rules), multipart leaves php://input empty.
    $parameters = [];
    $content = $rawBody;
    if (str_starts_with($contentType, 'application/x-www-form-urlencoded')) {
        parse_str($rawBody, $parameters);
    } elseif (str_starts_with($contentType, 'multipart/form-data')) {
        preg_match_all('/name="([^"]*)"\r\n\r\n(.*?)\r\n--/s', $rawBody, $matches, PREG_SET_ORDER);
        $pairs = array_map(fn(array $m) => rawurlencode($m[1]) . '=' . rawurlencode($m[2]), $matches);
        parse_str(implode('&', $pairs), $parameters);
        $content = '';
    }

    $server = $contentType === '' ? [] : ['CONTENT_TYPE' => $contentType];

    return $test->call('POST', '/wayforpay/webhook', $parameters, [], [], $server, $content);
}

test('webhook fixture', function (string $name, string $contentType, string $rawBody) {
    Event::fake([WayForPayCallbackReceived::class]);
    $response = postWebhook($this, $contentType, $rawBody);

    $json = $response->json();
    $withoutTime = $json;
    if ($response->status() === 200) {
        expect($json)->toHaveKeys(['time', 'signature']);
        unset($withoutTime['time'], $withoutTime['signature']);
    }
    $dispatched = Event::dispatched(WayForPayCallbackReceived::class);

    writeFixture("webhook/{$name}.json", [
        'content_type' => $contentType,
        'raw_body' => $rawBody,
        'status' => $response->status(),
        'response_without_time' => $withoutTime,
        'dispatched' => $dispatched->isNotEmpty(),
        'event_data' => $dispatched->isNotEmpty() ? $dispatched->first()[0]->data : null,
    ]);

    expect(in_array($response->status(), [200, 400, 403], true))->toBeTrue();
})->with(fn() => namedDataset(webhookScenarios(), spread: true));

test('webhook error fixture', function (string $name, string $contentType, string $rawBody, ?array $listener) {
    $calls = 0;
    Event::listen(WayForPayCallbackReceived::class, function () use (&$calls, $listener) {
        $calls++;
        if ($listener !== null) {
            [$class, $message] = $listener;
            throw match ($class) {
                'WayForPayException' => new WayForPayException($message),
                'SignatureMismatchException' => new SignatureMismatchException($message),
                'RuntimeException' => new RuntimeException($message),
            };
        }
    });
    $response = postWebhook($this, $contentType, $rawBody);

    // A 500 body is Laravel's error page, not package output; the exception that caused it is recorded instead.
    $isJson = $response->headers->get('Content-Type') === 'application/json';
    writeFixture("webhook_errors/{$name}.json", [
        'content_type' => $contentType,
        'raw_body' => $rawBody,
        'listener' => $listener === null ? null : ['class' => $listener[0], 'message' => $listener[1]],
        'status' => $response->status(),
        'response' => $isJson ? $response->json() : null,
        'exception' => $response->exception === null ? null : describeError($response->exception),
        'dispatched' => $calls > 0,
    ]);

    expect($isJson || $response->status() === 500)->toBeTrue();
})->with(fn() => namedDataset(webhookErrorScenarios(), spread: true));
