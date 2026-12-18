const { test } = require('node:test');
const assert = require('node:assert');
const { EventEmitter } = require('node:events');
const { createTyper } = require('../src/typer');

const setup = () => {
  const children = [];
  const states = [];
  const logs = [];
  const spawnFn = (bin, args) => {
    const child = new EventEmitter();
    child.bin = bin;
    child.args = args;
    child.written = [];
    child.ended = false;
    child.killed = false;
    child.stdin = new EventEmitter();
    child.stdin.write = (s) => child.written.push(s);
    child.stdin.end = () => { child.ended = true; };
    child.kill = () => { child.killed = true; };
    children.push(child);
    return child;
  };
  const typer = createTyper({
    spawnFn,
    binPath: 'MessageKeyPress.exe',
    onTypingChange: (b) => states.push(b),
    log: (...a) => logs.push(a),
  });
  return { typer, children, states, logs };
};

const job = (message, args = []) => ({ message, args });

test('enqueue spawns the binary and writes the message to stdin', () => {
  const { typer, children, states } = setup();
  typer.enqueue(job('hello', ['--delay', '50']));
  assert.strictEqual(children.length, 1);
  assert.strictEqual(children[0].bin, 'MessageKeyPress.exe');
  assert.deepStrictEqual(children[0].args, ['--delay', '50']);
  assert.deepStrictEqual(children[0].written, ['hello']);
  assert.strictEqual(children[0].ended, true);
  assert.deepStrictEqual(states, [true]);
  assert.strictEqual(typer.isBusy(), true);
});

test('jobs run one at a time and state goes false once after the last', () => {
  const { typer, children, states } = setup();
  typer.enqueue(job('one'));
  typer.enqueue(job('two'));
  assert.strictEqual(children.length, 1);
  children[0].emit('close', 0);
  assert.strictEqual(children.length, 2);
  assert.deepStrictEqual(children[1].written, ['two']);
  assert.deepStrictEqual(states, [true]);
  children[1].emit('close', 0);
  assert.deepStrictEqual(states, [true, false]);
  assert.strictEqual(typer.isBusy(), false);
});

test('empty message spawns nothing', () => {
  const { typer, children, states } = setup();
  typer.enqueue(job(''));
  assert.strictEqual(children.length, 0);
  assert.deepStrictEqual(states, []);
  assert.strictEqual(typer.isBusy(), false);
});

test('stopAll kills the active child and drops the queue', () => {
  const { typer, children, states } = setup();
  typer.enqueue(job('one'));
  typer.enqueue(job('two'));
  typer.stopAll();
  assert.strictEqual(children[0].killed, true);
  assert.deepStrictEqual(states, [true, false]);
  children[0].emit('close', null);
  assert.strictEqual(children.length, 1);
  assert.deepStrictEqual(states, [true, false]);
});

test('a stale close from a killed child does not disturb the next job', () => {
  const { typer, children, states } = setup();
  typer.enqueue(job('one'));
  typer.stopAll();
  typer.enqueue(job('two'));
  assert.strictEqual(children.length, 2);
  children[0].emit('close', null);
  assert.strictEqual(children.length, 2);
  assert.strictEqual(typer.isBusy(), true);
  assert.deepStrictEqual(states, [true, false, true]);
  children[1].emit('close', 0);
  assert.deepStrictEqual(states, [true, false, true, false]);
});

test('stopAll when idle is a no-op', () => {
  const { typer, states } = setup();
  assert.doesNotThrow(() => typer.stopAll());
  assert.deepStrictEqual(states, []);
});

test('spawn error is logged and the queue moves on', () => {
  const { typer, children, states, logs } = setup();
  typer.enqueue(job('one'));
  typer.enqueue(job('two'));
  children[0].emit('error', new Error('spawn ENOENT'));
  assert.strictEqual(logs[0][0], 'ERROR');
  assert.strictEqual(children.length, 2);
  children[1].emit('close', 0);
  assert.deepStrictEqual(states, [true, false]);
});

test('close after error on the same child is handled once', () => {
  const { typer, children } = setup();
  typer.enqueue(job('one'));
  typer.enqueue(job('two'));
  typer.enqueue(job('three'));
  children[0].emit('error', new Error('boom'));
  children[0].emit('close', 1);
  assert.strictEqual(children.length, 2);
});

test('non-zero exit is logged with stderr text', () => {
  const { typer, children, logs } = setup();
  typer.enqueue(job('one'));
  children[0].stderr = undefined;
  children[0].emit('close', 2);
  assert.ok(logs.some((l) => l[0] === 'ERROR'));
});

test('stdin EPIPE does not throw', () => {
  const { typer, children } = setup();
  typer.enqueue(job('one'));
  assert.doesNotThrow(() => children[0].stdin.emit('error', new Error('write EPIPE')));
});

test('a spawn that throws synchronously is logged and the queue moves on', () => {
  const states = [];
  const logs = [];
  let calls = 0;
  const spawnFn = () => {
    calls++;
    if (calls === 1) {
      const err = new Error('spawn EPERM');
      err.code = 'EPERM';
      throw err;
    }
    const child = new EventEmitter();
    child.stdin = new EventEmitter();
    child.stdin.write = () => {};
    child.stdin.end = () => {};
    child.kill = () => {};
    return child;
  };
  const typer = createTyper({
    spawnFn, binPath: 'x', onTypingChange: (b) => states.push(b), log: (...a) => logs.push(a),
  });
  assert.doesNotThrow(() => {
    typer.enqueue({ message: 'one', args: [] });
    typer.enqueue({ message: 'two', args: [] });
  });
  assert.strictEqual(logs[0][0], 'ERROR');
  assert.strictEqual(calls, 2);
  assert.strictEqual(typer.isBusy(), true);
});

test('a throw with no queued jobs leaves state false', () => {
  const states = [];
  const typer = createTyper({
    spawnFn: () => { throw new Error('boom'); },
    binPath: 'x', onTypingChange: (b) => states.push(b), log: () => {},
  });
  typer.enqueue({ message: 'one', args: [] });
  assert.deepStrictEqual(states, [true, false]);
  assert.strictEqual(typer.isBusy(), false);
});

test('a child with no stdin is treated as a failed spawn', () => {
  const logs = [];
  const states = [];
  const spawnFn = () => { const c = new EventEmitter(); c.stdin = null; c.kill = () => {}; return c; };
  const typer = createTyper({
    spawnFn, binPath: 'x', onTypingChange: (b) => states.push(b), log: (...a) => logs.push(a),
  });
  assert.doesNotThrow(() => typer.enqueue({ message: 'one', args: [] }));
  assert.strictEqual(logs[0][0], 'ERROR');
  assert.deepStrictEqual(states, [true, false]);
});
