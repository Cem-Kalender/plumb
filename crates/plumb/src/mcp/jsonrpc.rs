//! JSON-RPC 2.0 framing for the MCP server (002 research R1, contracts/mcp.md): one message per
//! line, UTF-8. Requests carry a string or number `id`; notifications have none and are never
//! answered. Batches (JSON arrays) are not part of MCP `2025-11-25` and are invalid requests.

use serde_json::{Map, Value, json};

/// Malformed JSON.
pub const PARSE_ERROR: i64 = -32700;
/// Valid JSON that is not a JSON-RPC request or notification.
pub const INVALID_REQUEST: i64 = -32600;
/// Unknown method (including `server/discover`, research R1).
pub const METHOD_NOT_FOUND: i64 = -32601;
/// Wrong or missing parameters.
pub const INVALID_PARAMS: i64 = -32602;

/// A JSON-RPC error object.
#[derive(Clone, Debug, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> RpcError {
        RpcError {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// `-32602` naming the offending parameter in `data.parameter`.
    pub fn invalid_params(parameter: &str, message: impl Into<String>) -> RpcError {
        RpcError {
            code: INVALID_PARAMS,
            message: message.into(),
            data: Some(json!({ "parameter": parameter })),
        }
    }

    fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("code".into(), json!(self.code));
        o.insert("message".into(), json!(self.message));
        if let Some(d) = &self.data {
            o.insert("data".into(), d.clone());
        }
        Value::Object(o)
    }
}

/// One incoming line, classified.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    Request {
        id: Value,
        method: String,
        params: Option<Value>,
    },
    Notification {
        method: String,
    },
    /// Answered with an error; `id` is `null` when the request's id could not be read.
    Invalid {
        id: Value,
        error: RpcError,
    },
}

/// Parse one line (without its `\n`).
pub fn parse(line: &[u8]) -> Incoming {
    let invalid = |id: Value, why: &str| Incoming::Invalid {
        id,
        error: RpcError::new(INVALID_REQUEST, format!("Invalid Request: {why}")),
    };
    let value: Value = match std::str::from_utf8(line)
        .ok()
        .and_then(|s| serde_json::from_str(s).ok())
    {
        Some(v) => v,
        None => {
            return Incoming::Invalid {
                id: Value::Null,
                error: RpcError::new(PARSE_ERROR, "Parse error: the line is not valid JSON"),
            };
        }
    };
    let Value::Object(mut o) = value else {
        return invalid(Value::Null, "a message must be a JSON object");
    };
    let id = match o.remove("id") {
        None => None,
        Some(id @ (Value::String(_) | Value::Number(_))) => Some(id),
        Some(_) => return invalid(Value::Null, "`id` must be a string or a number"),
    };
    if o.get("jsonrpc") != Some(&json!("2.0")) {
        return invalid(id.unwrap_or(Value::Null), "`jsonrpc` must be \"2.0\"");
    }
    let method = match o.remove("method") {
        Some(Value::String(m)) => m,
        _ => return invalid(id.unwrap_or(Value::Null), "`method` must be a string"),
    };
    match id {
        Some(id) => Incoming::Request {
            id,
            method,
            params: o.remove("params"),
        },
        None => Incoming::Notification { method },
    }
}

/// `{"jsonrpc":"2.0","id":…,"result":…}`, one line without `\n`.
pub fn response(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// `{"jsonrpc":"2.0","id":…,"error":{…}}`, one line without `\n`.
pub fn error_response(id: &Value, error: &RpcError) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": error.to_json()}).to_string()
}

/// A server notification without parameters.
pub fn notification(method: &str) -> String {
    json!({"jsonrpc": "2.0", "method": method}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_lines() {
        assert_eq!(
            parse(br#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#),
            Incoming::Request {
                id: json!(7),
                method: "ping".into(),
                params: None
            }
        );
        assert_eq!(
            parse(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            Incoming::Notification {
                method: "notifications/initialized".into()
            }
        );
        let Incoming::Invalid { id, error } = parse(b"{oops") else {
            panic!()
        };
        assert_eq!((id, error.code), (Value::Null, PARSE_ERROR));
        let Incoming::Invalid { error, .. } = parse(b"\xff\xfe") else {
            panic!()
        };
        assert_eq!(error.code, PARSE_ERROR);
        for bad in [
            &br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#[..],
            br#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
            br#"{"jsonrpc":"2.0","id":1,"method":3}"#,
            br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
        ] {
            let Incoming::Invalid { error, .. } = parse(bad) else {
                panic!("{}", String::from_utf8_lossy(bad))
            };
            assert_eq!(error.code, INVALID_REQUEST);
        }
    }

    #[test]
    fn serializes_in_field_order() {
        assert_eq!(
            response(&json!("a"), json!({})),
            r#"{"jsonrpc":"2.0","id":"a","result":{}}"#
        );
        assert_eq!(
            error_response(&json!(1), &RpcError::invalid_params("target", "m")),
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"m","data":{"parameter":"target"}}}"#
        );
        assert_eq!(
            notification("notifications/tools/list_changed"),
            r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#
        );
    }
}
