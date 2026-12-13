use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspParser;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_ALTITUDE;
use uf_msp::commands::MSP_ATTITUDE;
use uf_msp::packets::MspAttitude;
use uf_msp::packets::MspRebootRequest;
use uf_msp::packets::MspRebootResponse;
use uf_msp::packets::MspRequest;

use super::support::VERSIONS;
use super::support::decode_chunks;
use super::support::wire;

#[test]
fn manual_decoding_with_question_mark() {
    fn decode<P: MspDecode>(
        parser: &mut MspParser<64>,
        input: &mut &[u8],
    ) -> uf_msp::Result<Option<P>> {
        let Some(frame) = parser.next(input) else {
            return Ok(None);
        };
        Ok(P::decode_frame(frame).transpose()?)
    }

    let mut parser = MspParser::<64>::new();
    let request = wire(MspVersion::V2, b'<', MSP_ATTITUDE, &[]);
    assert_eq!(
        decode(&mut parser, &mut request.as_slice()),
        Ok(Some(MspRequest::<MSP_ATTITUDE>))
    );
    let short = wire(MspVersion::V2, b'>', MSP_ATTITUDE, &[]);
    assert_eq!(
        decode::<MspAttitude>(&mut parser, &mut short.as_slice()),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_ATTITUDE,
            required: 6,
            actual: 0,
        }
        .into())
    );
}

#[test]
fn unrelated_commands_are_skipped_and_iteration_continues() {
    for version in VERSIONS {
        let mut stream = b"noise".to_vec();
        for direction in *b"<>!" {
            stream.extend(wire(version, direction, 42, &[]));
        }
        stream.extend(wire(version, b'<', MSP_ATTITUDE, &[]));
        let mut parser = MspParser::<64>::new();
        let mut input = stream.as_slice();
        let mut packets = parser.decode_matching::<MspRequest<MSP_ATTITUDE>>(&mut input);
        assert_eq!(packets.next(), Some(Ok(MspRequest::<MSP_ATTITUDE>)));
        assert_eq!(packets.next(), None);
        assert_eq!(packets.next(), None);
        assert_eq!(packets.next(), None);
    }
}

#[test]
fn early_drop_preserves_cursor_and_owned_payloads_survive_parser_reuse() {
    let attitude = MspAttitude {
        roll_decidegrees: 1,
        pitch_decidegrees: 2,
        yaw_degrees: 3,
    };
    let mut stream = wire(MspVersion::V2, b'>', MSP_ATTITUDE, &[1, 0, 2, 0, 3, 0]);
    let second = wire(MspVersion::V1, b'<', MSP_ALTITUDE, &[]);
    stream.extend_from_slice(&second);
    let mut parser = MspParser::<64>::new();
    let mut input = stream.as_slice();
    let owned = parser
        .decode_matching::<MspAttitude>(&mut input)
        .next()
        .unwrap();
    assert_eq!(input, second);
    let next = parser
        .decode_matching::<MspRequest<MSP_ALTITUDE>>(&mut input)
        .next();
    parser.reset();
    drop(stream);
    assert_eq!(owned, Ok(attitude));
    assert_eq!(next, Some(Ok(MspRequest::<MSP_ALTITUDE>)));
}

#[test]
fn decode_matching_single_payload_preserves_cursor_on_early_drop() {
    let request = wire(MspVersion::V1, b'<', MSP_ATTITUDE, &[]);
    let reply = wire(MspVersion::V1, b'>', MSP_ATTITUDE, &[1, 0, 2, 0, 3, 0]);
    let stream = [request.as_slice(), reply.as_slice(), reply.as_slice()].concat();
    let mut input = stream.as_slice();
    let mut parser = MspParser::<64>::new();

    let decoded = parser.decode_matching::<MspAttitude>(&mut input).next();
    assert_eq!(
        decoded,
        Some(Ok(MspAttitude {
            roll_decidegrees: 1,
            pitch_decidegrees: 2,
            yaw_degrees: 3,
        }))
    );
    assert_eq!(input, reply);
}

#[test]
fn iterator_drains_buffered_frames_recovered_from_corrupt_envelope() {
    let mut payload = wire(MspVersion::V2, b'<', MSP_ATTITUDE, &[]);
    payload.extend(wire(MspVersion::V1, b'<', MSP_ALTITUDE, &[]));
    let mut outer = wire(MspVersion::V2, b'>', 42, &payload);
    *outer.last_mut().unwrap() ^= 1;

    let mut parser = MspParser::<64>::new();
    let (mut head, mut input) = outer.split_at(4);
    assert!(parser.next(&mut head).is_none());
    assert_eq!(
        parser
            .decode_matching::<MspRequest<MSP_ATTITUDE>>(&mut input)
            .next(),
        Some(Ok(MspRequest::<MSP_ATTITUDE>))
    );
    // Recovery consumed the transport input, but the spill buffer holds another frame.
    assert!(input.is_empty());
    let mut packets = parser.decode_matching::<MspRequest<MSP_ALTITUDE>>(&mut input);
    assert_eq!(packets.next(), Some(Ok(MspRequest::<MSP_ALTITUDE>)));
    assert_eq!(packets.next(), None);
    assert_eq!(packets.next(), None);
}

uf_msp::msp_packet_enum! {
    #[derive(Debug, PartialEq, Eq)]
    pub enum SelectedPacket {
        RebootRequest(MspRebootRequest),
        RebootResponse(MspRebootResponse),
        Attitude(MspAttitude),
    }
}

#[test]
fn decode_matching_dispatches_shared_commands_and_continues_after_errors() {
    use uf_msp::commands::MSP_REBOOT;

    let version = MspVersion::V1;
    let stream = [
        wire(version, b'!', 200, &[]),
        wire(version, b'<', MSP_ATTITUDE, &[]),
        wire(version, b'<', MSP_REBOOT, &[0]),
        wire(version, b'>', MSP_REBOOT, &[]),
        wire(version, b'!', MSP_REBOOT, &[]),
        wire(version, b'>', MSP_REBOOT, &[0]),
        wire(version, b'>', MSP_ATTITUDE, &[1, 0, 2, 0, 3, 0]),
    ]
    .concat();

    let expected = [
        Ok(SelectedPacket::RebootRequest(MspRebootRequest {
            mode: Some(0),
        })),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_REBOOT,
            required: 1,
            actual: 0,
        }),
        Err(MspDecodeError::RemoteError {
            command_id: MSP_REBOOT,
        }),
        Ok(SelectedPacket::RebootResponse(MspRebootResponse {
            mode: 0,
            msc_ready: None,
        })),
        Ok(SelectedPacket::Attitude(MspAttitude {
            roll_decidegrees: 1,
            pitch_decidegrees: 2,
            yaw_degrees: 3,
        })),
    ];

    for split in 0..=stream.len() {
        let (first, second) = stream.split_at(split);
        assert_eq!(
            decode_chunks::<SelectedPacket, 64>([first, second]),
            expected
        );
    }
}
