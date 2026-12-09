#![forbid(unsafe_code)]

mod http_server;
mod native_session;
mod native_transport;

use agybridge_core::protocol::{MAX_REQUEST_BYTES, ToolRequest};
use agybridge_core::tools::ValidatedTool;
use serde_json::{Value, json};
use std::io::{self, Read, Write};

fn process_request(bytes: &[u8]) -> Value {
    let request = match ToolRequest::parse(bytes) {
        Ok(request) => request,
        Err(_) => {
            return json!({"version":1,"message_type":"tool_response","status":"rejected","error":"invalid_request"});
        }
    };
    let tool = match ValidatedTool::validate(&request) {
        Ok(tool) => tool,
        Err(_) => {
            return json!({"version":1,"message_type":"tool_response","request_id":request.request_id,"status":"rejected","error":"invalid_tool_request"});
        }
    };
    json!({"version":1,"message_type":"tool_response","request_id":request.request_id,"status":"completed","result":tool.evaluate(),"execution_mode":"local_pure_demo"})
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "serve") {
        let port: u16 = args.get(1).map(String::as_str).unwrap_or("3101").parse()?;
        if port == 0 || args.len() > 2 {
            return Err("invalid server arguments".into());
        }
        return http_server::serve(port).await;
    }
    if args.len() == 1 && args[0] == "native-demo" {
        tokio::task::spawn_blocking(|| {
            native_transport::serve_frames(
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
                process_request,
            )
        })
        .await??;
        return Ok(());
    }
    if args.len() == 2 && args[0] == "native-persistent-demo" {
        let path = std::path::PathBuf::from(&args[1]);
        tokio::task::spawn_blocking(move || -> io::Result<()> {
            let mut session =
                native_session::NativeSession::create(&path).map_err(io::Error::other)?;
            native_transport::serve_frames(
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
                |bytes| session.handle(bytes),
            )
        })
        .await??;
        return Ok(());
    }
    if !args.is_empty() {
        return Err(
            "usage: agybridge-daemon [serve PORT | native-demo | native-persistent-demo DATABASE]"
                .into(),
        );
    }

    let response = tokio::task::spawn_blocking(|| -> io::Result<Value> {
        let mut input = Vec::new();
        io::stdin()
            .lock()
            .take((MAX_REQUEST_BYTES + 1) as u64)
            .read_to_end(&mut input)?;
        Ok(process_request(&input))
    })
    .await??;
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &response)?;
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(tool: &str, arguments: Value) -> Vec<u8> {
        serde_json::to_vec(&json!({"version":1,"message_type":"tool_request","request_id":"test-1","tool":tool,"schema_version":1,"arguments":arguments})).unwrap()
    }
    #[test]
    fn echo_roundtrip() {
        let response = process_request(&request("synthetic_echo", json!({"message":"hello"})));
        assert_eq!(response["status"], "completed");
        assert_eq!(response["request_id"], "test-1");
        assert_eq!(response["result"]["message"], "hello");
    }
    #[test]
    fn version_roundtrip() {
        let response = process_request(&request("system_version", json!({})));
        assert_eq!(response["result"]["version"], agybridge_core::VERSION);
    }
    #[test]
    fn unregistered_tool_is_rejected() {
        let response = process_request(&request("run_command", json!({})));
        assert_eq!(response["status"], "rejected");
        assert!(response.get("result").is_none());
    }
    #[test]
    fn malformed_request_is_rejected() {
        assert_eq!(process_request(b"not-json")["status"], "rejected");
    }
    #[test]
    fn oversized_request_is_rejected() {
        assert_eq!(
            process_request(&vec![0; MAX_REQUEST_BYTES + 1])["status"],
            "rejected"
        );
    }
    #[test]
    fn extra_arguments_are_rejected() {
        assert_eq!(
            process_request(&request(
                "synthetic_echo",
                json!({"message":"hello","extra":true})
            ))["status"],
            "rejected"
        );
    }
}
