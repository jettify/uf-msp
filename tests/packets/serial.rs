use uf_msp::MspDecodeError;
use uf_msp::MspFrame;
use uf_msp::commands::MSP_API_VERSION;
use uf_msp::commands::MSP_CF_SERIAL_CONFIG;
use uf_msp::commands::MSP2_COMMON_SERIAL_CONFIG;
use uf_msp::packets::MspSerialConfigRef;
use uf_msp::packets::MspSerialPortConfig;

use super::support::FrameFixture;

#[test]
fn decodes_serial_port_tables_from_frames() {
    // Wire layouts from Betaflight 4.5.2 msp.c, MSP*_SERIAL_CONFIG cases.
    let legacy_record = [20, 0x41, 0x80, 5, 4, 0, 7];
    let v2_record = [20, 0x41, 0x80, 0x02, 0x80, 5, 4, 0, 7];

    let legacy_last = [0, 0x40, 0, 5, 4, 0, 7];
    let v2_last = [0, 0x40, 0, 0, 0, 5, 4, 0, 7];
    let mut legacy_payload = legacy_record.repeat(9);
    legacy_payload.extend(legacy_last);
    let mut v2_payload = vec![10];
    v2_payload.extend(v2_record.repeat(9));
    v2_payload.extend(v2_last);

    for (framing, command_id, payload, function_mask) in [
        (
            FrameFixture::V1,
            MSP_CF_SERIAL_CONFIG,
            &legacy_payload,
            0x8041,
        ),
        (
            FrameFixture::V2,
            MSP2_COMMON_SERIAL_CONFIG,
            &v2_payload,
            0x8002_8041,
        ),
        (
            FrameFixture::V2_OVER_V1,
            MSP2_COMMON_SERIAL_CONFIG,
            &v2_payload,
            0x8002_8041,
        ),
    ] {
        let bytes = framing.wire(b'>', command_id, payload);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        let config = MspSerialConfigRef::decode_frame(frame).unwrap().unwrap();
        assert_eq!(config.command_id(), command_id);
        let usb = MspSerialPortConfig {
            identifier: 20,
            function_mask,
            msp_baud_index: 5,
            gps_baud_index: 4,
            telemetry_baud_index: 0,
            blackbox_baud_index: 7,
        };
        let mut expected = vec![usb; 9];
        expected.push(MspSerialPortConfig {
            identifier: 0,
            function_mask: 0x40,
            ..usb
        });
        assert_eq!(config.ports().collect::<Vec<_>>(), expected);
        expected.reverse();
        assert_eq!(config.ports().rev().collect::<Vec<_>>(), expected);
    }
}

#[test]
fn validates_empty_tables_and_malformed_replies() {
    for (command_id, empty) in [
        (MSP_CF_SERIAL_CONFIG, &[][..]),
        (MSP2_COMMON_SERIAL_CONFIG, &[0][..]),
    ] {
        let table = MspSerialConfigRef::from_bytes(command_id, empty).unwrap();
        assert!(table.ports().next().is_none());
    }
    for (payload, expected) in [
        (
            &[0; 6][..],
            MspDecodeError::InvalidPayload {
                command_id: MSP_CF_SERIAL_CONFIG,
            },
        ),
        (
            &[][..],
            MspDecodeError::PayloadTooShort {
                command_id: MSP2_COMMON_SERIAL_CONFIG,
                required: 1,
                actual: 0,
            },
        ),
        (
            &[1][..],
            MspDecodeError::PayloadTooShort {
                command_id: MSP2_COMMON_SERIAL_CONFIG,
                required: 10,
                actual: 1,
            },
        ),
        (
            &[0, 0][..],
            MspDecodeError::InvalidPayload {
                command_id: MSP2_COMMON_SERIAL_CONFIG,
            },
        ),
        (
            &[][..],
            MspDecodeError::UnsupportedCommand {
                command_id: MSP_API_VERSION,
            },
        ),
    ] {
        assert_eq!(
            MspSerialConfigRef::from_bytes(expected.command_id(), payload),
            Err(expected),
        );
    }
}

#[test]
fn dispatch_selects_serial_config_responses_and_errors() {
    let unrelated = FrameFixture::V1.wire(b'>', MSP_API_VERSION, &[0, 1, 46]);
    let frame = MspFrame::try_from(unrelated.as_slice()).unwrap();
    assert_eq!(MspSerialConfigRef::decode_frame(frame), None);

    for (framing, command_id) in [
        (FrameFixture::V1, MSP_CF_SERIAL_CONFIG),
        (FrameFixture::V2, MSP2_COMMON_SERIAL_CONFIG),
    ] {
        let request = framing.wire(b'<', command_id, &[]);
        let frame = MspFrame::try_from(request.as_slice()).unwrap();
        assert_eq!(MspSerialConfigRef::decode_frame(frame), None);

        let error = framing.wire(b'!', command_id, &[]);
        let frame = MspFrame::try_from(error.as_slice()).unwrap();
        assert_eq!(
            MspSerialConfigRef::decode_frame(frame),
            Some(Err(MspDecodeError::RemoteError { command_id })),
        );
    }
}
