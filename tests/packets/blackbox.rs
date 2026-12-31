use uf_msp::MspDecodeError;
use uf_msp::MspFrame;
use uf_msp::commands::MSP_BLACKBOX_CONFIG;
use uf_msp::commands::MSP_DATAFLASH_READ;
use uf_msp::commands::MSP_DATAFLASH_SUMMARY;
use uf_msp::commands::MSP_SDCARD_SUMMARY;
use uf_msp::packets::MspBlackboxConfig;
use uf_msp::packets::MspBlackboxConfigTail;
use uf_msp::packets::MspDataflashReadReplyFormat;
use uf_msp::packets::MspDataflashReadReplyRef;
use uf_msp::packets::MspDataflashReadRequest;
use uf_msp::packets::MspDataflashSummary;
use uf_msp::packets::MspRequest;
use uf_msp::packets::MspSdCardSummary;

use super::support::VERSIONS;
use super::support::assert_packets_roundtrip;
use super::support::wire;

const BLACKBOX: [u8; 11] = [0x81, 1, 1, 4, 0x20, 0, 2, 0x04, 0x03, 0x02, 0x01];
const DATAFLASH: [u8; 13] = [0x83, 0x80, 0, 0, 0, 0, 0, 0x80, 0, 0x34, 0x12, 0, 0];
const SDCARD: [u8; 11] = [0x81, 4, 0, 0, 0xC0, 0x76, 0, 0, 0, 0x80, 0];

#[test]
fn blackbox_config_layouts_roundtrip() {
    let mut config = MspBlackboxConfig {
        flags: 0x81,
        device: 1,
        rate_num: 1,
        rate_denom: 4,
        p_ratio: 32,
        tail: None,
    };
    assert!(config.is_supported());
    assert!(
        !MspBlackboxConfig {
            flags: 0x80,
            ..config
        }
        .is_supported()
    );
    assert_packets_roundtrip!(&[(config, BLACKBOX[..6])]);

    config.tail = Some(MspBlackboxConfigTail {
        sample_rate: 2,
        fields_disabled_mask: None,
    });
    assert_packets_roundtrip!(&[(config, BLACKBOX[..7])]);

    config.tail = Some(MspBlackboxConfigTail {
        sample_rate: 2,
        fields_disabled_mask: Some(0x0102_0304),
    });
    assert_packets_roundtrip!(&[(config, BLACKBOX)]);
}

#[test]
fn storage_summaries_roundtrip() {
    let flash = MspDataflashSummary {
        flags: 0x83,
        sector_count: 128,
        total_size_bytes: 8_388_608,
        used_size_bytes: 0x1234,
    };
    let card = MspSdCardSummary {
        flags: 0x81,
        state: 4,
        last_error: 0,
        free_space_kib: 0x0076_C000,
        total_space_kib: 8_388_608,
    };
    assert!(flash.is_supported() && flash.is_ready());
    assert!(card.is_supported() && card.is_ready());
    assert!(
        !MspSdCardSummary {
            flags: 0x80,
            ..card
        }
        .is_supported()
    );
    assert!(!MspSdCardSummary { state: 3, ..card }.is_ready());
    assert!(MspDataflashSummary { flags: 2, ..flash }.is_supported());
    assert!(!MspDataflashSummary { flags: 2, ..flash }.is_ready());
    assert!(!MspDataflashSummary { flags: 1, ..flash }.is_supported());
    assert_packets_roundtrip!(&[(flash, DATAFLASH), (card, SDCARD)]);
}

#[test]
fn blackbox_and_storage_queries_are_empty_requests() {
    assert_packets_roundtrip!(&[
        (MspRequest::<MSP_BLACKBOX_CONFIG>, []),
        (MspRequest::<MSP_DATAFLASH_SUMMARY>, []),
        (MspRequest::<MSP_SDCARD_SUMMARY>, []),
    ]);
}

#[test]
fn rejects_truncated_replies() {
    for (actual, required) in [(5, 6), (8, 11), (9, 11), (10, 11)] {
        assert_eq!(
            MspBlackboxConfig::try_from(&BLACKBOX[..actual]),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_BLACKBOX_CONFIG,
                required,
                actual,
            })
        );
    }
    assert_eq!(
        MspDataflashSummary::try_from(&DATAFLASH[..12]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_DATAFLASH_SUMMARY,
            required: 13,
            actual: 12,
        })
    );
    assert_eq!(
        MspSdCardSummary::try_from(&SDCARD[..10]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_SDCARD_SUMMARY,
            required: 11,
            actual: 10,
        })
    );
}

#[test]
fn decodes_known_prefixes_of_extended_replies() {
    assert_eq!(
        MspBlackboxConfig::try_from([BLACKBOX.as_slice(), &[0xFE]].concat().as_slice()).unwrap(),
        MspBlackboxConfig::try_from(BLACKBOX.as_slice()).unwrap()
    );
    assert_eq!(
        MspDataflashSummary::try_from([DATAFLASH.as_slice(), &[0xFE]].concat().as_slice()).unwrap(),
        MspDataflashSummary::try_from(DATAFLASH.as_slice()).unwrap()
    );
    assert_eq!(
        MspSdCardSummary::try_from([SDCARD.as_slice(), &[0xFE]].concat().as_slice()).unwrap(),
        MspSdCardSummary::try_from(SDCARD.as_slice()).unwrap()
    );
}

#[test]
fn dataflash_read_request_layouts_roundtrip() {
    let address = 0x1234_5678;
    assert_packets_roundtrip!(&[
        (
            MspDataflashReadRequest::DefaultLength { address },
            [0x78, 0x56, 0x34, 0x12],
        ),
        (
            MspDataflashReadRequest::WithLength {
                address,
                length: 512
            },
            [0x78, 0x56, 0x34, 0x12, 0, 2],
        ),
        (
            MspDataflashReadRequest::WithCompressionFlag {
                address,
                length: 512,
                allow_compression: false,
            },
            [0x78, 0x56, 0x34, 0x12, 0, 2, 0],
        ),
        (
            MspDataflashReadRequest::WithCompressionFlag {
                address,
                length: 512,
                allow_compression: true,
            },
            [0x78, 0x56, 0x34, 0x12, 0, 2, 1],
        ),
    ]);
    let truncated_address = [0; 3];
    for actual in 0..=truncated_address.len() {
        assert_eq!(
            MspDataflashReadRequest::try_from(&truncated_address[..actual]),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_DATAFLASH_READ,
                required: 4,
                actual,
            })
        );
    }
    assert_eq!(
        MspDataflashReadRequest::try_from(&[0; 5][..]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_DATAFLASH_READ,
            required: 6,
            actual: 5,
        })
    );
    assert_eq!(
        MspDataflashReadRequest::try_from(&[0; 8][..]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_DATAFLASH_READ,
        })
    );
}

#[test]
fn dataflash_read_request_accessors_preserve_optional_wire_fields() {
    let payload = [0x78, 0x56, 0x34, 0x12, 0, 2, 1];
    for (bytes, length, allow_compression) in [
        (&payload[..4], None, None),
        (&payload[..6], Some(512), None),
        (&payload[..], Some(512), Some(true)),
        (&[0x78, 0x56, 0x34, 0x12, 0, 2, 0], Some(512), Some(false)),
    ] {
        let request = MspDataflashReadRequest::try_from(bytes).unwrap();
        assert_eq!(request.address(), 0x1234_5678);
        assert_eq!(request.length(), length);
        assert_eq!(request.allow_compression(), allow_compression);
    }
}

#[test]
fn dataflash_read_borrows_chunks_in_the_selected_layout() {
    use MspDataflashReadReplyFormat::{AddressAndData, BetaflightExtended};

    let mut inav = vec![0x78, 0x56, 0x34, 0x12];
    let mut betaflight = vec![0x78, 0x56, 0x34, 0x12, 0, 1, 0];
    let data = [0xab; 256];
    inav.extend(data);
    betaflight.extend(data);

    for version in VERSIONS {
        for (format, payload, data_offset) in [
            (AddressAndData, &inav, 4),
            (BetaflightExtended, &betaflight, 7),
        ] {
            let bytes = wire(version, b'>', MSP_DATAFLASH_READ, payload);
            let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
            let reply = MspDataflashReadReplyRef::decode_frame(frame, format)
                .unwrap()
                .unwrap();
            assert_eq!(reply.address, 0x1234_5678);
            assert_eq!(reply.data(), data);
            assert!(core::ptr::eq(reply.data(), &frame.payload()[data_offset..]));
        }

        let bytes = wire(version, b'!', MSP_DATAFLASH_READ, &[]);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        assert_eq!(
            MspDataflashReadReplyRef::decode_frame(frame, AddressAndData),
            Some(Err(MspDecodeError::RemoteError {
                command_id: MSP_DATAFLASH_READ,
            }))
        );
        let bytes = wire(version, b'<', MSP_DATAFLASH_READ, &[0; 4]);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        assert_eq!(
            MspDataflashReadReplyRef::decode_frame(frame, AddressAndData),
            None
        );
        let bytes = wire(version, b'>', MSP_DATAFLASH_SUMMARY, &DATAFLASH);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        assert_eq!(
            MspDataflashReadReplyRef::decode_frame(frame, AddressAndData),
            None
        );
    }

    for (format, payload) in [
        (AddressAndData, &[0; 4][..]),
        (BetaflightExtended, &[0; 7][..]),
    ] {
        let reply = MspDataflashReadReplyRef::from_bytes(payload, format).unwrap();
        assert!(reply.data().is_empty());
    }
}

#[test]
fn dataflash_read_rejects_malformed_replies() {
    use MspDataflashReadReplyFormat::{AddressAndData, BetaflightExtended};

    let truncated_address = [0; 3];
    for actual in 0..=truncated_address.len() {
        assert_eq!(
            MspDataflashReadReplyRef::from_bytes(&truncated_address[..actual], AddressAndData),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_DATAFLASH_READ,
                required: 4,
                actual,
            })
        );
    }

    assert_eq!(
        MspDataflashReadReplyRef::from_bytes(&[0; 6], BetaflightExtended),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_DATAFLASH_READ,
            required: 7,
            actual: 6,
        })
    );
    assert_eq!(
        MspDataflashReadReplyRef::from_bytes(&[0, 0, 0, 0, 2, 0, 0, 0xaa], BetaflightExtended),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_DATAFLASH_READ,
            required: 9,
            actual: 8,
        })
    );
    for payload in [[0, 0, 0, 0, 1, 0, 1, 0xaa], [0, 0, 0, 0, 0, 0, 0, 0xaa]] {
        assert_eq!(
            MspDataflashReadReplyRef::from_bytes(&payload, BetaflightExtended),
            Err(MspDecodeError::InvalidPayload {
                command_id: MSP_DATAFLASH_READ,
            })
        );
    }
}

uf_msp::msp_packet_enum! {
    enum BlackboxPacket {
        Config(MspBlackboxConfig),
        Dataflash(MspDataflashSummary),
        Read(MspDataflashReadRequest),
        SdCard(MspSdCardSummary),
    }
}

const _: () = assert!(core::mem::size_of::<BlackboxPacket>() <= 64);
