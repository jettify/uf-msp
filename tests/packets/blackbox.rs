use uf_msp::MspDecodeError;
use uf_msp::commands::MSP_BLACKBOX_CONFIG;
use uf_msp::commands::MSP_DATAFLASH_SUMMARY;
use uf_msp::commands::MSP_SDCARD_SUMMARY;
use uf_msp::packets::MspBlackboxConfig;
use uf_msp::packets::MspBlackboxConfigTail;
use uf_msp::packets::MspDataflashSummary;
use uf_msp::packets::MspRequest;
use uf_msp::packets::MspSdCardSummary;

use super::support::assert_packets_roundtrip;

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

uf_msp::msp_packet_enum! {
    enum BlackboxPacket {
        Config(MspBlackboxConfig),
        Dataflash(MspDataflashSummary),
        SdCard(MspSdCardSummary),
    }
}

const _: () = assert!(core::mem::size_of::<BlackboxPacket>() <= 64);
