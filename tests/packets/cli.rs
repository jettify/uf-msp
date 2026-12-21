use uf_msp::MspDecodeError;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP2_CLI_COMMAND;
use uf_msp::commands::MSP2_CLI_SETTING;
use uf_msp::commands::MSP2_CLI_SETTING_INFO;
use uf_msp::packets::MspCliCommandRef;
use uf_msp::packets::MspCliCommandRequest;
use uf_msp::packets::MspCliSettingInfoRef;
use uf_msp::packets::MspCliSettingInfoRequest;
use uf_msp::packets::MspCliSettingRef;
use uf_msp::packets::MspCliSettingRequest;

use super::support::assert_packets_roundtrip;
use super::support::wire;

const VERSIONS: [MspVersion; 2] = [MspVersion::V2, MspVersion::V2OverV1];

#[test]
fn cli_requests_match_wire_layouts() {
    assert_packets_roundtrip!(
        &VERSIONS,
        &[
            (
                MspCliSettingRequest::new("gyro_lpf1_static_hz").unwrap(),
                *b"gyro_lpf1_static_hz"
            ),
            (
                MspCliSettingRequest::new("gyro_lpf1_static_hz = 250").unwrap(),
                *b"gyro_lpf1_static_hz = 250"
            ),
            (
                MspCliSettingInfoRequest::new("gyro_lpf1_static_hz", None).unwrap(),
                *b"gyro_lpf1_static_hz"
            ),
            (
                MspCliSettingInfoRequest::new("gyro_lpf1_static_hz", Some(0x1234)).unwrap(),
                *b"gyro_lpf1_static_hz\x00\x34\x12"
            ),
            (
                MspCliCommandRequest::new("status", None).unwrap(),
                *b"status"
            ),
            (
                MspCliCommandRequest::new("status", Some(0)).unwrap(),
                *b"status\x00\x00\x00"
            ),
            (
                MspCliCommandRequest::new("status", Some(0x0123)).unwrap(),
                *b"status\x00\x23\x01"
            ),
        ]
    );
}

#[test]
fn cli_requests_validate_text_size_and_offset_suffixes() {
    assert_eq!(
        MspCliSettingRequest::new(""),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_SETTING,
            required: 1,
            actual: 0
        })
    );
    assert_eq!(
        MspCliSettingRequest::new(&"x".repeat(193)),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP2_CLI_SETTING,
            capacity: 192,
            requested: 193
        })
    );
    assert_eq!(
        MspCliSettingRequest::new("name\0 = value"),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP2_CLI_SETTING
        })
    );
    assert_eq!(
        MspCliSettingRequest::try_from(&b"\xff"[..]),
        Err(MspDecodeError::InvalidUtf8 {
            command_id: MSP2_CLI_SETTING
        })
    );
    assert_eq!(
        MspCliCommandRequest::new("", None),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_COMMAND,
            required: 1,
            actual: 0
        })
    );
    assert_eq!(
        MspCliCommandRequest::new(&"x".repeat(128), None),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP2_CLI_COMMAND,
            capacity: 127,
            requested: 128
        })
    );
    assert_eq!(
        MspCliSettingInfoRequest::new(&"x".repeat(126), Some(1)),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP2_CLI_SETTING_INFO,
            capacity: 128,
            requested: 129
        })
    );
    assert_eq!(
        MspCliSettingInfoRequest::new(&"x".repeat(128), None)
            .unwrap()
            .payload_size(),
        128
    );
    assert_eq!(
        MspCliSettingInfoRequest::new(&"x".repeat(125), Some(1))
            .unwrap()
            .payload_size(),
        128
    );
    assert_eq!(
        MspCliCommandRequest::new(&"x".repeat(127), Some(1))
            .unwrap()
            .payload_size(),
        130
    );
    for payload in [
        &b"name\x00"[..],
        &b"name\x00\x01"[..],
        &b"name\x00\x01\x02\x03"[..],
    ] {
        assert_eq!(
            MspCliSettingInfoRequest::try_from(payload),
            Err(MspDecodeError::InvalidPayload {
                command_id: MSP2_CLI_SETTING_INFO
            })
        );
    }
    let empty_text_with_offset = &b"\x00\x00\x00"[..];
    assert_eq!(
        MspCliSettingInfoRequest::try_from(empty_text_with_offset),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_SETTING_INFO,
            required: 1,
            actual: 0
        })
    );
    assert_eq!(
        MspCliCommandRequest::try_from(empty_text_with_offset),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_COMMAND,
            required: 1,
            actual: 0
        })
    );
    assert_eq!(
        MspCliCommandRequest::new("status", Some(1))
            .unwrap()
            .to_bytes(&mut [0; 8]),
        Err(MspEncodeError::BufferTooSmall {
            required: 9,
            actual: 8
        })
    );
}

#[test]
fn cli_replies_borrow_setting_and_output_pages() {
    for version in VERSIONS {
        let reply = wire(
            version,
            b'>',
            MSP2_CLI_SETTING,
            b"gyro_lpf1_static_hz = 250",
        );
        let frame = MspFrame::try_from(reply.as_slice()).unwrap();
        let setting = MspCliSettingRef::decode_frame(frame).unwrap().unwrap();
        assert_eq!(setting.text(), "gyro_lpf1_static_hz = 250");
        assert_eq!(setting.text().as_ptr(), frame.payload().as_ptr());

        let reply = wire(
            version,
            b'>',
            MSP2_CLI_SETTING_INFO,
            b"\x23\x01type=uint16\n",
        );
        let frame = MspFrame::try_from(reply.as_slice()).unwrap();
        let info = MspCliSettingInfoRef::decode_frame(frame).unwrap().unwrap();
        assert_eq!(info.total_len, 0x0123);
        assert_eq!(info.page(), b"type=uint16\n");

        let reply = wire(version, b'>', MSP2_CLI_COMMAND, b"\x23\x01\x81abc\xc3");
        let frame = MspFrame::try_from(reply.as_slice()).unwrap();
        let output = MspCliCommandRef::decode_frame(frame).unwrap().unwrap();
        assert_eq!(output.total_len, 0x0123);
        assert_eq!(output.page(), b"abc\xc3");
        assert_eq!(output.flags, 0x81);
        assert!(output.is_truncated());
        assert!(!output.is_refused());
    }

    assert_eq!(MspCliSettingRef::try_from(&b""[..]).unwrap().text(), "");
    let refused = MspCliCommandRef::try_from(&b"\x00\x00\x02"[..]).unwrap();
    assert!(refused.is_refused());
    assert!(!refused.is_truncated());
    assert!(refused.page().is_empty());
}

#[test]
fn cli_reply_decoders_report_remote_and_payload_errors() {
    let request = wire(MspVersion::V2, b'<', MSP2_CLI_COMMAND, b"status");
    assert_eq!(
        MspCliCommandRef::decode_frame(MspFrame::try_from(request.as_slice()).unwrap()),
        None
    );

    let error = wire(MspVersion::V2, b'!', MSP2_CLI_COMMAND, b"");
    let frame = MspFrame::try_from(error.as_slice()).unwrap();
    assert_eq!(MspCliSettingRef::decode_frame(frame), None);
    assert_eq!(
        MspCliCommandRef::decode_frame(frame),
        Some(Err(MspDecodeError::RemoteError {
            command_id: MSP2_CLI_COMMAND
        }))
    );
    assert_eq!(
        MspCliSettingInfoRef::try_from(&b"\x01"[..]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_SETTING_INFO,
            required: 2,
            actual: 1
        })
    );
    assert_eq!(
        MspCliSettingInfoRef::try_from(&b"\x01\x00ab"[..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP2_CLI_SETTING_INFO
        })
    );
    assert_eq!(
        MspCliCommandRef::try_from(&b"\x00\x00"[..]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP2_CLI_COMMAND,
            required: 3,
            actual: 2
        })
    );
    assert_eq!(
        MspCliCommandRef::try_from(&b"\x00\x00\x00unexpected"[..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP2_CLI_COMMAND
        })
    );
}
