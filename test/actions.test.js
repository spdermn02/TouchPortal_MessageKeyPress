const { test } = require('node:test');
const assert = require('node:assert');
const { buildJob, DEFAULTS, MAX_DELAY, applyEscapes } = require('../src/actions');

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
  assert.strictEqual(applyEscapes('a\\nb'), 'a\nb');
});

test('\\\\n becomes a literal backslash-n', () => {
  assert.strictEqual(applyEscapes('a\\\\nb'), 'a\\nb');
});

test('backslash run before n resolves leftmost first', () => {
  assert.strictEqual(applyEscapes('a\\\\\\nb'), 'a\\\\nb');
});

test('leading, repeated and trailing \\n all become newlines', () => {
  assert.strictEqual(applyEscapes('\\n\\nhi\\n'), '\n\nhi\n');
});

test('Windows path: \\n becomes a newline, other backslashes untouched', () => {
  assert.strictEqual(applyEscapes('C:\\new\\test'), 'C:\new\\test');
});

test('UNC paths and \\t are left alone', () => {
  assert.strictEqual(applyEscapes('\\\\server\\share\\tab'), '\\\\server\\share\\tab');
});

test('text without escapes is unchanged', () => {
  assert.strictEqual(applyEscapes('no escapes'), 'no escapes');
});

const pua = (m) => String.fromCharCode(0xe000 + m);

test('modifier escapes emit one PUA char per modified Enter', () => {
  assert.strictEqual(applyEscapes('a\\s\\nb'), 'a' + pua(1) + 'b');
  assert.strictEqual(applyEscapes('a\\c\\nb'), 'a' + pua(2) + 'b');
  assert.strictEqual(applyEscapes('a\\a\\nb'), 'a' + pua(4) + 'b');
});

test('stacked modifiers OR together (duplicates harmless)', () => {
  assert.strictEqual(applyEscapes('\\a\\c\\s\\s\\n'), pua(7));
});

test('modified and plain newlines mix', () => {
  assert.strictEqual(applyEscapes('hi\\s\\nthere\\n'), 'hi' + pua(1) + 'there\n');
});

test('\\\\s\\n is a literal \\s followed by a newline', () => {
  assert.strictEqual(applyEscapes('\\\\s\\n'), '\\s\n');
});

test('modifier letters without a following \\n are left alone', () => {
  assert.strictEqual(applyEscapes('\\\\server\\share'), '\\\\server\\share');
  assert.strictEqual(applyEscapes('C:\\scripts'), 'C:\\scripts');
  assert.strictEqual(applyEscapes('\\a'), '\\a');
  assert.strictEqual(applyEscapes('\\s\\x'), '\\s\\x');
});

test('C:\\scripts\\new: only the trailing \\n is an escape', () => {
  assert.strictEqual(applyEscapes('C:\\scripts\\new'), 'C:\\scripts' + '\n' + 'ew');
});

for (const actionId of [
  'message_keypress_type_message',
  'message_keypress_type_message_delay',
  'message_keypress_type_message_random',
]) {
  const msgId = {
    message_keypress_type_message: 'message_keypress_data',
    message_keypress_type_message_delay: 'message_keypress_delay_message',
    message_keypress_type_message_random: 'message_keypress_random_message',
  }[actionId];
  test(`${actionId} applies modifier escapes`, () => {
    assert.strictEqual(buildJob(actionId, [d(msgId, 'a\\c\\nb')]).message, 'a' + pua(2) + 'b');
  });
}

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
