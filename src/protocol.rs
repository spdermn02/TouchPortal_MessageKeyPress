//! Touch Portal wire protocol: one JSON object per line.

use crate::job::DataItem;

pub const PLUGIN_ID: &str = "TouchPortal_MessageKeyPress";

/// A message from Touch Portal, reduced to what the plugin acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Info,
    Action {
        action_id: String,
        data: Vec<DataItem>,
    },
    ClosePlugin {
        plugin_id: String,
    },
    Other,
}

/// Decode one line. Goes through `serde_json::Value` because Touch Portal sends `data` values as
/// strings, numbers, bools or null depending on the control type.
pub fn decode(line: &str) -> Result<Incoming, String> {
    let v: serde_json::Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let obj = v.as_object().ok_or("message is not a JSON object")?;
    let str_field = |k: &str| {
        obj.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    match obj.get("type").and_then(|t| t.as_str()) {
        Some("info") => Ok(Incoming::Info),
        Some("closePlugin") => Ok(Incoming::ClosePlugin {
            plugin_id: str_field("pluginId"),
        }),
        Some("action") => {
            let data = obj
                .get("data")
                .and_then(|d| d.as_array())
                .map(|items| items.iter().map(data_item).collect())
                .unwrap_or_default();
            Ok(Incoming::Action {
                action_id: str_field("actionId"),
                data,
            })
        }
        _ => Ok(Incoming::Other),
    }
}

fn data_item(item: &serde_json::Value) -> DataItem {
    use serde_json::Value;
    let id = item
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .to_string();
    let value = match item.get("value") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => Some(other.to_string()),
    };
    DataItem { id, value }
}

pub fn pair_line() -> String {
    format!("{{\"type\":\"pair\",\"id\":\"{PLUGIN_ID}\"}}\n")
}

pub fn state_line(typing: bool) -> String {
    format!(
        "{{\"type\":\"stateUpdate\",\"id\":\"message_keypress_typing\",\"value\":\"{typing}\"}}\n"
    )
}

/// Accumulates raw socket bytes and yields complete lines.
#[derive(Debug, Default)]
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed bytes; returns every complete line (without `\n` / `\r\n`). UTF-8 is decoded only after
    /// splitting, so a multi-byte character cut across reads survives.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let mut raw: Vec<u8> = self.buf.drain(..=pos).collect();
            raw.pop();
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            lines.push(String::from_utf8_lossy(&raw).into_owned());
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_action_with_mixed_values() {
        let m = decode(r#"{"type":"action","pluginId":"TouchPortal_MessageKeyPress","actionId":"message_keypress_type_message_delay","data":[{"id":"message_keypress_delay_message","value":"hi"},{"id":"message_keypress_delay","value":75},{"id":"x","value":null}]}"#).unwrap();
        assert_eq!(
            m,
            Incoming::Action {
                action_id: "message_keypress_type_message_delay".into(),
                data: vec![
                    DataItem {
                        id: "message_keypress_delay_message".into(),
                        value: Some("hi".into())
                    },
                    DataItem {
                        id: "message_keypress_delay".into(),
                        value: Some("75".into())
                    },
                    DataItem {
                        id: "x".into(),
                        value: None
                    },
                ]
            }
        );
    }

    #[test]
    fn action_without_data_has_empty_vec() {
        let m = decode(r#"{"type":"action","actionId":"message_keypress_stop"}"#).unwrap();
        assert_eq!(
            m,
            Incoming::Action {
                action_id: "message_keypress_stop".into(),
                data: vec![]
            }
        );
    }

    #[test]
    fn decodes_close_info_and_other() {
        assert_eq!(
            decode(r#"{"type":"closePlugin","pluginId":"TouchPortal_MessageKeyPress"}"#).unwrap(),
            Incoming::ClosePlugin {
                plugin_id: "TouchPortal_MessageKeyPress".into()
            }
        );
        assert_eq!(
            decode(r#"{"type":"info","tpVersionString":"4.0"}"#).unwrap(),
            Incoming::Info
        );
        for t in ["settings", "up", "broadcast", "listChange"] {
            assert_eq!(
                decode(&format!(r#"{{"type":"{t}"}}"#)).unwrap(),
                Incoming::Other
            );
        }
    }

    #[test]
    fn garbage_is_err() {
        assert!(decode("not json").is_err());
        assert!(decode("[1,2]").is_err());
    }

    #[test]
    fn encodes_pair_and_state() {
        assert_eq!(
            pair_line(),
            "{\"type\":\"pair\",\"id\":\"TouchPortal_MessageKeyPress\"}\n"
        );
        assert_eq!(
            state_line(true),
            "{\"type\":\"stateUpdate\",\"id\":\"message_keypress_typing\",\"value\":\"true\"}\n"
        );
        assert_eq!(
            state_line(false),
            "{\"type\":\"stateUpdate\",\"id\":\"message_keypress_typing\",\"value\":\"false\"}\n"
        );
    }

    #[test]
    fn line_buffer_joins_partial_lines() {
        let mut b = LineBuffer::new();
        assert_eq!(b.push(b"{\"a\""), Vec::<String>::new());
        assert_eq!(
            b.push(b":1}\n{\"b\":2}\n{\"c\""),
            vec!["{\"a\":1}".to_string(), "{\"b\":2}".to_string()]
        );
        assert_eq!(b.push(b":3}\r\n"), vec!["{\"c\":3}".to_string()]);
    }

    #[test]
    fn line_buffer_survives_utf8_split_across_reads() {
        let line = "{\"v\":\"héllo 👋\"}\n".as_bytes();
        let cut = line.iter().position(|&b| b == 0xF0).unwrap() + 2; // middle of the emoji
        let mut b = LineBuffer::new();
        assert!(b.push(&line[..cut]).is_empty());
        assert_eq!(
            b.push(&line[cut..]),
            vec!["{\"v\":\"héllo 👋\"}".to_string()]
        );
    }
}
