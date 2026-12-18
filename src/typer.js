// Serial typing queue: runs one MessageKeyPress process at a time, with stop support.

const createTyper = ({ spawnFn, binPath, onTypingChange, log }) => {
  const queue = [];
  let active = null; // the child currently typing, or null
  let typing = false;

  const setTyping = (value) => {
    if (typing === value) return;
    typing = value;
    onTypingChange(value);
  };

  const runNext = () => {
    const job = queue.shift();
    if (!job) {
      setTyping(false);
      return;
    }
    setTyping(true);

    let child;
    try {
      child = spawnFn(binPath, job.args, { windowsHide: true });
      if (!child || !child.stdin) throw new Error('process has no stdin');
    } catch (err) {
      // Some spawn failures (EPERM, AV blocks) throw instead of emitting 'error'.
      log('ERROR', `MessageKeyPress failed to start: ${err.message}`);
      if (child && child.kill) child.kill();
      runNext();
      return;
    }
    active = child;
    let finished = false;
    let stderr = '';

    // Events from a child that is no longer active (killed by stopAll) are ignored.
    const finish = () => {
      if (finished) return;
      finished = true;
      if (active !== child) return;
      active = null;
      runNext();
    };

    if (child.stderr) child.stderr.on('data', (chunk) => { stderr += chunk; });
    child.on('error', (err) => {
      log('ERROR', `MessageKeyPress failed to run: ${err.message}`);
      finish();
    });
    child.on('close', (code) => {
      if (code !== 0 && code !== null && !finished) {
        log('ERROR', `MessageKeyPress exited with code ${code}: ${stderr.trim()}`);
      }
      finish();
    });

    // The process may exit before reading stdin (bad args); don't crash on EPIPE.
    child.stdin.on('error', (err) => log('DEBUG', `stdin error: ${err.message}`));
    try {
      child.stdin.write(job.message);
      child.stdin.end();
    } catch (err) {
      log('ERROR', `Failed to send message to MessageKeyPress: ${err.message}`);
      child.kill();
      finish();
    }
  };

  const enqueue = (job) => {
    if (!job || !job.message) return;
    queue.push(job);
    if (!active) runNext();
  };

  const stopAll = () => {
    queue.length = 0;
    if (active) {
      const child = active;
      active = null;
      child.kill();
    }
    setTyping(false);
  };

  const isBusy = () => active !== null;

  return { enqueue, stopAll, isBusy };
};

module.exports = { createTyper };
