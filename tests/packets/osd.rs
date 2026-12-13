use rstest::rstest;
use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_ATTITUDE;
use uf_msp::commands::MSP_DISPLAYPORT;
use uf_msp::commands::MSP_OSD_CANVAS;
use uf_msp::commands::MSP_OSD_CONFIG;
use uf_msp::commands::MSP_SET_OSD_CANVAS;
use uf_msp::commands::MSP_SET_OSD_CONFIG;
use uf_msp::packets::MspAck;
use uf_msp::packets::MspAltitude;
use uf_msp::packets::MspAttitude;
use uf_msp::packets::MspDisplayPort;
use uf_msp::packets::MspDisplayPortWriteString;
use uf_msp::packets::MspOsdCanvas;
use uf_msp::packets::MspOsdConfig;
use uf_msp::packets::MspOsdConfigTail;
use uf_msp::packets::MspRequest;
use uf_msp::packets::MspSetOsdCanvas;
use uf_msp::packets::MspSetOsdConfig;
use uf_msp::packets::MspSetOsdGeneralConfig;
use uf_msp::packets::MspSetOsdGeneralTail;
use uf_msp::write_packet_to_buffer;

use super::support::FrameFixture;
use super::support::VERSIONS;
use super::support::assert_packets_roundtrip;
use super::support::decode_chunks;
use super::support::wire;

#[test]
fn osd_config_replies_match_betaflight_layouts() {
    use uf_msp::packets::MspOsdConfigExtended;

    let response = [
        0x61, 3, 1, 20, 0x34, 0x12, 0, 2, 0x78, 0x56, // header
        0x12, 0x20, 0x34, 0x40, // two positions
        3, 0, 1, 0, // three statistic states
        2, 0x34, 0x12, 0x78, 0x56, // two timers
        0x34, 0x12, 20, 0x34, 0x12, 0x78, 0x56, // warning masks and count
        3, 2, 4, 24, 11, 70, 0, 0x9c, 0xff, // profiles, overlay, frame, alarms
    ];
    let mut config = MspOsdConfig::default();
    config.set_item_positions(&[0x2012, 0x4034]).unwrap();
    config.set_statistics(&[0, 1, 0]).unwrap();
    config.set_timers(&[0x1234, 0x5678]).unwrap();
    config.flags = 0x61;
    config.video_system = 3;
    config.units = 1;
    config.rssi_alarm = 20;
    config.capacity_alarm = 0x1234;
    config.altitude_alarm = 0x5678;
    config.enabled_warnings_low = 0x1234;
    config.extended = Some(MspOsdConfigExtended {
        warning_count: 20,
        enabled_warnings: 0x5678_1234,
        profile_count: 3,
        profile_index: 2,
        stick_overlay_mode: 4,
        tail: Some(MspOsdConfigTail::RssiDbmAlarm {
            camera_frame: [24, 11],
            link_quality_alarm: 70,
            rssi_dbm_alarm: -100,
        }),
    });
    let current = config.clone();
    config.extended.as_mut().unwrap().tail = Some(MspOsdConfigTail::LinkQualityAlarm {
        camera_frame: [24, 11],
        link_quality_alarm: 70,
    });
    let legacy = config;

    let (_, partial_alarm) = response.split_last().unwrap();
    assert_eq!(
        MspOsdConfig::try_from(partial_alarm),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_OSD_CONFIG,
            required: response.len(),
            actual: partial_alarm.len(),
        })
    );

    for version in VERSIONS {
        for (config, payload) in [
            (&current, &response[..]),
            (&legacy, &response[..response.len() - 2]),
        ] {
            let bytes = wire(version, b'>', MSP_OSD_CONFIG, payload);
            let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
            let decoded = MspOsdConfig::decode_frame(frame).unwrap();
            assert_eq!(decoded.as_ref(), Ok(config));
            let mut encoded = [0; 64];
            assert_eq!(
                write_packet_to_buffer(
                    &mut encoded,
                    frame.version(),
                    frame.direction(),
                    frame.flags(),
                    config
                ),
                Ok(bytes.len())
            );
            assert_eq!(&encoded[..bytes.len()], bytes.as_slice());
        }
    }
}

#[test]
fn osd_config_requests_and_ack_match_betaflight_layouts() {
    let general = MspSetOsdGeneralConfig {
        video_system: 3,
        units: 1,
        rssi_alarm: 20,
        capacity_alarm: 0x1234,
        altitude_alarm: 0x5678,
        tail: Some(MspSetOsdGeneralTail::Full {
            enabled_warnings_low: 0x1234,
            enabled_warnings: 0x5678_1234,
            profile_index: 2,
            stick_overlay_mode: 4,
            tail: Some(MspOsdConfigTail::RssiDbmAlarm {
                camera_frame: [24, 11],
                link_quality_alarm: 70,
                rssi_dbm_alarm: -100,
            }),
        }),
    };
    let request = [
        0xff, 3, 1, 20, 0x34, 0x12, 0, 0, 0x78, 0x56, // general settings
        0x34, 0x12, 0x34, 0x12, 0x78, 0x56, // warning masks with no count
        2, 4, 24, 11, 70, 0, 0x9c, 0xff,
    ];

    let (_, partial_alarm) = request.split_last().unwrap();
    assert_eq!(
        MspSetOsdConfig::try_from(partial_alarm),
        Ok(MspSetOsdConfig::General(MspSetOsdGeneralConfig {
            tail: Some(MspSetOsdGeneralTail::Full {
                enabled_warnings_low: 0x1234,
                enabled_warnings: 0x5678_1234,
                profile_index: 2,
                stick_overlay_mode: 4,
                tail: Some(MspOsdConfigTail::LinkQualityAlarm {
                    camera_frame: [24, 11],
                    link_quality_alarm: 70,
                }),
            }),
            ..general
        }))
    );

    assert_packets_roundtrip!(&[
        (MspRequest::<MSP_OSD_CONFIG>, []),
        (MspSetOsdConfig::General(general), request),
        (
            MspSetOsdConfig::General(MspSetOsdGeneralConfig {
                tail: Some(MspSetOsdGeneralTail::Warnings16 {
                    enabled_warnings_low: 0x1234,
                }),
                video_system: 3,
                units: 1,
                rssi_alarm: 20,
                capacity_alarm: 0x1234,
                altitude_alarm: 0x5678,
            }),
            request[..12],
        ),
        (
            MspSetOsdConfig::General(MspSetOsdGeneralConfig {
                tail: Some(MspSetOsdGeneralTail::Profile { profile_index: 2 }),
                video_system: 3,
                units: 1,
                rssi_alarm: 20,
                capacity_alarm: 0x1234,
                altitude_alarm: 0x5678,
            }),
            [0xff, 3, 1, 20, 0x34, 0x12, 0, 0, 0x78, 0x56, 2],
        ),
        (
            MspSetOsdConfig::General(MspSetOsdGeneralConfig {
                tail: Some(MspSetOsdGeneralTail::Warnings16Profile {
                    enabled_warnings_low: 0x1234,
                    profile_index: 2,
                    stick_overlay_mode: Some(4),
                }),
                video_system: 3,
                units: 1,
                rssi_alarm: 20,
                capacity_alarm: 0x1234,
                altitude_alarm: 0x5678,
            }),
            [
                0xff, 3, 1, 20, 0x34, 0x12, 0, 0, 0x78, 0x56, 0x34, 0x12, 2, 4
            ],
        ),
        (
            MspSetOsdConfig::Timer {
                index: 1,
                value: 0x1234,
            },
            [0xfe, 1, 0x34, 0x12],
        ),
        (
            MspSetOsdConfig::Item {
                index: 5,
                value: 0x4034,
                screen: None,
            },
            [5, 0x34, 0x40],
        ),
        (
            MspSetOsdConfig::Item {
                index: 5,
                value: 1,
                screen: Some(0),
            },
            [5, 1, 0, 0],
        ),
        (MspAck::<MSP_SET_OSD_CONFIG>, []),
    ]);
}

#[test]
fn osd_config_decodes_fragmented_jumbo_frames() {
    use uf_msp::CapacityError;
    use uf_msp::packets::MAX_OSD_ITEMS;
    use uf_msp::packets::MAX_OSD_STATS;
    use uf_msp::packets::MAX_OSD_TIMERS;

    let mut payload = vec![
        0x61,
        3,
        0,
        0,
        0,
        0,
        0,
        u8::try_from(MAX_OSD_ITEMS).unwrap(),
        0,
        0,
    ];
    for _ in 0..MAX_OSD_ITEMS {
        payload.extend([0xcd, 0xab]);
    }
    payload.push(u8::try_from(MAX_OSD_STATS).unwrap());
    payload.extend([1; MAX_OSD_STATS]);
    payload.extend([2, 0x34, 0x12, 0x78, 0x56, 0, 0]);

    let positions = [0xabcd; MAX_OSD_ITEMS];
    let statistics = [1; MAX_OSD_STATS];
    let timers = [0x1234, 0x5678];
    let mut config = MspOsdConfig::default();
    config.set_item_positions(&positions).unwrap();
    config.set_statistics(&statistics).unwrap();
    config.set_timers(&timers).unwrap();
    config.flags = 0x61;
    config.video_system = 3;
    assert_eq!(
        config.set_item_positions(&[0; MAX_OSD_ITEMS + 1]),
        Err(CapacityError::new(MAX_OSD_ITEMS, MAX_OSD_ITEMS + 1))
    );
    assert_eq!(
        config.set_statistics(&[0; MAX_OSD_STATS + 1]),
        Err(CapacityError::new(MAX_OSD_STATS, MAX_OSD_STATS + 1))
    );
    assert_eq!(
        config.set_timers(&[0; MAX_OSD_TIMERS + 1]),
        Err(CapacityError::new(MAX_OSD_TIMERS, MAX_OSD_TIMERS + 1))
    );
    assert_eq!(config.item_positions(), &positions);
    assert_eq!(config.statistics(), &statistics);
    assert_eq!(config.timers(), &timers);
    for version in VERSIONS {
        let bytes = wire(version, b'>', MSP_OSD_CONFIG, &payload);
        let mut stream = bytes.clone();
        stream.extend(wire(version, b'<', MSP_ATTITUDE, &[]));
        let mut parser = MspParser::<512>::new();
        let mut osd_replies = 0;
        let mut telemetry_requests = 0;
        for mut chunk in stream.chunks(13) {
            while let Some(frame) = parser.next(&mut chunk) {
                if let Some(result) = MspOsdConfig::decode_frame(frame) {
                    let decoded = result.unwrap();
                    assert_eq!(decoded, config);
                    let mut encoded = [0; 512];
                    assert_eq!(
                        write_packet_to_buffer(
                            &mut encoded,
                            frame.version(),
                            frame.direction(),
                            frame.flags(),
                            &decoded
                        ),
                        Ok(bytes.len())
                    );
                    assert_eq!(&encoded[..bytes.len()], bytes.as_slice());
                    osd_replies += 1;
                } else {
                    assert_eq!(
                        MspRequest::<MSP_ATTITUDE>::decode_frame(frame),
                        Some(Ok(MspRequest::<MSP_ATTITUDE>))
                    );
                    telemetry_requests += 1;
                }
            }
        }
        assert_eq!((osd_replies, telemetry_requests), (1, 1));
    }
}

#[test]
fn osd_config_rejects_truncated_and_unrepresentable_settings() {
    for (direction, command_id, expected) in [
        (b'<', MSP_OSD_CONFIG, None),
        (b'>', MSP_ATTITUDE, None),
        (
            b'!',
            MSP_OSD_CONFIG,
            Some(Err(MspDecodeError::RemoteError {
                command_id: MSP_OSD_CONFIG,
            })),
        ),
    ] {
        let bytes = wire(MspVersion::V1, direction, command_id, &[]);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        assert_eq!(MspOsdConfig::decode_frame(frame), expected);
    }

    let mut response = [0; 14];
    response[7] = 5;
    assert!(matches!(
        MspOsdConfig::try_from(response.as_slice()),
        Err(MspDecodeError::PayloadTooShort { command_id: 84, .. })
    ));
    for request in [&[0xfe, 0, 0][..], &[0xff, 0, 0][..]] {
        assert!(matches!(
            MspSetOsdConfig::try_from(request),
            Err(MspDecodeError::PayloadTooShort { command_id: 85, .. })
        ));
    }
    // Reserved item addresses (0xfe timer, 0xff general) are rejected on encode.
    for reserved in [0xfe, 0xff] {
        let bad_item = MspSetOsdConfig::Item {
            index: reserved,
            value: 0x1234,
            screen: None,
        };
        assert_eq!(
            bad_item.to_bytes(&mut []),
            Err(MspEncodeError::InvalidPayload { command_id: 85 })
        );
    }
}

#[test]
fn ardupilot_and_inav_osd_telemetry_layouts_roundtrip() {
    use uf_msp::packets::MspAnalog;
    use uf_msp::packets::MspBatteryState;
    use uf_msp::packets::MspRawGps;
    use uf_msp::packets::MspRawGpsDop;
    use uf_msp::packets::MspStatus;
    use uf_msp::packets::MspStatusExtended;

    // Sample values laid out as in ArduPilot's AP_MSP_Telem_Backend and INAV's fc_msp.
    let status = MspStatus {
        cycle_time_us: 0,
        i2c_error_count: 0,
        sensors: 0,
        flight_mode_flags: 1,
        current_pid_profile_index: 0,
        extended: None,
    };
    let mut ardu_status = status.clone();
    let mut status_fields = MspStatusExtended::default();
    status_fields.arming_disable_flags_count = 1;
    status_fields.arming_disable_flags = 1;
    ardu_status.extended = Some(status_fields);
    let status_bytes = vec![0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    let mut ardu_status_bytes = status_bytes.clone();
    ardu_status_bytes.extend([0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0]);

    let gps = MspRawGps {
        fix: 2,
        satellites: 12,
        latitude_e7: 123_456_789,
        longitude_e7: -100,
        altitude_m: 321,
        ground_speed_cm_s: 1000,
        ground_course_decidegrees: 1800,
        dop: None,
    };
    let mut inav_gps = gps;
    inav_gps.dop = Some(MspRawGpsDop {
        dop_centi: 125,
        extended: None,
    });
    let gps_bytes = vec![
        2, 12, 0x15, 0xcd, 0x5b, 7, 0x9c, 0xff, 0xff, 0xff, 0x41, 1, 0xe8, 3, 8, 7,
    ];
    let mut inav_gps_bytes = gps_bytes.clone();
    inav_gps_bytes.extend([125, 0]);

    let analog = MspAnalog {
        voltage_decivolts: 168,
        consumed_mah: 500,
        rssi: 900,
        current_centiamps: -100,
        voltage_centivolts: None,
    };
    let ardu_analog = MspAnalog {
        voltage_centivolts: Some(1680),
        ..analog
    };
    let analog_bytes = vec![168, 0xf4, 1, 0x84, 3, 0x9c, 0xff];
    let mut ardu_analog_bytes = analog_bytes.clone();
    ardu_analog_bytes.extend([0x90, 6]);
    assert_packets_roundtrip!(
        &[MspVersion::V1, MspVersion::V2],
        &[
            (status, status_bytes),
            (ardu_status, ardu_status_bytes),
            (gps, gps_bytes),
            (inav_gps, inav_gps_bytes),
            (
                MspAttitude {
                    roll_decidegrees: -120,
                    pitch_decidegrees: 45,
                    yaw_degrees: 270,
                },
                [0x88, 0xff, 45, 0, 14, 1],
            ),
            (
                MspAltitude {
                    altitude_cm: -125,
                    vario_cm_s: -30,
                },
                [0x83, 0xff, 0xff, 0xff, 0xe2, 0xff],
            ),
            (analog, analog_bytes),
            (ardu_analog, ardu_analog_bytes),
            (
                MspBatteryState {
                    cell_count: 4,
                    capacity_mah: 1500,
                    voltage_decivolts: 168,
                    consumed_mah: 500,
                    current_centiamps: -100,
                    state: 2,
                    voltage_centivolts: Some(1680),
                },
                [4, 0xdc, 5, 168, 0xf4, 1, 0x9c, 0xff, 2, 0x90, 6],
            ),
        ],
    );
}

#[test]
fn osd_telemetry_firmware_layouts_decode_with_explicit_selection() {
    use uf_msp::packets::MspAltitudeWithBarometer;
    use uf_msp::packets::MspPx4RawGps;
    use uf_msp::packets::MspPx4Status;

    uf_msp::msp_packet_enum! {
        #[derive(Debug, PartialEq)]
        enum Telemetry {
            Status(MspPx4Status),
            Gps(MspPx4RawGps),
            Altitude(MspAltitudeWithBarometer),
        }
    }

    let status = MspPx4Status {
        cycle_time_us: 0,
        i2c_error_count: 0,
        sensors: 0,
        flight_mode_flags: 1,
        current_pid_profile_index: 0,
        gyro_cycle_time: 500,
    };
    let gps = MspPx4RawGps {
        fix: 2,
        satellites: 12,
        latitude_e7: 123_456_789,
        longitude_e7: -100,
        altitude_cm: -125,
        speed_cm_s: 1000,
        ground_course_centidegrees: 27_000,
        hdop_centi: 0,
    };
    let altitude = MspAltitudeWithBarometer {
        altitude_cm: -125,
        vario_cm_s: -30,
        barometer_altitude_cm: -1000,
    };
    let status_bytes = [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xf4, 1];
    let gps_bytes = [
        2, 12, 0x15, 0xcd, 0x5b, 7, 0x9c, 0xff, 0xff, 0xff, 0x83, 0xff, 0xe8, 3, 0x78, 0x69, 0, 0,
    ];
    let altitude_bytes = [0x83, 0xff, 0xff, 0xff, 0xe2, 0xff, 0x18, 0xfc, 0xff, 0xff];
    let mut buf = [0; 18];
    assert_eq!(status.to_bytes(&mut buf), Ok(status_bytes.len()));
    assert_eq!(buf.get(..status_bytes.len()).unwrap(), status_bytes);
    assert_eq!(gps.to_bytes(&mut buf), Ok(gps_bytes.len()));
    assert_eq!(buf, gps_bytes);
    assert_eq!(altitude.to_bytes(&mut buf), Ok(altitude_bytes.len()));
    assert_eq!(buf.get(..altitude_bytes.len()).unwrap(), altitude_bytes);
    assert!(matches!(
        MspAltitudeWithBarometer::try_from(altitude_bytes.get(..6).unwrap()),
        Err(MspDecodeError::PayloadTooShort { required: 10, .. })
    ));
    assert_eq!(
        MspAltitude::try_from(altitude_bytes.as_slice())
            .unwrap()
            .altitude_cm,
        -125
    );

    let mut bytes = wire(MspVersion::V1, b'>', 101, &status_bytes);
    bytes.extend(wire(MspVersion::V1, b'>', 106, &gps_bytes));
    bytes.extend(wire(MspVersion::V1, b'>', 109, &altitude_bytes));
    let mut parser = MspParser::<32>::new();
    assert_eq!(
        parser
            .decode_matching::<Telemetry>(&mut bytes.as_slice())
            .collect::<Vec<_>>(),
        [
            Ok(Telemetry::Status(status)),
            Ok(Telemetry::Gps(gps)),
            Ok(Telemetry::Altitude(altitude))
        ]
    );
}

#[test]
fn displayport_operations_and_canvas_negotiation_roundtrip() {
    assert_packets_roundtrip!(&[
        (MspDisplayPort::Heartbeat, [0]),
        (MspDisplayPort::Release, [1]),
        (MspDisplayPort::ClearScreen, [2]),
        (
            MspDisplayPort::WriteString(
                MspDisplayPortWriteString::new(2, 9, 0x43, &[b'A', 0xf8]).unwrap(),
            ),
            [3, 2, 9, 0x43, b'A', 0xf8],
        ),
        (
            MspDisplayPort::WriteString(
                MspDisplayPortWriteString::new(2, 9, 0x43, &[b'A', 0xf8, 0]).unwrap(),
            ),
            [3, 2, 9, 0x43, b'A', 0xf8, 0],
        ),
        (MspDisplayPort::DrawScreen, [4]),
        (
            MspDisplayPort::SetOptions {
                font: 0,
                resolution: 3,
            },
            [5, 0, 3],
        ),
        (
            MspDisplayPort::SystemElement {
                row: 4,
                column: 9,
                element: 2,
            },
            [6, 4, 9, 2],
        ),
        (
            MspSetOsdCanvas {
                columns: 50,
                rows: 18,
            },
            [50, 18],
        ),
        (MspAck::<MSP_SET_OSD_CANVAS>, []),
        (MspRequest::<MSP_OSD_CANVAS>, []),
        (
            MspOsdCanvas {
                columns: 50,
                rows: 18,
            },
            [50, 18],
        ),
    ]);
}

#[rstest]
#[case::v1(FrameFixture::V1)]
#[case::v2(FrameFixture::V2)]
#[case::v2_over_v1(FrameFixture::V2_OVER_V1)]
fn canvas_traffic_dispatches_empty_and_data_payloads(#[case] fixture: FrameFixture) {
    use MspDecodeError::InvalidPayload;
    use MspDecodeError::RemoteError;

    uf_msp::msp_packet_enum! {
        #[derive(Debug, PartialEq, Eq)]
        enum OsdTraffic {
            SetCanvas(MspSetOsdCanvas),
            SetCanvasAck(MspAck<MSP_SET_OSD_CANVAS>),
            CanvasPoll(MspRequest<MSP_OSD_CANVAS>),
            Canvas(MspOsdCanvas),
        }
    }

    assert_eq!(core::mem::size_of::<MspAck<MSP_SET_OSD_CANVAS>>(), 0);
    assert_eq!(core::mem::size_of::<MspRequest<MSP_OSD_CANVAS>>(), 0);
    let mut stream = Vec::new();
    let mut expected = Vec::new();
    for (frame, result) in [
        (
            fixture.wire(b'<', MSP_SET_OSD_CANVAS, &[50, 18]),
            Ok(OsdTraffic::SetCanvas(MspSetOsdCanvas {
                columns: 50,
                rows: 18,
            })),
        ),
        (
            fixture.wire(b'>', MSP_SET_OSD_CANVAS, &[0]),
            Err(InvalidPayload {
                command_id: MSP_SET_OSD_CANVAS,
            }),
        ),
        (
            fixture.wire(b'>', MSP_SET_OSD_CANVAS, &[]),
            Ok(OsdTraffic::SetCanvasAck(MspAck)),
        ),
        (
            fixture.wire(b'<', MSP_OSD_CANVAS, &[0]),
            Err(InvalidPayload {
                command_id: MSP_OSD_CANVAS,
            }),
        ),
        (
            fixture.wire(b'<', MSP_OSD_CANVAS, &[]),
            Ok(OsdTraffic::CanvasPoll(MspRequest)),
        ),
        (
            fixture.wire(b'!', MSP_OSD_CANVAS, &[]),
            Err(RemoteError {
                command_id: MSP_OSD_CANVAS,
            }),
        ),
        (
            fixture.wire(b'>', MSP_OSD_CANVAS, &[50, 18]),
            Ok(OsdTraffic::Canvas(MspOsdCanvas {
                columns: 50,
                rows: 18,
            })),
        ),
    ] {
        stream.extend(frame);
        expected.push(result);
    }

    assert_eq!(
        decode_chunks::<OsdTraffic, 32>([stream.as_slice()]),
        expected
    );
}

#[test]
fn displayport_detects_invalid_payloads_and_filters_directions() {
    use uf_msp::packets::MAX_DISPLAYPORT_GLYPHS;

    for payload in [&[][..], &[3, 2, 9], &[5, 0], &[6, 4, 9]] {
        assert!(matches!(
            MspDisplayPort::try_from(payload),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_DISPLAYPORT,
                ..
            })
        ));
    }
    assert!(matches!(
        MspSetOsdCanvas::from_bytes(&[50]),
        Err(MspDecodeError::PayloadTooShort { .. })
    ));
    assert!(matches!(
        MspOsdCanvas::from_bytes(&[50]),
        Err(MspDecodeError::PayloadTooShort { .. })
    ));
    assert_eq!(
        MspDisplayPort::from_bytes(&[0xfe]),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_DISPLAYPORT
        })
    );
    for last_byte in [0, 0xf8] {
        let mut glyphs = vec![0xf8; MAX_DISPLAYPORT_GLYPHS - 1];
        glyphs.push(last_byte);
        let mut payload = vec![3, 2, 9, 0x43];
        payload.extend_from_slice(&glyphs);
        let write = MspDisplayPortWriteString::new(2, 9, 0x43, &glyphs).unwrap();
        assert_eq!(write.glyph_bytes(), glyphs);
        assert_eq!(
            MspDisplayPort::from_bytes(&payload),
            Ok(MspDisplayPort::WriteString(write))
        );
        payload.push(last_byte);
        assert_eq!(
            MspDisplayPort::from_bytes(&payload),
            Err(MspDecodeError::CapacityExceeded {
                command_id: MSP_DISPLAYPORT,
                capacity: MAX_DISPLAYPORT_GLYPHS,
                requested: MAX_DISPLAYPORT_GLYPHS + 1,
            })
        );
        glyphs.push(last_byte);
        assert_eq!(
            MspDisplayPortWriteString::new(2, 9, 0x43, &glyphs),
            Err(uf_msp::CapacityError::new(
                MAX_DISPLAYPORT_GLYPHS,
                MAX_DISPLAYPORT_GLYPHS + 1
            ))
        );
    }

    let mut bytes = wire(MspVersion::V1, b'<', MSP_DISPLAYPORT, &[2]);
    bytes.extend(wire(MspVersion::V1, b'>', MSP_DISPLAYPORT, &[4]));
    assert_eq!(
        MspParser::<64>::new()
            .decode_matching::<MspDisplayPort>(&mut bytes.as_slice())
            .collect::<Vec<_>>(),
        [Ok(MspDisplayPort::DrawScreen)]
    );
}

#[test]
fn displayport_borrows_wide_glyph_writes_from_the_parser() {
    use uf_msp::packets::MspDisplayPortWriteStringRef;

    let mut bytes = wire(MspVersion::V1, b'>', MSP_DISPLAYPORT, &[2]);
    let mut payload = vec![3, 2, 0, 0x43];
    payload.extend([0xf8; 60]);
    payload.push(0);
    bytes.extend(wire(MspVersion::V1, b'>', MSP_DISPLAYPORT, &payload));

    let mut input = bytes.as_slice();
    let mut parser = MspParser::<80>::new();
    assert_eq!(
        MspDisplayPortWriteStringRef::decode_frame(parser.next(&mut input).unwrap()),
        None
    );
    let frame = parser.next(&mut input).unwrap();
    let write = MspDisplayPortWriteStringRef::decode_frame(frame)
        .unwrap()
        .unwrap();
    assert_eq!((write.row, write.column, write.attributes), (2, 0, 0x43));
    let glyphs = frame.payload().get(4..).unwrap();
    assert_eq!(write.glyph_bytes(), payload.get(4..).unwrap());
    assert_eq!(write.glyph_bytes().as_ptr(), glyphs.as_ptr());
    assert!(input.is_empty());

    let short = wire(MspVersion::V1, b'>', MSP_DISPLAYPORT, &[3, 2, 0]);
    let short_frame = MspFrame::try_from(short.as_slice()).unwrap();
    assert!(matches!(
        MspDisplayPortWriteStringRef::decode_frame(short_frame),
        Some(Err(MspDecodeError::PayloadTooShort { .. }))
    ));
}
