use std::any::type_name;
use std::error::Error;
use std::io::ErrorKind;
use std::io::Read;
use std::io::Write;
use std::io::{self};
use std::time::Duration;
use std::time::Instant;

use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspDirection;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_CF_SERIAL_CONFIG;
use uf_msp::commands::MSP2_COMMON_SERIAL_CONFIG;
use uf_msp::packets::MspApiVersion;
use uf_msp::packets::MspFcVariant;
use uf_msp::packets::MspSerialConfigRef;
use uf_msp::packets::MspSerialPortConfig;
use uf_msp::write_request_to_buffer;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Client<T> {
    port: T,
    parser: MspParser<1024>,
    timeout: Duration,
}

enum QueryError {
    NoReply,
    Rejected,
    Io(io::Error),
}

impl QueryError {
    fn into_io(self, name: &str) -> io::Error {
        match self {
            Self::NoReply => io::Error::new(ErrorKind::TimedOut, format!("No reply to {name}")),
            Self::Rejected => io::Error::new(
                ErrorKind::Unsupported,
                format!("Controller rejected {name}"),
            ),
            Self::Io(error) => error,
        }
    }
}

impl<T: Read + Write> Client<T> {
    pub fn new(port: T, timeout: Duration) -> Self {
        Self {
            port,
            parser: MspParser::new(),
            timeout,
        }
    }

    pub fn identify(&mut self) -> Result<MspApiVersion> {
        let api = self.query()?;
        let variant: MspFcVariant = self.query()?;
        if variant.identifier != *b"BTFL" {
            let id = String::from_utf8_lossy(&variant.identifier);
            return Err(format!("Expected Betaflight (BTFL), got {id:?}").into());
        }
        Ok(api)
    }

    pub fn optional<P: MspPayload>(&mut self) -> Result<Option<P>> {
        match self.query() {
            Ok(res) => Ok(Some(res)),
            Err(e) if e.kind() == ErrorKind::Unsupported => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn query<P: MspPayload>(&mut self) -> io::Result<P> {
        let name = type_name::<P>().rsplit("::").next().unwrap_or("MSP");
        self.query_frame(MspVersion::V1, P::COMMAND_ID, name, P::decode_frame)
            .map_err(|error| error.into_io(name))
    }

    pub fn serial_config(&mut self) -> io::Result<Vec<MspSerialPortConfig>> {
        fn decode(
            frame: MspFrame<'_>,
        ) -> Option<std::result::Result<Vec<MspSerialPortConfig>, MspDecodeError>> {
            MspSerialConfigRef::decode_frame(frame)
                .map(|result| result.map(|config| config.ports().collect()))
        }

        const V2_NAME: &str = "MSP2_COMMON_SERIAL_CONFIG";
        const LEGACY_NAME: &str = "MSP_CF_SERIAL_CONFIG";
        match self.query_frame(MspVersion::V2, MSP2_COMMON_SERIAL_CONFIG, V2_NAME, decode) {
            Err(QueryError::NoReply | QueryError::Rejected) => self
                .query_frame(MspVersion::V1, MSP_CF_SERIAL_CONFIG, LEGACY_NAME, decode)
                .map_err(|error| error.into_io(LEGACY_NAME)),
            result => result.map_err(|error| error.into_io(V2_NAME)),
        }
    }

    fn query_frame<R>(
        &mut self,
        version: MspVersion,
        id: u16,
        name: &str,
        decode: impl Fn(MspFrame<'_>) -> Option<std::result::Result<R, MspDecodeError>>,
    ) -> std::result::Result<R, QueryError> {
        self.parser.reset();
        let mut req = [0; 16];
        let len = write_request_to_buffer(&mut req, version, 0, id)
            .map_err(|e| QueryError::Io(io::Error::new(ErrorKind::InvalidInput, e)))?;
        self.port.write_all(&req[..len]).map_err(|e| {
            QueryError::Io(io::Error::new(
                e.kind(),
                format!("Could not send {name}: {e}"),
            ))
        })?;

        let start = Instant::now();
        let mut buf = [0; 256];
        while start.elapsed() < self.timeout {
            let len = match self.port.read(&mut buf) {
                Ok(0) => {
                    return Err(QueryError::Io(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        format!("Serial port disconnected while reading {name}"),
                    )));
                }
                Ok(n) => n,
                Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::TimedOut) => {
                    continue;
                }
                Err(e) => {
                    return Err(QueryError::Io(io::Error::new(
                        e.kind(),
                        format!("Could not read {name}: {e}"),
                    )));
                }
            };

            let mut input = &buf[..len];
            while let Some(frame) = self.parser.next(&mut input) {
                if frame.version() != version
                    || frame.command_id() != id
                    || frame.direction() == MspDirection::Request
                {
                    continue;
                }
                let Some(result) = decode(frame) else {
                    continue;
                };
                return result.map_err(|error| match error {
                    MspDecodeError::RemoteError { .. } => QueryError::Rejected,
                    _ => QueryError::Io(io::Error::new(
                        ErrorKind::InvalidData,
                        format!("Invalid {name} response: {error}"),
                    )),
                });
            }
        }
        Err(QueryError::NoReply)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use uf_msp::write_raw_frame_to_buffer;

    use super::*;

    #[derive(Default)]
    struct TestPort {
        requests: Vec<Vec<u8>>,
        replies: VecDeque<Vec<u8>>,
        v2_read_times_out: bool,
        write_error: Option<ErrorKind>,
    }

    impl Read for TestPort {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.v2_read_times_out && self.requests.last().is_some_and(|r| r.starts_with(b"$X"))
            {
                std::thread::sleep(Duration::from_millis(1));
                return Err(ErrorKind::TimedOut.into());
            }
            let reply = self.replies.pop_front().expect("unexpected read");
            buffer[..reply.len()].copy_from_slice(&reply);
            Ok(reply.len())
        }
    }

    impl Write for TestPort {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.requests.push(buffer.to_vec());
            if let Some(kind) = self.write_error.take() {
                return Err(kind.into());
            }
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn reply(version: MspVersion, direction: MspDirection, id: u16, payload: &[u8]) -> Vec<u8> {
        let mut bytes = [0; 32];
        let len =
            write_raw_frame_to_buffer(&mut bytes, version, direction, 0, id, payload).unwrap();
        bytes[..len].to_vec()
    }

    #[test]
    fn serial_query_falls_back_after_mspv2_rejection() {
        let mut port = TestPort::default();
        port.replies.push_back(reply(
            MspVersion::V2,
            MspDirection::Error,
            MSP2_COMMON_SERIAL_CONFIG,
            &[],
        ));
        assert_serial_fallback(port);
    }

    #[test]
    fn serial_query_falls_back_after_mspv2_reply_timeout() {
        assert_serial_fallback(TestPort {
            v2_read_times_out: true,
            ..TestPort::default()
        });
    }

    fn assert_serial_fallback(mut port: TestPort) {
        port.replies.push_back(reply(
            MspVersion::V1,
            MspDirection::Response,
            MSP_CF_SERIAL_CONFIG,
            &[0, 0x40, 0, 5, 4, 0, 5],
        ));
        let mut client = Client::new(port, Duration::from_millis(50));
        let ports = client.serial_config().unwrap();
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].function_mask, 0x40);
        assert_eq!(client.port.requests.len(), 2);
        for (request, version, id) in [
            (
                &client.port.requests[0],
                MspVersion::V2,
                MSP2_COMMON_SERIAL_CONFIG,
            ),
            (
                &client.port.requests[1],
                MspVersion::V1,
                MSP_CF_SERIAL_CONFIG,
            ),
        ] {
            let frame = MspFrame::try_from(request.as_slice()).unwrap();
            assert_eq!(frame.version(), version);
            assert_eq!(frame.command_id(), id);
            assert_eq!(frame.direction(), MspDirection::Request);
            assert!(frame.payload().is_empty());
        }
    }

    #[test]
    fn serial_query_propagates_mspv2_write_timeout() {
        let port = TestPort {
            write_error: Some(ErrorKind::TimedOut),
            ..TestPort::default()
        };
        let mut client = Client::new(port, Duration::from_secs(1));
        let error = client.serial_config().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(
            error
                .to_string()
                .contains("Could not send MSP2_COMMON_SERIAL_CONFIG")
        );
        assert_eq!(client.port.requests.len(), 1);
    }

    #[test]
    fn serial_query_returns_mspv2_data_or_its_decode_error() {
        for (payload, expected) in [
            (&[1, 20, 1, 0, 2, 0, 5, 4, 0, 5][..], Ok(0x2_0001)),
            (&[1][..], Err(ErrorKind::InvalidData)),
        ] {
            let mut port = TestPort::default();
            port.replies.push_back(reply(
                MspVersion::V2,
                MspDirection::Response,
                MSP2_COMMON_SERIAL_CONFIG,
                payload,
            ));
            let mut client = Client::new(port, Duration::from_secs(1));
            assert_eq!(
                client
                    .serial_config()
                    .map(|ports| ports[0].function_mask)
                    .map_err(|err| err.kind()),
                expected,
            );
            assert_eq!(client.port.requests.len(), 1);
        }
    }
}
