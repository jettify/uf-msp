use rstest::rstest;
use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspDirection;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_ATTITUDE;
use uf_msp::packets::MspRequest;
use uf_msp::write_packet_to_buffer;
use uf_msp::write_raw_frame_to_buffer;
use uf_msp::write_request_to_buffer;

use super::support::FrameFixture;
use super::support::wire;

const DIRECTIONS: [(u8, MspDirection); 3] = [
    (b'<', MspDirection::Request),
    (b'>', MspDirection::Response),
    (b'!', MspDirection::Error),
];

#[rstest]
#[case::v1(FrameFixture::V1)]
#[case::v2(FrameFixture::V2)]
#[case::v2_over_v1(FrameFixture::V2_OVER_V1)]
fn writes_typed_packets_at_length_boundaries(#[case] fixture: FrameFixture) {
    for len in [0, 1, 248, 249, 254, 255, 256, 512] {
        let payload = VariablePayload::<MSP_ATTITUDE>(vec![0x5a; len]);
        for (dir_byte, direction) in DIRECTIONS {
            let expected = fixture.wire(dir_byte, MSP_ATTITUDE, &payload.0);
            let mut buf = vec![0; expected.len()];
            assert_eq!(
                write_packet_to_buffer(&mut buf, fixture.version, direction, 0xa5, &payload),
                Ok(expected.len()),
                "{direction:?} with {len} payload bytes"
            );
            assert_eq!(buf, expected, "{direction:?} with {len} payload bytes");
            let frame = MspFrame::try_from(buf.as_slice()).unwrap();
            assert_eq!(frame.version(), fixture.version);
            assert_eq!(frame.direction(), direction);
            assert_eq!(frame.command_id(), MSP_ATTITUDE);
            assert_eq!(
                VariablePayload::<MSP_ATTITUDE>::from_bytes(frame.payload()),
                Ok(VariablePayload(payload.0.clone()))
            );
        }
    }
}

#[rstest]
#[case::v1(FrameFixture::V1)]
#[case::v2(FrameFixture::V2)]
#[case::v2_over_v1(FrameFixture::V2_OVER_V1)]
fn writes_empty_requests(#[case] fixture: FrameFixture) {
    let expected = fixture.wire(b'<', MSP_ATTITUDE, &[]);
    let mut buf = vec![0; expected.len()];
    assert_eq!(
        write_request_to_buffer(&mut buf, fixture.version, 0xa5, MSP_ATTITUDE),
        Ok(expected.len())
    );
    assert_eq!(buf, expected);
}

#[rstest]
#[case::v1(FrameFixture::V1)]
#[case::v2(FrameFixture::V2)]
#[case::v2_over_v1(FrameFixture::V2_OVER_V1)]
fn writes_raw_frames_at_length_boundaries(#[case] fixture: FrameFixture) {
    for (dir_byte, direction) in DIRECTIONS {
        for len in [0, 1, 7, 255, 300] {
            let payload = vec![0x3c; len];
            let expected = fixture.wire(dir_byte, MSP_ATTITUDE, &payload);
            let mut buf = vec![0; expected.len()];
            assert_eq!(
                write_raw_frame_to_buffer(
                    &mut buf,
                    fixture.version,
                    direction,
                    0xa5,
                    MSP_ATTITUDE,
                    &payload,
                ),
                Ok(expected.len()),
                "{direction:?} with {len} payload bytes"
            );
            assert_eq!(buf, expected, "{direction:?} with {len} payload bytes");
        }
    }
}

#[rstest]
#[case::v1(FrameFixture::V1)]
#[case::v2(FrameFixture::V2)]
#[case::v2_over_v1(FrameFixture::V2_OVER_V1)]
fn frame_encoding_rejects_mismatched_payload_sizes(#[case] fixture: FrameFixture) {
    struct MiscountedPayload(usize);

    impl MspPayload for MiscountedPayload {
        const COMMAND_ID: u16 = MSP_ATTITUDE;
        const MIN_PAYLOAD_SIZE: usize = 2;

        fn from_bytes(_data: &[u8]) -> Result<Self, MspDecodeError> {
            Ok(Self(Self::MIN_PAYLOAD_SIZE))
        }

        fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
            buffer[0] = 0x11;
            Ok(self.0)
        }
    }

    for written in [1, 3] {
        let mut buffer = [0xee; 32];
        assert_eq!(
            write_packet_to_buffer(
                &mut buffer,
                fixture.version,
                MspDirection::Response,
                0,
                &MiscountedPayload(written),
            ),
            Err(MspEncodeError::PayloadSizeMismatch {
                expected: 2,
                written,
            })
        );
    }
}

#[test]
fn frame_encoding_validates_v1_commands_and_payload_limits() {
    struct OversizedPayload(usize);
    impl MspPayload for OversizedPayload {
        const COMMAND_ID: u16 = 108;
        const MIN_PAYLOAD_SIZE: usize = 0;

        fn payload_size(&self) -> usize {
            self.0
        }

        fn from_bytes(_data: &[u8]) -> Result<Self, MspDecodeError> {
            Ok(Self(0))
        }

        fn to_bytes(&self, _buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
            Ok(self.0)
        }
    }

    let mut buf = [0u8; 32];
    for command_id in [255_u16, 256, 0x3012] {
        assert_eq!(
            write_request_to_buffer(&mut buf, MspVersion::V1, 0, command_id),
            Err(MspEncodeError::InvalidV1Command { command_id })
        );
        for version in [MspVersion::V2, MspVersion::V2OverV1] {
            let expected = wire(version, b'<', command_id, &[]);
            let len = write_request_to_buffer(&mut buf, version, 0xa5, command_id).unwrap();
            assert_eq!(&buf[..len], expected.as_slice());
        }
    }

    let v2_cmd = VariablePayload::<0x3012>(vec![1, 2, 3]);
    assert_eq!(
        write_packet_to_buffer(&mut buf, MspVersion::V1, MspDirection::Response, 0, &v2_cmd),
        Err(MspEncodeError::InvalidV1Command { command_id: 0x3012 })
    );

    for version in [MspVersion::V1, MspVersion::V2] {
        assert_eq!(
            write_packet_to_buffer(
                &mut buf,
                version,
                MspDirection::Response,
                0,
                &OversizedPayload(65_536)
            ),
            Err(MspEncodeError::PayloadTooLarge {
                max: 65_535,
                actual: 65_536,
            })
        );
    }
    assert_eq!(
        write_packet_to_buffer(
            &mut buf,
            MspVersion::V2OverV1,
            MspDirection::Response,
            0,
            &OversizedPayload(65_530)
        ),
        Err(MspEncodeError::PayloadTooLarge {
            max: 65_529,
            actual: 65_530,
        })
    );
}

#[test]
fn oversized_split_frames_follow_existing_spill_rules() {
    use uf_msp::commands::MSP_ALTITUDE;

    let payload = [0; 64];
    let large = wire(MspVersion::V2, b'<', MSP_ATTITUDE, &payload);
    let mut parser = MspParser::<9>::new();
    // Contiguous frames need not fit the spill buffer.
    assert_eq!(
        parser.next(&mut large.as_slice()).unwrap().payload(),
        payload
    );

    let good = wire(MspVersion::V2, b'<', MSP_ALTITUDE, &[]);
    for split in 1..large.len() {
        parser.reset();
        let (mut first, second) = large.split_at(split);
        assert!(parser.next(&mut first).is_none());
        let mut tail = second.to_vec();
        tail.extend_from_slice(&good);
        let mut tail = tail.as_slice();
        let frame = parser.next(&mut tail).unwrap();
        assert_eq!(
            MspRequest::<MSP_ALTITUDE>::decode_frame(frame),
            Some(Ok(MspRequest::<MSP_ALTITUDE>))
        );
        assert!(parser.next(&mut tail).is_none());
    }
}

#[derive(Debug, PartialEq, Eq)]
struct VariablePayload<const CMD: u16>(Vec<u8>);

impl<const CMD: u16> MspPayload for VariablePayload<CMD> {
    const COMMAND_ID: u16 = CMD;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        self.0.len()
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        Ok(Self(data.to_vec()))
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let required = self.0.len();
        let actual = buffer.len();
        let dst = buffer
            .get_mut(..required)
            .ok_or(MspEncodeError::BufferTooSmall { required, actual })?;
        dst.copy_from_slice(&self.0);
        Ok(required)
    }
}
