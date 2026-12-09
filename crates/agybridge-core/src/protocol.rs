use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_REQUEST_BYTES: usize = 256 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolRequest {
    pub version: u16,
    pub message_type: RequestType,
    pub request_id: String,
    pub tool: String,
    pub schema_version: u16,
    pub arguments: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestType {
    ToolRequest,
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("request exceeds size limit")]
    Oversized,
    #[error("invalid request encoding")]
    InvalidEncoding,
    #[error("unsupported protocol version")]
    UnsupportedVersion,
    #[error("invalid request field: {0}")]
    InvalidField(&'static str),
    #[error("argument complexity exceeds limit")]
    Complexity,
}

impl ToolRequest {
    pub fn parse(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(ProtocolError::Oversized);
        }
        let raw: crate::strict_json::StrictValue =
            serde_json::from_slice(bytes).map_err(|_| ProtocolError::InvalidEncoding)?;
        let request: Self =
            serde_json::from_value(raw.0).map_err(|_| ProtocolError::InvalidEncoding)?;
        request.validate()?;
        Ok(request)
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion);
        }
        if self.request_id.is_empty()
            || self.request_id.len() > 128
            || !self
                .request_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(ProtocolError::InvalidField("request_id"));
        }
        if self.tool.is_empty()
            || self.tool.len() > 96
            || !self.tool.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
            })
        {
            return Err(ProtocolError::InvalidField("tool"));
        }
        if self.schema_version == 0 {
            return Err(ProtocolError::InvalidField("schema_version"));
        }
        if !self.arguments.is_object() {
            return Err(ProtocolError::InvalidField("arguments"));
        }
        let mut nodes = 0;
        validate_value(&self.arguments, 0, &mut nodes)?;
        Ok(())
    }

    pub fn fingerprint(&self) -> Result<[u8; 32], ProtocolError> {
        self.validate()?;
        let semantic = serde_json::json!({"version":self.version,"message_type":self.message_type,"tool":self.tool,"schema_version":self.schema_version,"arguments":self.arguments});
        let canonical = canonicalize(&semantic);
        let bytes = serde_json::to_vec(&canonical).map_err(|_| ProtocolError::InvalidEncoding)?;
        let mut digest = Sha256::new();
        digest.update(b"agybridge-request-v1\0");
        digest.update(bytes);
        Ok(digest.finalize().into())
    }
}

fn validate_value(value: &Value, depth: usize, nodes: &mut usize) -> Result<(), ProtocolError> {
    *nodes += 1;
    if depth > MAX_DEPTH || *nodes > MAX_NODES {
        return Err(ProtocolError::Complexity);
    }
    match value {
        Value::Number(n) if !(n.is_i64() || n.is_u64()) => {
            return Err(ProtocolError::InvalidField("non-integer number"));
        }
        Value::Array(items) => {
            for item in items {
                validate_value(item, depth + 1, nodes)?;
            }
        }
        Value::Object(items) => {
            for item in items.values() {
                validate_value(item, depth + 1, nodes)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn canonicalize(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(canonicalize).collect()),
        Value::Object(items) => {
            let mut keys: Vec<_> = items.keys().collect();
            keys.sort_unstable();
            let mut result = serde_json::Map::new();
            for key in keys {
                result.insert(key.clone(), canonicalize(&items[key]));
            }
            Value::Object(result)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(arguments: Value) -> ToolRequest {
        ToolRequest {
            version: 1,
            message_type: RequestType::ToolRequest,
            request_id: "request-1".into(),
            tool: "synthetic_echo".into(),
            schema_version: 1,
            arguments,
        }
    }
    #[test]
    fn valid_request_roundtrip() {
        let original = request(serde_json::json!({"message":"hello"}));
        let bytes = serde_json::to_vec(&original).unwrap();
        assert_eq!(ToolRequest::parse(&bytes).unwrap(), original);
    }
    #[test]
    fn canonical_fingerprint_ignores_object_order_and_request_id() {
        let a = request(serde_json::from_str("{\"a\":1,\"b\":2}").unwrap());
        let mut b = request(serde_json::from_str("{\"b\":2,\"a\":1}").unwrap());
        b.request_id = "request-2".into();
        assert_eq!(a.fingerprint().unwrap(), b.fingerprint().unwrap());
    }
    #[test]
    fn changed_semantics_change_fingerprint() {
        let a = request(serde_json::json!({"value":1}));
        let b = request(serde_json::json!({"value":2}));
        assert_ne!(a.fingerprint().unwrap(), b.fingerprint().unwrap());
        let mut c = a.clone();
        c.schema_version = 2;
        assert_ne!(a.fingerprint().unwrap(), c.fingerprint().unwrap());
    }
    #[test]
    fn unknown_envelope_fields_rejected() {
        let mut value = serde_json::to_value(request(serde_json::json!({}))).unwrap();
        value["approved"] = Value::Bool(true);
        assert!(ToolRequest::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    #[test]
    fn malformed_and_oversized_requests_rejected() {
        assert!(ToolRequest::parse(b"invalid").is_err());
        assert!(matches!(
            ToolRequest::parse(&vec![0; MAX_REQUEST_BYTES + 1]),
            Err(ProtocolError::Oversized)
        ));
    }
    #[test]
    fn unsupported_version_rejected() {
        let mut a = request(serde_json::json!({}));
        a.version = 999;
        assert!(matches!(
            a.validate(),
            Err(ProtocolError::UnsupportedVersion)
        ));
    }
    #[test]
    fn argument_constraints_enforced() {
        assert!(request(serde_json::json!([])).validate().is_err());
        assert!(
            request(serde_json::json!({"value":1.5}))
                .validate()
                .is_err()
        );
        let mut nested = Value::Null;
        for _ in 0..40 {
            nested = Value::Array(vec![nested]);
        }
        assert!(
            request(serde_json::json!({"nested":nested}))
                .validate()
                .is_err()
        );
    }
}
