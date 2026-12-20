const { test } = require('node:test');
const assert = require('node:assert');
const { buildJob, DEFAULTS, MAX_DELAY, unescapeNewlines } = require('../src/actions');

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

test('\\n becomes a newline', () => {
  assert.strictEqual(unescapeNewlines('a\\nb'), 'a\nb');
});

test('\\\\n becomes a literal backslash-n', () => {
  assert.strictEqual(unescapeNewlines('a\\\\nb'), 'a\\nb');
});

test('backslash run before n resolves leftmost first', () => {
  assert.strictEqual(unescapeNewlines('a\\\\\\nb'), 'a\\\\nb');
});

test('leading, repeated and trailing \\n all become newlines', () => {
  assert.strictEqual(unescapeNewlines('\\n\\nhi\\n'), '\n\nhi\n');
});

test('Windows path: \\n becomes a newline, other backslashes untouched', () => {
  assert.strictEqual(unescapeNewlines('C:\\new\\test'), 'C:\new\\test');
});

test('UNC paths and \\t are left alone', () => {
  assert.strictEqual(unescapeNewlines('\\\\server\\share\\tab'), '\\\\server\\share\\tab');
});

test('text without escapes is unchanged', () => {
  assert.strictEqual(unescapeNewlines('no escapes'), 'no escapes');
});

for (const [actionId, msgId] of [
  ['message_keypress_type_message', 'message_keypress_data'],
  ['message_keypress_type_message_delay', 'message_keypress_delay_message'],
  ['message_keypress_type_message_random', 'message_keypress_random_message'],
]) {
  test(`${actionId} unescapes \\n in its message`, () => {
    assert.strictEqual(buildJob(actionId, [d(msgId, 'one\\ntwo')]).message, 'one\ntwo');
  });
}

test('a message that is only \\n becomes a single newline', () => {
  assert.strictEqual(
    buildJob('message_keypress_type_message', [d('message_keypress_data', '\\n')]).message,
    '\n'
  );
});
