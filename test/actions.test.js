const { test } = require('node:test');
const assert = require('node:assert');
const { buildJob, DEFAULTS, MAX_DELAY } = require('../src/actions');

const d = (id, value) => ({ id, value });

test('defaults match the spec', () => {
  assert.deepStrictEqual(DEFAULTS, { delay: 50, min: 30, max: 150 });
});

test('plain type action has no timing args', () => {
  assert.deepStrictEqual(
    buildJob('message_keypress_type_message', [d('message_keypress_data', 'hi')]),
    { message: 'hi', args: [] }
  );
});

test('delay action passes --delay', () => {
  assert.deepStrictEqual(
    buildJob('message_keypress_type_message_delay', [
      d('message_keypress_delay_message', 'hi'),
      d('message_keypress_delay', '75'),
    ]),
    { message: 'hi', args: ['--delay', '75'] }
  );
});

for (const bad of ['', 'abc', '-10']) {
  test(`delay action falls back to default for ${JSON.stringify(bad)}`, () => {
    const job = buildJob('message_keypress_type_message_delay', [
      d('message_keypress_delay_message', 'hi'),
      d('message_keypress_delay', bad),
    ]);
    assert.deepStrictEqual(job.args, ['--delay', '50']);
  });
}

test('delay action truncates decimals', () => {
  const job = buildJob('message_keypress_type_message_delay', [
    d('message_keypress_delay_message', 'hi'),
    d('message_keypress_delay', '12.7'),
  ]);
  assert.deepStrictEqual(job.args, ['--delay', '12']);
});

test('delay action with missing delay field uses default', () => {
  const job = buildJob('message_keypress_type_message_delay', [
    d('message_keypress_delay_message', 'hi'),
  ]);
  assert.deepStrictEqual(job.args, ['--delay', '50']);
});

test('random action passes --min/--max', () => {
  assert.deepStrictEqual(
    buildJob('message_keypress_type_message_random', [
      d('message_keypress_random_message', 'hi'),
      d('message_keypress_min', '20'),
      d('message_keypress_max', '90'),
    ]),
    { message: 'hi', args: ['--min', '20', '--max', '90'] }
  );
});

test('random action with blanks uses defaults', () => {
  const job = buildJob('message_keypress_type_message_random', [
    d('message_keypress_random_message', 'hi'),
    d('message_keypress_min', ''),
    d('message_keypress_max', ''),
  ]);
  assert.deepStrictEqual(job.args, ['--min', '30', '--max', '150']);
});

test('stop and unknown actions return null', () => {
  assert.strictEqual(buildJob('message_keypress_stop', []), null);
  assert.strictEqual(buildJob('nope', []), null);
});

test('max delay is 5000 ms', () => {
  assert.strictEqual(MAX_DELAY, 5000);
});

test('huge delay values are clamped to the max', () => {
  const job = buildJob('message_keypress_type_message_delay', [
    d('message_keypress_delay_message', 'hi'),
    d('message_keypress_delay', '99999999999999999999'),
  ]);
  assert.deepStrictEqual(job.args, ['--delay', '5000']);
});

test('huge random bounds are clamped to the max', () => {
  const job = buildJob('message_keypress_type_message_random', [
    d('message_keypress_random_message', 'hi'),
    d('message_keypress_min', '6000'),
    d('message_keypress_max', '99999999'),
  ]);
  assert.deepStrictEqual(job.args, ['--min', '5000', '--max', '5000']);
});
