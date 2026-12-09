use crate::protocol::{ProtocolError, ToolRequest};
use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedTool {
    SystemVersion,
    SyntheticEcho { message: String },
}

#[derive(Debug, Error)]
pub enum ToolError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("unknown tool")]
    UnknownTool,
    #[error("unsupported tool schema")]
    UnsupportedSchema,
    #[error("invalid tool arguments")]
    InvalidArguments,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoArguments {
    message: String,
}

impl ValidatedTool {
    pub fn validate(request: &ToolRequest) -> Result<Self, ToolError> {
        request.validate()?;
        if request.schema_version != 1 {
            return Err(ToolError::UnsupportedSchema);
        }
        match request.tool.as_str() {
            "system_version" if request.arguments.as_object().is_some_and(|m| m.is_empty()) => {
                Ok(Self::SystemVersion)
            }
            "system_version" => Err(ToolError::InvalidArguments),
            "synthetic_echo" => {
                let arguments: EchoArguments = serde_json::from_value(request.arguments.clone())
                    .map_err(|_| ToolError::InvalidArguments)?;
                if arguments.message.len() > 4096 {
                    return Err(ToolError::InvalidArguments);
                }
                Ok(Self::SyntheticEcho {
                    message: arguments.message,
                })
            }
            _ => Err(ToolError::UnknownTool),
        }
    }
    // Pure computation only: no filesystem, network or process effects.
    pub fn evaluate(&self) -> Value {
        match self {
            Self::SystemVersion => json!({"version":crate::VERSION}),
            Self::SyntheticEcho { message } => json!({"message":message}),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::RequestType;
    fn request(tool: &str, arguments: Value) -> ToolRequest {
        ToolRequest {
            version: 1,
            message_type: RequestType::ToolRequest,
            request_id: "r1".into(),
            tool: tool.into(),
            schema_version: 1,
            arguments,
        }
    }
    #[test]
    fn version_tool_is_pure() {
        assert_eq!(
            ValidatedTool::validate(&request("system_version", json!({})))
                .unwrap()
                .evaluate(),
            json!({"version":crate::VERSION})
        );
    }
    #[test]
    fn echo_validates_and_returns_message() {
        assert_eq!(
            ValidatedTool::validate(&request("synthetic_echo", json!({"message":"hello"})))
                .unwrap()
                .evaluate(),
            json!({"message":"hello"})
        );
    }
    #[test]
    fn unregistered_tools_are_rejected() {
        assert!(matches!(
            ValidatedTool::validate(&request("run_command", json!({}))),
            Err(ToolError::UnknownTool)
        ));
    }
    #[test]
    fn rejects_unknown_and_invalid_arguments() {
        for args in [
            json!({}),
            json!({"message":123}),
            json!({"message":"a","extra":true}),
            json!({"message":"x".repeat(4097)}),
        ] {
            assert!(ValidatedTool::validate(&request("synthetic_echo", args)).is_err());
        }
        assert!(
            ValidatedTool::validate(&request("system_version", json!({"extra":true}))).is_err()
        );
    }
    #[test]
    fn rejects_unknown_schema_version() {
        let mut r = request("system_version", json!({}));
        r.schema_version = 2;
        assert!(matches!(
            ValidatedTool::validate(&r),
            Err(ToolError::UnsupportedSchema)
        ));
    }
    #[test]
    fn protocol_rejects_nested_duplicates() {
        let raw=br#"{"version":1,"message_type":"tool_request","request_id":"r1","tool":"synthetic_echo","schema_version":1,"arguments":{"message":"a","message":"b"}}"#;
        assert!(ToolRequest::parse(raw).is_err());
    }
}
