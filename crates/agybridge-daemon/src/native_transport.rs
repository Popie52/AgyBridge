use agybridge_core::protocol::MAX_REQUEST_BYTES;
use std::io::{self, Read, Write};

pub(crate) const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

pub(crate) fn read_frame(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0u8; 4];
    loop {
        match reader.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    reader.read_exact(&mut header[1..])?;
    let length = u32::from_ne_bytes(header) as usize;
    if length == 0 || length > MAX_REQUEST_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid native message length",
        ));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    Ok(Some(payload))
}

pub(crate) fn write_frame(writer: &mut impl Write, payload: &[u8]) -> io::Result<()> {
    if payload.is_empty() || payload.len() > MAX_RESPONSE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid native response length",
        ));
    }
    writer.write_all(&(payload.len() as u32).to_ne_bytes())?;
    writer.write_all(payload)?;
    writer.flush()
}

pub(crate) fn serve_frames(
    reader: &mut impl Read,
    writer: &mut impl Write,
    mut handler: impl FnMut(&[u8]) -> serde_json::Value,
) -> io::Result<()> {
    while let Some(request) = read_frame(reader)? {
        let response = serde_json::to_vec(&handler(&request)).map_err(io::Error::other)?;
        write_frame(writer, &response)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn empty_stream_is_clean_disconnect() {
        assert!(
            read_frame(&mut Cursor::new(Vec::<u8>::new()))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn frame_roundtrip() {
        let mut encoded = Vec::new();
        write_frame(&mut encoded, b"hello").unwrap();
        assert_eq!(
            read_frame(&mut Cursor::new(encoded)).unwrap().unwrap(),
            b"hello"
        );
    }

    #[test]
    fn truncated_header_is_rejected() {
        let error = read_frame(&mut Cursor::new(vec![1, 0])).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn truncated_payload_is_rejected() {
        let mut data = 8u32.to_ne_bytes().to_vec();
        data.extend_from_slice(b"short");
        assert_eq!(
            read_frame(&mut Cursor::new(data)).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn oversized_request_is_rejected_before_payload_read() {
        let data = ((MAX_REQUEST_BYTES + 1) as u32).to_ne_bytes();
        assert_eq!(
            read_frame(&mut Cursor::new(data)).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn zero_length_is_rejected() {
        assert!(read_frame(&mut Cursor::new(0u32.to_ne_bytes())).is_err());
    }

    #[test]
    fn oversized_response_is_rejected_without_writing() {
        let mut output = Vec::new();
        assert!(write_frame(&mut output, &vec![0; MAX_RESPONSE_BYTES + 1]).is_err());
        assert!(output.is_empty());
    }

    #[test]
    fn multiple_requests_preserve_response_order() {
        let mut input = Vec::new();
        write_frame(&mut input, b"first").unwrap();
        write_frame(&mut input, b"second").unwrap();
        let mut output = Vec::new();
        serve_frames(
            &mut Cursor::new(input),
            &mut output,
            |bytes| serde_json::json!({"message": String::from_utf8_lossy(bytes)}),
        )
        .unwrap();
        let mut output = Cursor::new(output);
        for expected in ["first", "second"] {
            let bytes = read_frame(&mut output).unwrap().unwrap();
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value["message"], expected);
        }
        assert!(read_frame(&mut output).unwrap().is_none());
    }
}
