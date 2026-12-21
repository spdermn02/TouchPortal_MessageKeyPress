// Maps Touch Portal action payloads to typing jobs for the MessageKeyPress binary.

const DEFAULTS = { delay: 50, min: 30, max: 150 };
const MAX_DELAY = 5000;

// Escapes typed in a message: `\n` is a newline; `\s` `\c` `\a` before it add Shift/Ctrl/Alt to that Enter.
// A modified Enter is one Private Use Area char, U+E000 + modifier mask, for the typing binary.
// `\\` before such a run types a literal backslash instead; any other backslash is untouched.
const MODIFIERS = { s: 1, c: 2, a: 4 };

// Reads `\<modifier>*\n` starting at j; returns { mask, end } or null if it isn't one.
const parseRun = (s, j) => {
  let mask = 0;
  while (s[j] === '\\' && s[j + 1] in MODIFIERS) {
    mask |= MODIFIERS[s[j + 1]];
    j += 2;
  }
  return s[j] === '\\' && s[j + 1] === 'n' ? { mask, end: j + 2 } : null;
};

const applyEscapes = (s) => {
  let out = '';
  let i = 0;
  while (i < s.length) {
    if (s[i] !== '\\') {
      out += s[i++];
    } else if (s[i + 1] === '\\' && parseRun(s, i + 1)) {
      out += `\\${s[i + 2]}`;
      i += 3;
    } else {
      const run = parseRun(s, i);
      if (run) {
        out += run.mask ? String.fromCharCode(0xe000 + run.mask) : '\n';
        i = run.end;
      } else {
        out += s[i++];
      }
    }
  }
  return out;
};

const getValue = (data, id) => {
  const entry = (data || []).find((d) => d.id === id);
  return entry ? entry.value : undefined;
};

// TP sends numbers as strings; anything blank, non-numeric or negative falls back to the default,
// and anything above MAX_DELAY is clamped so a typo can't make the plugin look hung.
const toMs = (value, fallback) => {
  const n = parseInt(value, 10);
  if (Number.isNaN(n) || n < 0) return fallback;
  return Math.min(n, MAX_DELAY);
};

const buildJob = (actionId, data) => {
  switch (actionId) {
    case 'message_keypress_type_message':
      return { message: applyEscapes(String(getValue(data, 'message_keypress_data') ?? '')), args: [] };
    case 'message_keypress_type_message_delay':
      return {
        message: applyEscapes(String(getValue(data, 'message_keypress_delay_message') ?? '')),
        args: ['--delay', String(toMs(getValue(data, 'message_keypress_delay'), DEFAULTS.delay))],
      };
    case 'message_keypress_type_message_random':
      return {
        message: applyEscapes(String(getValue(data, 'message_keypress_random_message') ?? '')),
        args: [
          '--min', String(toMs(getValue(data, 'message_keypress_min'), DEFAULTS.min)),
          '--max', String(toMs(getValue(data, 'message_keypress_max'), DEFAULTS.max)),
        ],
      };
    default:
      return null;
  }
};

module.exports = { buildJob, DEFAULTS, MAX_DELAY, applyEscapes };
