use uf_msp::MspDecodeError;
use uf_msp::MspFrame;
use uf_msp::commands::MSP_API_VERSION;
use uf_msp::commands::MSP_BOXIDS;
use uf_msp::commands::MSP_BOXNAMES;
use uf_msp::commands::MSP_MODE_RANGES;
use uf_msp::commands::MSP_MODE_RANGES_EXTRA;
use uf_msp::packets::MspBoxIdsRef;
use uf_msp::packets::MspBoxNamesRef;
use uf_msp::packets::MspModeRange;
use uf_msp::packets::MspModeRangeExtra;
use uf_msp::packets::MspModeRangesExtraRef;
use uf_msp::packets::MspModeRangesRef;

use super::support::FrameFixture;

#[test]
fn decodes_box_pages_in_matching_order() {
    let id_payload: &[u8] = &[0, 1, 40];
    let ids = FrameFixture::V1.wire(b'>', MSP_BOXIDS, id_payload);
    let names = FrameFixture::V1.wire(b'>', MSP_BOXNAMES, "ARM;ANGLE;Lumière;".as_bytes());
    let ids = MspBoxIdsRef::decode_frame(MspFrame::try_from(ids.as_slice()).unwrap())
        .unwrap()
        .unwrap();
    let names = MspBoxNamesRef::decode_frame(MspFrame::try_from(names.as_slice()).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(MspBoxIdsRef::from(id_payload), ids);
    assert!(ids.ids().iter().copied().zip(names.names()).eq([
        (0, "ARM"),
        (1, "ANGLE"),
        (40, "Lumière")
    ]));
    assert!(names.names().rev().eq(["Lumière", "ANGLE", "ARM"]));
}

#[test]
fn decodes_full_mode_tables_in_slot_order() {
    let mut ranges = [3, 1, 12, 24].repeat(39);
    ranges.extend([3, 2, 32, 48]);
    let mut extras = vec![40];
    extras.extend([3, 0, 0].repeat(39));
    extras.extend([3, 1, 7]);
    let ranges = FrameFixture::V1.wire(b'>', MSP_MODE_RANGES, &ranges);
    let extras = FrameFixture::V1.wire(b'>', MSP_MODE_RANGES_EXTRA, &extras);
    let ranges = MspModeRangesRef::decode_frame(MspFrame::try_from(ranges.as_slice()).unwrap())
        .unwrap()
        .unwrap();
    let extras =
        MspModeRangesExtraRef::decode_frame(MspFrame::try_from(extras.as_slice()).unwrap())
            .unwrap()
            .unwrap();

    let mut ranges = ranges.ranges();
    let mut extras = extras.ranges();
    assert_eq!(ranges.len(), 40);
    assert_eq!(extras.len(), 40);
    assert_eq!(
        ranges.next(),
        Some(MspModeRange {
            permanent_id: 3,
            aux_channel_index: 1,
            start_step: 12,
            end_step: 24,
        })
    );
    assert_eq!(
        ranges.next_back(),
        Some(MspModeRange {
            permanent_id: 3,
            aux_channel_index: 2,
            start_step: 32,
            end_step: 48,
        })
    );
    assert_eq!(
        extras.next(),
        Some(MspModeRangeExtra {
            permanent_id: 3,
            mode_logic: 0,
            linked_to: 0,
        })
    );
    assert_eq!(
        extras.next_back(),
        Some(MspModeRangeExtra {
            permanent_id: 3,
            mode_logic: 1,
            linked_to: 7,
        })
    );
}

#[test]
fn accepts_empty_pages_and_tables() {
    assert!(MspBoxIdsRef::from_bytes(&[]).ids().is_empty());
    assert_eq!(
        MspBoxNamesRef::try_from(&[][..]).unwrap().names().count(),
        0
    );
    assert_eq!(
        MspModeRangesRef::try_from(&[][..]).unwrap().ranges().len(),
        0
    );
    assert_eq!(
        MspModeRangesExtraRef::try_from(&[0][..])
            .unwrap()
            .ranges()
            .len(),
        0
    );
}

#[test]
fn rejects_malformed_mode_payloads() {
    assert_eq!(
        MspBoxNamesRef::try_from(&b"ARM;ANGLE"[..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_BOXNAMES
        })
    );
    assert_eq!(
        MspBoxNamesRef::try_from(&[0xff, b';'][..]),
        Err(MspDecodeError::InvalidUtf8 {
            command_id: MSP_BOXNAMES
        })
    );
    assert_eq!(
        MspModeRangesRef::try_from(&[1, 2, 3][..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_MODE_RANGES
        })
    );
    for (payload, required, actual) in [(&[][..], 1, 0), (&[2, 1, 0, 0][..], 7, 4)] {
        assert_eq!(
            MspModeRangesExtraRef::try_from(payload),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_MODE_RANGES_EXTRA,
                required,
                actual,
            })
        );
    }
    assert_eq!(
        MspModeRangesExtraRef::try_from(&[0, 1][..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_MODE_RANGES_EXTRA
        })
    );
}

#[test]
fn selects_only_matching_replies_and_remote_errors() {
    type Check = fn(MspFrame<'_>) -> Option<Result<(), MspDecodeError>>;
    let checks: [(u16, Check); 4] = [
        (MSP_BOXIDS, |f| {
            MspBoxIdsRef::decode_frame(f).map(|r| r.map(drop))
        }),
        (MSP_BOXNAMES, |f| {
            MspBoxNamesRef::decode_frame(f).map(|r| r.map(drop))
        }),
        (MSP_MODE_RANGES, |f| {
            MspModeRangesRef::decode_frame(f).map(|r| r.map(drop))
        }),
        (MSP_MODE_RANGES_EXTRA, |f| {
            MspModeRangesExtraRef::decode_frame(f).map(|r| r.map(drop))
        }),
    ];
    for (command_id, check) in checks {
        for (direction, command, expected) in [
            (b'<', command_id, None),
            (b'>', MSP_API_VERSION, None),
            (
                b'!',
                command_id,
                Some(Err(MspDecodeError::RemoteError { command_id })),
            ),
        ] {
            let bytes = FrameFixture::V1.wire(direction, command, &[]);
            assert_eq!(
                check(MspFrame::try_from(bytes.as_slice()).unwrap()),
                expected
            );
        }
    }
}
