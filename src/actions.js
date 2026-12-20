// Maps Touch Portal action payloads to typing jobs for the MessageKeyPress binary.

const DEFAULTS = { delay: 50, min: 30, max: 150 };
const MAX_DELAY = 5000;

// Escape sequences typed in a message. `\\X` types a literal `\X`; other backslashes are untouched.
// Add an entry here to support another escape.
const ESCAPES = { n: '\n' };
const ESCAPE_RE = new RegExp(`\\\\(\\\\)?([${Object.keys(ESCAPES).join('')}])`, 'g');

const unescapeNewlines = (message) =>
  message.replace(ESCAPE_RE, (match, escaped, key) => (escaped ? `\\${key}` : ESCAPES[key]));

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
      return { message: unescapeNewlines(String(getValue(data, 'message_keypress_data') ?? '')), args: [] };
    case 'message_keypress_type_message_delay':
      return {
        message: unescapeNewlines(String(getValue(data, 'message_keypress_delay_message') ?? '')),
        args: ['--delay', String(toMs(getValue(data, 'message_keypress_delay'), DEFAULTS.delay))],
      };
    case 'message_keypress_type_message_random':
      return {
        message: unescapeNewlines(String(getValue(data, 'message_keypress_random_message') ?? '')),
        args: [
          '--min', String(toMs(getValue(data, 'message_keypress_min'), DEFAULTS.min)),
          '--max', String(toMs(getValue(data, 'message_keypress_max'), DEFAULTS.max)),
        ],
      };
    default:
      return null;
  }
};

module.exports = { buildJob, DEFAULTS, MAX_DELAY, unescapeNewlines };
