use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspDirection;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::packets::MspAck;
use uf_msp::packets::MspFcVariant;
use uf_msp::packets::MspName;
use uf_msp::packets::MspRc;
use uf_msp::packets::MspRequest;
use uf_msp::packets::MspSetName;
use uf_msp::packets::MspSetRawRc;
use uf_msp::write_packet_to_buffer;

use super::support::VERSIONS;
use super::support::assert_packet_roundtrip;
use super::support::assert_packets_roundtrip;
use super::support::wire;

#[test]
fn archetype_packets_roundtrip_across_all_versions_and_directions() {
    use uf_msp::commands::MSP_ACC_CALIBRATION;
    use uf_msp::commands::MSP_API_VERSION;
    use uf_msp::commands::MSP_EEPROM_WRITE;
    use uf_msp::commands::MSP_FC_VARIANT;
    use uf_msp::commands::MSP_FC_VERSION;
    use uf_msp::commands::MSP_NAME;
    use uf_msp::commands::MSP_RC;
    use uf_msp::commands::MSP_SET_NAME;
    use uf_msp::commands::MSP_SET_RAW_RC;
    use uf_msp::packets::MspApiVersion;
    use uf_msp::packets::MspFcVersion;
    use uf_msp::packets::MspRebootRequest;
    use uf_msp::packets::MspRebootResponse;

    assert_packets_roundtrip!(&[
        // 1. Out Fixed & Optional Trailing Telemetry
        (MspRequest::<MSP_API_VERSION>, []),
        (
            MspApiVersion {
                protocol_version: 0,
                api_version_major: 1,
                api_version_minor: 49,
            },
            [0, 1, 49],
        ),
        (MspRequest::<MSP_FC_VARIANT>, []),
        (
            MspFcVariant {
                identifier: *b"BTFL",
            },
            *b"BTFL",
        ),
        (MspRequest::<MSP_FC_VERSION>, []),
        (
            MspFcVersion {
                major: 4,
                minor: 6,
                patch: 0,
            },
            [4, 6, 0],
        ),
        // 2. Out Variable-Length Array & String
        (MspRequest::<MSP_NAME>, []),
        (MspName::new("uflight").unwrap(), *b"uflight"),
        (MspRequest::<MSP_RC>, []),
        (
            MspRc::new(&[1500, 1500, 1000, 1500]).unwrap(),
            [1500_u16, 1500, 1000, 1500]
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        ),
        // 3. In Setter & Action Trigger (`<` Request with payload/empty, `>` empty ACK)
        (MspSetName::new("race-quad").unwrap(), *b"race-quad"),
        (MspAck::<MSP_SET_NAME>, []),
        (
            MspSetRawRc::new(&[1000, 1200, 1400, 1600, 1800, 2000]).unwrap(),
            [1000_u16, 1200, 1400, 1600, 1800, 2000]
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        ),
        (MspAck::<MSP_SET_RAW_RC>, []),
        (MspRequest::<MSP_ACC_CALIBRATION>, []),
        (MspAck::<MSP_ACC_CALIBRATION>, []),
        (MspRequest::<MSP_EEPROM_WRITE>, []),
        (MspAck::<MSP_EEPROM_WRITE>, []),
        // 4. Parameterized Request -> Typed Response (`MSP_REBOOT`)
        (MspRebootRequest { mode: None }, []),
        (MspRebootRequest { mode: Some(2) }, [2]),
        (
            MspRebootResponse {
                mode: 0,
                msc_ready: None,
            },
            [0],
        ),
        (
            MspRebootResponse {
                mode: 2,
                msc_ready: Some(true),
            },
            [2, 1],
        ),
    ]);
}

#[test]
fn device_and_battery_profile_packets_roundtrip_on_supported_versions() {
    use uf_msp::commands::MSP_FEATURE_CONFIG;
    use uf_msp::commands::MSP_UID;
    use uf_msp::commands::MSP2_BATTERY_PROFILE;
    use uf_msp::packets::MspBatteryProfile;
    use uf_msp::packets::MspBatteryProfileRequest;
    use uf_msp::packets::MspFeatureConfig;
    use uf_msp::packets::MspUid;

    assert_packets_roundtrip!(
        &VERSIONS,
        &[
            (MspRequest::<MSP_UID>, []),
            (
                MspUid {
                    words: [0x1234_5678, 0x90ab_cdef, 0xfe01_0203],
                },
                [
                    0x78, 0x56, 0x34, 0x12, 0xef, 0xcd, 0xab, 0x90, 3, 2, 1, 0xfe,
                ],
            ),
            (MspRequest::<MSP_FEATURE_CONFIG>, []),
            (
                MspFeatureConfig {
                    enabled_features: 0x8004_0002,
                },
                [2, 0, 4, 0x80],
            ),
        ],
    );

    let active = MspBatteryProfileRequest {
        profile_index: None,
    };
    assert_eq!(
        write_packet_to_buffer(
            &mut [0; 32],
            MspVersion::V1,
            MspDirection::Request,
            0,
            &active
        ),
        Err(MspEncodeError::InvalidV1Command {
            command_id: MSP2_BATTERY_PROFILE,
        })
    );
    assert_packets_roundtrip!(
        &[MspVersion::V2, MspVersion::V2OverV1],
        &[
            (active, []),
            (
                MspBatteryProfileRequest {
                    profile_index: Some(0),
                },
                [0],
            ),
            (
                MspBatteryProfile {
                    profile_index: 2,
                    min_cell_centivolts: 330,
                    max_cell_centivolts: 430,
                    warning_cell_centivolts: 350,
                    full_cell_centivolts: 410,
                    capacity_mah: 1500,
                    forced_cell_count: 4,
                    consumption_warning_percent: 20,
                },
                [2, 0x4a, 1, 0xae, 1, 0x5e, 1, 0x9a, 1, 0xdc, 5, 4, 20],
            ),
        ],
    );
}

#[test]
fn board_info_decodes_legacy_and_modern_prefixes() {
    use uf_msp::commands::MSP_BOARD_INFO;
    use uf_msp::packets::MspBoardInfo;

    let modern = b"ABCD\x34\x12\x02\x01\x08STM32F7X\x00\x00";
    for payload in [b"ABCD\x34\x12".as_slice(), modern.as_slice()] {
        for version in VERSIONS {
            let bytes = wire(version, b'>', MSP_BOARD_INFO, payload);
            let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
            let board = MspBoardInfo::decode_frame(frame).unwrap().unwrap();
            assert_eq!(board.identifier, *b"ABCD");
            assert_eq!(board.hardware_revision, 0x1234);
            let has_target = payload.len() > 6;
            assert_eq!(board.board_type(), has_target.then_some(2));
            assert_eq!(board.target_capabilities(), has_target.then_some(1));
            assert_eq!(board.target_name(), has_target.then_some("STM32F7X"));
            let mut encoded = [0; 64];
            let len = write_packet_to_buffer(
                &mut encoded,
                version,
                frame.direction(),
                frame.flags(),
                &board,
            )
            .unwrap();
            assert_eq!(
                encoded.get(..len),
                Some(
                    wire(
                        version,
                        b'>',
                        MSP_BOARD_INFO,
                        payload.get(..board.payload_size()).unwrap()
                    )
                    .as_slice()
                )
            );
        }
    }

    assert!(matches!(
        MspBoardInfo::from_bytes(b"ABCD\x34\x12\x00\x00\x04AB"),
        Err(MspDecodeError::PayloadTooShort { .. })
    ));

    // Tiered constructors roundtrip all valid prefixes and reject overlong target names.
    let legacy = MspBoardInfo::new(*b"ABCD", 0x1234);
    let with_type = legacy.clone().with_board_type(2);
    let with_caps = legacy.clone().with_target_capabilities(2, 1);
    let with_name = legacy.clone().with_target_name(2, 1, "STM32F7X").unwrap();
    assert_packets_roundtrip!(&[
        (legacy.clone(), *b"ABCD\x34\x12"),
        (with_type, *b"ABCD\x34\x12\x02"),
        (with_caps, *b"ABCD\x34\x12\x02\x01"),
        (with_name, *b"ABCD\x34\x12\x02\x01\x08STM32F7X"),
    ]);
    assert_eq!(
        legacy.with_target_name(2, 1, &"X".repeat(41)),
        Err(uf_msp::CapacityError::new(40, 41))
    );
}

#[test]
fn rx_map_decodes_and_encodes_betaflight_input_indexes() {
    use uf_msp::commands::MSP_RX_MAP;
    use uf_msp::packets::MspRxMap;

    let input_indexes = [0, 1, 3, 2, 4, 5, 6, 7];
    assert_packets_roundtrip!(&[
        (MspRxMap { input_indexes }, input_indexes),
        (MspRequest::<MSP_RX_MAP>, []),
    ]);
    assert!(matches!(
        MspRxMap::from_bytes(input_indexes.get(..7).unwrap()),
        Err(MspDecodeError::PayloadTooShort { .. })
    ));
}

#[test]
fn variable_payloads_accept_native_views_up_to_their_capacity() {
    use uf_msp::CapacityError;
    use uf_msp::packets::MAX_CRAFT_NAME_LEN;
    use uf_msp::packets::MAX_FLIGHT_MODE_EXT_BYTES;
    use uf_msp::packets::MAX_RC_CHANNELS;
    use uf_msp::packets::MspStatusExtended;

    let name = "é".repeat(MAX_CRAFT_NAME_LEN / 2);
    let long_name = name.clone() + "x";
    let name_error = CapacityError {
        capacity: MAX_CRAFT_NAME_LEN,
        requested: MAX_CRAFT_NAME_LEN + 1,
    };
    assert_eq!(MspName::new("").unwrap().name(), "");
    assert_eq!(MspSetName::new("").unwrap().name(), "");
    assert_eq!(MspName::new(&name).unwrap().name(), name);
    assert_eq!(MspSetName::new(&name).unwrap().name(), name);
    assert_eq!(MspName::from_bytes(name.as_bytes()).unwrap().name(), name);
    assert_eq!(
        MspSetName::from_bytes(name.as_bytes()).unwrap().name(),
        name
    );
    assert_eq!(MspName::new(&long_name), Err(name_error));
    assert_eq!(MspSetName::new(&long_name), Err(name_error));

    let channels = [1500; MAX_RC_CHANNELS];
    let long_channels = [1500; MAX_RC_CHANNELS + 1];
    let channel_error = CapacityError {
        capacity: MAX_RC_CHANNELS,
        requested: MAX_RC_CHANNELS + 1,
    };
    assert_eq!(MspRc::new(&[]).unwrap().channels(), []);
    assert_eq!(MspSetRawRc::new(&[]).unwrap().channels(), []);
    assert_eq!(MspRc::new(&channels).unwrap().channels(), &channels);
    assert_eq!(MspSetRawRc::new(&channels).unwrap().channels(), &channels);
    assert_eq!(MspRc::new(&long_channels), Err(channel_error));
    assert_eq!(MspSetRawRc::new(&long_channels), Err(channel_error));

    let mut extended = MspStatusExtended::default();
    let flags = [0x5a; MAX_FLIGHT_MODE_EXT_BYTES];
    let long_flags = [0xff; MAX_FLIGHT_MODE_EXT_BYTES + 1];
    assert_eq!(extended.flight_mode_flags_ext(), []);
    extended.set_flight_mode_flags_ext(&flags).unwrap();
    assert_eq!(extended.flight_mode_flags_ext(), &flags);
    assert_eq!(
        extended.set_flight_mode_flags_ext(&long_flags),
        Err(CapacityError {
            capacity: MAX_FLIGHT_MODE_EXT_BYTES,
            requested: MAX_FLIGHT_MODE_EXT_BYTES + 1,
        })
    );
    assert_eq!(extended.flight_mode_flags_ext(), &flags);
    extended.set_flight_mode_flags_ext(&[]).unwrap();
    assert_eq!(extended.flight_mode_flags_ext(), []);
}

#[test]
fn variable_payload_decoding_checks() {
    use uf_msp::commands::MSP_NAME;
    use uf_msp::commands::MSP_RC;
    use uf_msp::commands::MSP_SET_NAME;
    use uf_msp::commands::MSP_SET_RAW_RC;

    // Verify MspFcVariant::as_str and invalid payload rejection for variable packets
    let variant = MspFcVariant::try_from(b"BTFL".as_slice()).unwrap();
    assert_eq!(variant.as_str(), Some("BTFL"));

    // Odd byte count in MSP_RC / MSP_SET_RAW_RC is rejected as InvalidPayload
    assert_eq!(
        MspRc::try_from([1_u8, 2, 3].as_slice()),
        Err(MspDecodeError::InvalidPayload { command_id: MSP_RC })
    );
    // > 18 channels (38 bytes) in MSP_SET_RAW_RC is rejected as CapacityExceeded
    assert_eq!(
        MspSetRawRc::try_from([0_u8; 38].as_slice()),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP_SET_RAW_RC,
            capacity: uf_msp::packets::MAX_RC_CHANNELS,
            requested: 19,
        })
    );
    // > 16 bytes in MSP_NAME / MSP_SET_NAME is rejected as CapacityExceeded
    assert_eq!(
        MspName::try_from(b"0123456789abcdefX".as_slice()),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP_NAME,
            capacity: uf_msp::packets::MAX_CRAFT_NAME_LEN,
            requested: 17,
        })
    );
    assert_eq!(
        MspSetName::try_from([0xff, 0xfe].as_slice()),
        Err(MspDecodeError::InvalidUtf8 {
            command_id: MSP_SET_NAME
        })
    );
}

#[test]
fn passthrough_handshake_and_payload_lengths() {
    use uf_msp::commands::MSP_SET_PASSTHROUGH;
    use uf_msp::packets::MspSetPassthroughRequest;
    use uf_msp::packets::MspSetPassthroughResponse;

    assert_packets_roundtrip!(&[
        (MspSetPassthroughRequest::EscFourWay, []),
        (
            MspSetPassthroughRequest::Mode {
                mode: 0xff,
                argument: 0,
            },
            [0xff, 0],
        ),
        (MspSetPassthroughResponse { value: 4 }, [4]),
    ]);

    assert_eq!(
        MspSetPassthroughRequest::from_bytes(&[0xff]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_SET_PASSTHROUGH,
            required: 2,
            actual: 1,
        })
    );
    assert_eq!(
        MspSetPassthroughRequest::from_bytes(&[0xff, 0, 0]),
        Ok(MspSetPassthroughRequest::Mode {
            mode: 0xff,
            argument: 0,
        })
    );
    assert_eq!(
        MspSetPassthroughResponse::from_bytes(&[]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_SET_PASSTHROUGH,
            required: 1,
            actual: 0,
        })
    );
    assert_eq!(
        MspSetPassthroughResponse::from_bytes(&[4, 0]),
        Ok(MspSetPassthroughResponse { value: 4 })
    );

    let mut bytes = wire(MspVersion::V1, b'<', MSP_SET_PASSTHROUGH, &[]);
    bytes.extend(wire(MspVersion::V1, b'>', MSP_SET_PASSTHROUGH, &[4]));
    let trailing = b".\x00\x01";
    bytes.extend_from_slice(trailing);
    let mut input = bytes.as_slice();
    let mut parser = MspParser::<16>::new();
    assert_eq!(
        parser
            .decode_matching::<MspSetPassthroughResponse>(&mut input)
            .next(),
        Some(Ok(MspSetPassthroughResponse { value: 4 }))
    );
    assert_eq!(input, trailing);
}

#[test]
fn vtx_packets_roundtrip_and_preserve_layouts() {
    use uf_msp::commands::MSP_SET_VTX_CONFIG;
    use uf_msp::commands::MSP_VTX_CONFIG;
    use uf_msp::packets::MspSetVtxConfig;
    use uf_msp::packets::MspSetVtxTail;
    use uf_msp::packets::MspVtxConfig;

    let settings = [32, 0, 3, 255, 2, 0x84, 0x16, 5, 1, 0x95, 0x16, 5, 8, 4, 1];
    for size in [2, 4, 5, 7, 11, 15] {
        let payload = settings.get(..size).unwrap();
        let request = MspSetVtxConfig::try_from(payload).unwrap();
        assert_eq!(request.frequency_or_channel, 32);
        assert_packet_roundtrip(&VERSIONS, &request, payload);
    }
    for size in [0, 1, 3, 6, 8, 9, 10, 12, 13, 14] {
        assert!(matches!(
            MspSetVtxConfig::try_from(settings.get(..size).unwrap()),
            Err(MspDecodeError::PayloadTooShort { .. })
        ));
    }
    let mut extended_settings = settings.to_vec();
    extended_settings.extend_from_slice(&[0xee, 0xff]);
    assert_eq!(
        MspSetVtxConfig::try_from(extended_settings.as_slice()).unwrap(),
        MspSetVtxConfig::try_from(settings.as_slice()).unwrap()
    );
    let mut bytes = wire(MspVersion::V2, b'<', 89, &[32, 0, 3, 255]);
    bytes.extend(wire(MspVersion::V2, b'>', 89, &[]));
    let mut input = bytes.as_slice();
    assert_eq!(
        MspParser::<32>::new()
            .decode_matching::<MspSetVtxConfig>(&mut input)
            .collect::<Vec<_>>(),
        [Ok(MspSetVtxConfig {
            frequency_or_channel: 32,
            tail: Some(MspSetVtxTail::Power {
                power: 3,
                pit_mode: 255,
            }),
        })]
    );

    let response = [
        3, 5, 1, 3, 0, 0x95, 0x16, 1, 2, 0x84, 0x16, 1, 5, 8, 4, 0xee,
    ];
    for size in (0..9).chain(10..=14) {
        assert!(matches!(
            MspVtxConfig::try_from(response.get(..size).unwrap()),
            Err(MspDecodeError::PayloadTooShort { .. })
        ));
    }
    let legacy = MspVtxConfig::try_from(response.get(..9).unwrap()).unwrap();
    let extended = MspVtxConfig::try_from(response.as_slice()).unwrap();
    assert_eq!(legacy.frequency_mhz, 5781);
    assert!(legacy.device_ready);
    assert_eq!(legacy.extension, None);
    assert_eq!(extended.extension.unwrap().table.channels, 8);
    assert_packets_roundtrip!(&[
        (MspRequest::<MSP_VTX_CONFIG>, []),
        (MspAck::<MSP_SET_VTX_CONFIG>, []),
        (legacy, response.get(..9).unwrap()),
        (extended, response.get(..15).unwrap()),
    ]);
}

#[test]
fn inav_vtx_reply_roundtrips_with_firmware_specific_fields() {
    use uf_msp::commands::MSP_VTX_CONFIG;
    use uf_msp::packets::MspInavVtxConfig;
    use uf_msp::packets::MspInavVtxDeviceConfig;
    use uf_msp::packets::MspVtxTableDimensions;

    let configured = MspInavVtxConfig::Configured(MspInavVtxDeviceConfig {
        device_type: 3,
        band: 5,
        channel: 1,
        power: 3,
        pit_mode: 0,
        device_ready: true,
        low_power_disarm: 2,
        table_available: true,
        table: MspVtxTableDimensions {
            bands: 5,
            channels: 8,
            power_levels: 4,
        },
        min_power_index: 1,
    });
    let payload = [3, 5, 1, 3, 0, 1, 2, 1, 5, 8, 4, 1];
    assert_packets_roundtrip!(&[(configured, payload), (MspInavVtxConfig::NoDevice, [0xff]),]);
    for actual in 0..payload.len() {
        assert_eq!(
            MspInavVtxConfig::try_from(&payload[..actual]),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_VTX_CONFIG,
                required: if actual == 0 { 1 } else { 12 },
                actual,
            })
        );
    }
    assert_eq!(
        MspInavVtxConfig::try_from(&[0xff, 0x00][..]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_VTX_CONFIG,
            required: 12,
            actual: 2,
        })
    );
    let betaflight = [3, 5, 1, 3, 0, 0x95, 0x16, 1, 2, 0x84, 0x16, 1, 5, 8, 4];
    assert!(matches!(
        MspInavVtxConfig::try_from(betaflight.as_slice()),
        Err(MspDecodeError::InvalidPayload { .. })
    ));
}

#[test]
fn backpack_packets_roundtrip_as_mspv2_requests() {
    use uf_msp::packets::MAX_BACKPACK_HEAD_TRACKING_CHANNELS;
    use uf_msp::packets::MspBackpackSetHeadTracking;
    use uf_msp::packets::MspBackpackSetPtr;
    use uf_msp::packets::MspBackpackSetRecordingState;

    assert_packets_roundtrip!(
        &[MspVersion::V2, MspVersion::V2OverV1],
        &[
            (MspBackpackSetHeadTracking { enabled: true }, [1]),
            (
                MspBackpackSetRecordingState {
                    recording: true,
                    delay_seconds: 300,
                },
                [1, 44, 1],
            ),
            (
                MspBackpackSetPtr::new(&[172, 0xffff, 1811]).unwrap(),
                [172, 0, 255, 255, 19, 7],
            ),
        ],
    );
    let channels = [0xffff; MAX_BACKPACK_HEAD_TRACKING_CHANNELS];
    assert_eq!(
        MspBackpackSetPtr::new(&channels).unwrap().channels(),
        channels
    );
    assert!(MspBackpackSetPtr::new(&[0; MAX_BACKPACK_HEAD_TRACKING_CHANNELS + 1]).is_err());
    assert!(matches!(
        MspBackpackSetPtr::from_bytes(&[1]),
        Err(MspDecodeError::InvalidPayload { command_id: 0x0383 })
    ));
    assert!(matches!(
        MspBackpackSetPtr::from_bytes(&[0; 34]),
        Err(MspDecodeError::CapacityExceeded {
            command_id: 0x0383,
            ..
        })
    ));
}
