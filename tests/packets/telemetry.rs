use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_ATTITUDE;
use uf_msp::packets::MspAltitude;
use uf_msp::packets::MspAnalog;
use uf_msp::packets::MspAttitude;
use uf_msp::packets::MspBatteryState;
use uf_msp::packets::MspRawGps;
use uf_msp::packets::MspRawImu;
use uf_msp::packets::MspRequest;
use uf_msp::write_packet_to_buffer;

use super::support::VERSIONS;
use super::support::assert_packet_roundtrip;
use super::support::assert_packets_roundtrip;
use super::support::check_frame_roundtrip;
use super::support::decode_chunks;
use super::support::frame_flags;
use super::support::wire;

#[test]
fn telemetry_responses_and_requests_across_formats_and_every_split() {
    use uf_msp::commands::MSP_ALTITUDE;
    use uf_msp::commands::MSP_RAW_IMU;

    check_telemetry(
        MspRequest::<MSP_ATTITUDE>,
        MspAttitude {
            roll_decidegrees: -1234,
            pitch_decidegrees: 2345,
            yaw_degrees: -180,
        },
        [-1234_i16, 2345, -180].map(i16::to_le_bytes).as_flattened(),
    );
    let imu_values = [i16::MIN, i16::MAX, -1, 0, 1, -1234, 4321, -2, 256];
    check_telemetry(
        MspRequest::<MSP_RAW_IMU>,
        MspRawImu {
            acc: [i16::MIN, i16::MAX, -1],
            gyro: [0, 1, -1234],
            mag: [4321, -2, 256],
        },
        imu_values.map(i16::to_le_bytes).as_flattened(),
    );
    let altitude = (-123_456_789_i32)
        .to_le_bytes()
        .into_iter()
        .chain(i16::MIN.to_le_bytes())
        .collect::<Vec<_>>();
    check_telemetry(
        MspRequest::<MSP_ALTITUDE>,
        MspAltitude {
            altitude_cm: -123_456_789,
            vario_cm_s: i16::MIN,
        },
        &altitude,
    );
}

#[test]
fn status_packets_roundtrip_across_all_versions_and_directions() {
    use uf_msp::commands::MSP_STATUS;
    use uf_msp::packets::MspStatus;
    use uf_msp::packets::MspStatusExtended;
    use uf_msp::packets::MspStatusTail;

    let status_legacy = MspStatus {
        cycle_time_us: 125,
        i2c_error_count: 0,
        sensors: 0x27,
        flight_mode_flags: 0x0000_0003,
        current_pid_profile_index: 1,
        extended: None,
    };
    // Betaflight 4.5.2 carries a signed core temperature.
    let mut extended_bf45 = MspStatusExtended::default();
    extended_bf45.average_system_load_percent = 30;
    extended_bf45.arming_disable_flags_count = 28;
    extended_bf45.tail = Some(MspStatusTail::CoreTemp {
        core_temp_celsius: -5,
    });
    assert_eq!(extended_bf45.core_temp_celsius(), Some(-5));
    assert_eq!(extended_bf45.control_rate_profile_count(), None);
    assert_eq!(extended_bf45.battery_profile(), None);

    let status_bf45 = MspStatus {
        cycle_time_us: 125,
        i2c_error_count: 0,
        sensors: 0x27,
        flight_mode_flags: 0x0000_0003,
        current_pid_profile_index: 0,
        extended: Some(extended_bf45),
    };

    let mut extended = MspStatusExtended::default();
    extended.set_flight_mode_flags_ext(&[0xaa, 0xbb]).unwrap();
    extended.average_system_load_percent = 42;
    extended.arming_disable_flags_count = 28;
    extended.arming_disable_flags = 0x0010_0004;
    extended.config_state_flags = 1;
    extended.tail = Some(MspStatusTail::BatteryProfile {
        core_temp_celsius: 55,
        control_rate_profile_count: 4,
        battery_profile_count: 3,
        current_battery_profile_index: 1,
    });
    assert_eq!(extended.core_temp_celsius(), Some(55));
    assert_eq!(extended.control_rate_profile_count(), Some(4));
    assert_eq!(extended.battery_profile(), Some((3, 1)));

    let status_ext = MspStatus {
        cycle_time_us: 125,
        i2c_error_count: 2,
        sensors: 0x2f,
        flight_mode_flags: 0x1234_5678,
        current_pid_profile_index: 0,
        extended: Some(extended),
    };

    assert_packets_roundtrip!(&[
        (MspRequest::<MSP_STATUS>, []),
        (status_legacy, [125, 0, 0, 0, 0x27, 0, 3, 0, 0, 0, 1]),
        (
            status_bf45,
            [
                125, 0, 0, 0, 0x27, 0, 3, 0, 0, 0, 0, 30, 0, 0, 0, 0, 28, 0, 0, 0, 0, 0, 0xfb,
                0xff,
            ],
        ),
        (
            status_ext,
            [
                125, 0, 2, 0, 0x2f, 0, 0x78, 0x56, 0x34, 0x12, 0, 42, 0, 0, 0, 2, 0xaa, 0xbb, 28,
                4, 0, 0x10, 0, 1, 55, 0, 4, 3, 1,
            ],
        ),
    ]);
}

#[test]
fn mspv2_sensor_packets_roundtrip_and_check_payload_lengths() {
    use uf_msp::packets::MspSensorGps;
    use uf_msp::packets::MspSensorOpticalFlow;
    use uf_msp::packets::MspSensorRangefinder;

    let gps = MspSensorGps {
        instance: 2,
        gps_week: 0xffff,
        time_of_week_ms: 0x0123_4567,
        fix_type: 3,
        satellites_in_view: 12,
        horizontal_position_accuracy_cm: 258,
        vertical_position_accuracy_cm: 772,
        horizontal_velocity_accuracy_cm_s: 1286,
        hdop_centi: 155,
        longitude_e7: -100,
        latitude_e7: 0x1122_3344,
        msl_altitude_cm: -256,
        velocity_north_cm_s: 1000,
        velocity_east_cm_s: -500,
        velocity_down_cm_s: 250,
        ground_course_centidegrees: 9000,
        true_yaw_centidegrees: 0xffff,
        year: 2026,
        month: 12,
        day: 4,
        hour: 18,
        minute: 37,
        second: 59,
    };
    fn check_sensor_packet<P: MspPayload + PartialEq + core::fmt::Debug>(
        payload: &P,
        bytes: &[u8],
    ) {
        assert_packet_roundtrip(&[MspVersion::V2, MspVersion::V2OverV1], payload, bytes);
        let (_, short) = bytes.split_last().unwrap();
        assert_short_v2_frame::<P>(b'<', short, bytes.len());
    }

    let gps_payload = [
        2, 0xff, 0xff, 0x67, 0x45, 0x23, 0x01, 3, 12, 2, 1, 4, 3, 6, 5, 155, 0, 0x9c, 0xff, 0xff,
        0xff, 0x44, 0x33, 0x22, 0x11, 0, 0xff, 0xff, 0xff, 0xe8, 3, 0, 0, 0x0c, 0xfe, 0xff, 0xff,
        250, 0, 0, 0, 0x28, 0x23, 0xff, 0xff, 0xea, 7, 12, 4, 18, 37, 59,
    ];
    check_sensor_packet(
        &MspSensorRangefinder {
            quality: 0,
            distance_mm: -1,
        },
        &[0, 0xff, 0xff, 0xff, 0xff],
    );
    check_sensor_packet(
        &MspSensorOpticalFlow {
            quality: 255,
            motion_x: -256,
            motion_y: 0x1234_5678,
        },
        &[0xff, 0, 0xff, 0xff, 0xff, 0x78, 0x56, 0x34, 0x12],
    );
    check_sensor_packet(&gps, &gps_payload);

    let mut payload = gps_payload.to_vec();
    payload.push(0xee);
    let mut bytes = wire(MspVersion::V2, b'>', 0x1f03, &payload);
    bytes.extend(wire(MspVersion::V2, b'<', 0x1f03, &payload));
    assert_eq!(
        MspParser::<64>::new()
            .decode_matching::<MspSensorGps>(&mut bytes.as_slice())
            .collect::<Vec<_>>(),
        [Ok(gps)]
    );
}

#[test]
fn gps_and_power_packets_roundtrip_with_legacy_and_extended_payloads() {
    use uf_msp::commands::MSP_ANALOG;
    use uf_msp::commands::MSP_BATTERY_STATE;
    use uf_msp::commands::MSP_COMP_GPS;
    use uf_msp::commands::MSP_RAW_GPS;
    use uf_msp::packets::MspCompGps;
    use uf_msp::packets::MspRawGpsDop;
    use uf_msp::packets::MspRawGpsExtended;

    let legacy_gps = MspRawGps {
        fix: 2,
        satellites: 9,
        latitude_e7: -1234,
        longitude_e7: 5678,
        altitude_m: 300,
        ground_speed_cm_s: 513,
        ground_course_decidegrees: 2700,
        dop: None,
    };
    let legacy_gps_bytes = [
        2, 9, 0x2e, 0xfb, 0xff, 0xff, 0x2e, 0x16, 0, 0, 0x2c, 1, 1, 2, 0x8c, 0x0a,
    ];
    let mut gps_with_dop = legacy_gps_bytes.to_vec();
    gps_with_dop.extend([0x23, 1]);
    let mut extended_gps = gps_with_dop.clone();
    extended_gps.extend([78, 0, 0x90, 1, 15]);

    let analog = MspAnalog {
        voltage_decivolts: 168,
        consumed_mah: 321,
        rssi: 1023,
        current_centiamps: -300,
        voltage_centivolts: None,
    };
    let battery = MspBatteryState {
        cell_count: 4,
        capacity_mah: 1500,
        voltage_decivolts: 168,
        consumed_mah: 321,
        current_centiamps: -300,
        state: 2,
        voltage_centivolts: None,
    };
    assert_packets_roundtrip!(
        &VERSIONS,
        &[
            (MspRequest::<MSP_RAW_GPS>, []),
            (legacy_gps, legacy_gps_bytes),
            (
                MspRawGps {
                    dop: Some(MspRawGpsDop {
                        dop_centi: 291,
                        extended: None,
                    }),
                    ..legacy_gps
                },
                gps_with_dop,
            ),
            (
                MspRawGps {
                    dop: Some(MspRawGpsDop {
                        dop_centi: 291,
                        extended: Some(MspRawGpsExtended {
                            hdop_centi: 78,
                            vdop_centi: 400,
                            satellites_in_view: 15,
                        }),
                    }),
                    ..legacy_gps
                },
                extended_gps,
            ),
            (MspRequest::<MSP_COMP_GPS>, []),
            (
                MspCompGps {
                    distance_to_home_m: 321,
                    direction_to_home_degrees: -90,
                    update: 1,
                },
                [0x41, 1, 0xa6, 0xff, 1],
            ),
            (MspRequest::<MSP_ANALOG>, []),
            (analog, [168, 0x41, 1, 0xff, 3, 0xd4, 0xfe]),
            (
                MspAnalog {
                    voltage_centivolts: Some(1678),
                    ..analog
                },
                [168, 0x41, 1, 0xff, 3, 0xd4, 0xfe, 0x8e, 6],
            ),
            (MspRequest::<MSP_BATTERY_STATE>, []),
            (battery, [4, 0xdc, 5, 168, 0x41, 1, 0xd4, 0xfe, 2]),
            (
                MspBatteryState {
                    voltage_centivolts: Some(1678),
                    ..battery
                },
                [4, 0xdc, 5, 168, 0x41, 1, 0xd4, 0xfe, 2, 0x8e, 6],
            ),
        ],
    );
}

#[test]
fn gps_and_power_packets_reject_truncated_extensions() {
    let zeros = [0; 23];
    for (actual, required) in [(15, 16), (17, 18), (19, 20), (21, 22), (22, 23)] {
        assert_short_v2_frame::<MspRawGps>(b'>', zeros.get(..actual).unwrap(), required);
    }
    assert_short_v2_frame::<MspAnalog>(b'>', &[0; 8], 9);
    assert_short_v2_frame::<MspBatteryState>(b'>', &[0; 10], 11);
}

fn check_telemetry<const CMD: u16, P>(request: MspRequest<CMD>, response: P, payload: &[u8])
where
    P: MspPayload + Copy + PartialEq + core::fmt::Debug,
    for<'a> P: TryFrom<&'a [u8], Error = MspDecodeError>,
{
    check_payload_codec(response, payload);
    assert_eq!(P::try_from(payload), Ok(response));
    for version in VERSIONS {
        check_packet_buffers_and_fragmentation(version, &request, &[]);
        check_packet_buffers_and_fragmentation(version, &response, payload);

        // Extra fixed-prefix response bytes remain covered by the checksums,
        // including in jumbo v1 and jumbo v2-over-v1 envelopes.
        let mut extended = payload.to_vec();
        extended.extend_from_slice(&[0xab; 260]);
        let bytes = wire(version, b'>', CMD, &extended);
        assert_eq!(
            P::decode_frame(MspFrame::try_from(bytes.as_slice()).unwrap()),
            Some(Ok(response))
        );
        for split in 0..=bytes.len() {
            let (first, second) = bytes.split_at(split);
            assert_eq!(decode_chunks::<P, 512>([first, second]), [Ok(response)]);
        }
        let mut corrupt = bytes.clone();
        let offset = if version == MspVersion::V2OverV1 {
            3
        } else {
            2
        };
        let index = corrupt.len().checked_sub(offset).unwrap();
        *corrupt.get_mut(index).unwrap() ^= 1;
        assert!(MspFrame::try_from(corrupt.as_slice()).is_err());
        corrupt.extend_from_slice(&bytes);
        assert_eq!(
            MspParser::<512>::new()
                .decode_matching::<P>(&mut corrupt.as_slice())
                .collect::<Vec<_>>(),
            [Ok(response)]
        );

        let mut stream = Vec::new();
        let mut expected = Vec::new();
        for length in 0..payload.len() {
            stream.extend(wire(version, b'>', CMD, payload.get(..length).unwrap()));
            expected.push(Err(MspDecodeError::PayloadTooShort {
                command_id: CMD,
                required: payload.len(),
                actual: length,
            }));
        }
        stream.extend(wire(version, b'!', CMD, &[]));
        expected.push(Err(MspDecodeError::RemoteError { command_id: CMD }));
        stream.extend(wire(version, b'>', CMD, payload));
        expected.push(Ok(response));
        let mut input = stream.as_slice();
        assert_eq!(
            MspParser::<64>::new()
                .decode_matching::<P>(&mut input)
                .collect::<Vec<_>>(),
            expected
        );
        assert!(input.is_empty());
    }
}

fn check_packet_buffers_and_fragmentation<P>(
    version: MspVersion,
    payload: &P,
    expected_payload: &[u8],
) where
    P: MspPayload + PartialEq + core::fmt::Debug,
{
    let bytes = check_frame_roundtrip(version, payload, expected_payload);
    let mut encoded = vec![0xee; bytes.len()];
    encoded.extend_from_slice(&[0xee; 4]);
    let flags = frame_flags(version);
    assert_eq!(
        write_packet_to_buffer(&mut encoded, version, P::DIRECTION, flags, payload),
        Ok(bytes.len())
    );
    let (written, trailing) = encoded.split_at(bytes.len());
    assert_eq!(written, bytes);
    assert_eq!(trailing, &[0xee; 4]);
    for short_len in 0..bytes.len() {
        let mut short_buf = vec![0; short_len];
        assert_eq!(
            write_packet_to_buffer(&mut short_buf, version, P::DIRECTION, flags, payload),
            Err(MspEncodeError::BufferTooSmall {
                required: bytes.len(),
                actual: short_len
            })
        );
    }
    for split in 0..=bytes.len() {
        let (first, second) = bytes.split_at(split);
        let packets = decode_chunks::<P, 64>([first, second]);
        assert!(
            matches!(packets.as_slice(), [Ok(decoded)] if decoded == payload),
            "{packets:?}"
        );
    }
    let packets = decode_chunks::<P, 64>(bytes.chunks(1));
    assert!(
        matches!(packets.as_slice(), [Ok(decoded)] if decoded == payload),
        "{packets:?}"
    );
}

fn check_payload_codec<P>(expected: P, wire_bytes: &[u8])
where
    P: MspPayload + Copy + PartialEq + core::fmt::Debug,
{
    assert_eq!(expected.payload_size(), P::MIN_PAYLOAD_SIZE);
    assert_eq!(expected.payload_size(), wire_bytes.len());

    let mut exact = vec![0u8; P::MIN_PAYLOAD_SIZE];
    assert_eq!(expected.to_bytes(&mut exact), Ok(P::MIN_PAYLOAD_SIZE));
    assert_eq!(exact, wire_bytes);
    assert_eq!(P::from_bytes(&exact), Ok(expected));

    let mut oversized = vec![0xee_u8; P::MIN_PAYLOAD_SIZE];
    oversized.extend_from_slice(&[0xee; 4]);
    assert_eq!(expected.to_bytes(&mut oversized), Ok(P::MIN_PAYLOAD_SIZE));
    let (written, trailing) = oversized.split_at_checked(P::MIN_PAYLOAD_SIZE).unwrap();
    assert_eq!(written, wire_bytes);
    assert_eq!(
        trailing, &[0xee; 4],
        "to_bytes must not clobber trailing bytes"
    );
    assert_eq!(P::from_bytes(&oversized), Ok(expected));

    for short_len in 0..P::MIN_PAYLOAD_SIZE {
        let mut short_buf = vec![0u8; short_len];
        assert_eq!(
            expected.to_bytes(&mut short_buf),
            Err(MspEncodeError::BufferTooSmall {
                required: P::MIN_PAYLOAD_SIZE,
                actual: short_len,
            })
        );
        assert_eq!(
            P::from_bytes(wire_bytes.get(..short_len).unwrap()),
            Err(MspDecodeError::PayloadTooShort {
                command_id: P::COMMAND_ID,
                required: P::MIN_PAYLOAD_SIZE,
                actual: short_len,
            })
        );
    }
}

fn assert_short_v2_frame<P: MspPayload + PartialEq + core::fmt::Debug>(
    direction: u8,
    payload: &[u8],
    required: usize,
) {
    let bytes = wire(MspVersion::V2, direction, P::COMMAND_ID, payload);
    assert_eq!(
        P::decode_frame(MspFrame::try_from(bytes.as_slice()).unwrap()),
        Some(Err(MspDecodeError::PayloadTooShort {
            command_id: P::COMMAND_ID,
            required,
            actual: payload.len(),
        }))
    );
}

#[test]
fn betaflight_build_info_decodes_legacy_and_option_ids() {
    use uf_msp::commands::MSP_BUILD_INFO;
    use uf_msp::packets::MspBuildInfo;

    let legacy = b"Dec  5 202612:34:56a1b2c3d";
    let modern = b"Dec  5 202612:34:56a1b2c3d\x34\x12\x78\x56";
    let mut expected = MspBuildInfo::new(*b"Dec  5 2026", *b"12:34:56", *b"a1b2c3d");
    assert_packet_roundtrip(&VERSIONS, &MspRequest::<MSP_BUILD_INFO>, &[]);
    for (bytes, options) in [
        (legacy.as_slice(), &[][..]),
        (modern.as_slice(), &[0x1234, 0x5678][..]),
    ] {
        expected.set_build_options(options).unwrap();
        assert_packet_roundtrip(&VERSIONS, &expected, bytes);
    }
    assert_eq!(
        MspBuildInfo::try_from(modern.get(..modern.len() - 1).unwrap()),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_BUILD_INFO
        })
    );
}

#[test]
fn betaflight_status_ex_decodes_profile_bytes_and_status_tail() {
    use uf_msp::commands::MSP_STATUS_EX;
    use uf_msp::packets::MspStatus;
    use uf_msp::packets::MspStatusEx;
    use uf_msp::packets::MspStatusTail;

    // Betaflight 4.3+ status fields, followed by the API 1.48 profile tail.
    let bytes = b"\x7d\x00\x02\x00\x27\x00\x03\x00\x00\x00\x01\x17\x00\x03\x02\x01\xa0\x19\x02\x00\x00\x00\x01\xfe\xff\x06\x04\x02";
    let status = MspStatusEx::try_from(bytes.as_slice()).unwrap();
    assert_eq!(status.cycle_time_us(), 125);
    assert_eq!(status.average_system_load_percent(), 23);
    assert_eq!(status.current_pid_profile_index(), 1);
    assert_eq!(status.pid_profile_count(), 3);
    assert_eq!(status.current_control_rate_profile_index(), 2);
    assert_eq!(status.flight_mode_flags_ext(), &[0xa0]);
    assert_eq!(status.arming_disable_flags(), 2);
    assert_eq!(status.config_state_flags(), 1);
    assert_eq!(
        status.tail(),
        Some(&MspStatusTail::BatteryProfile {
            core_temp_celsius: -2,
            control_rate_profile_count: 6,
            battery_profile_count: 4,
            current_battery_profile_index: 2,
        })
    );
    assert_eq!(
        MspStatusEx::from_status(MspStatus::from_bytes(bytes).unwrap(), 3, 2),
        status
    );
    assert_packet_roundtrip(&VERSIONS, &MspRequest::<MSP_STATUS_EX>, &[]);
    assert_packet_roundtrip(&VERSIONS, &status, bytes);
    assert_eq!(
        MspStatusEx::try_from(bytes.get(..22).unwrap())
            .unwrap_err()
            .command_id(),
        MSP_STATUS_EX
    );
    const { assert!(core::mem::size_of::<MspStatusEx>() <= 63) };
}

#[test]
fn betaflight_build_info_checks_minimum_and_option_capacity() {
    use uf_msp::CapacityError;
    use uf_msp::commands::MSP_BUILD_INFO;
    use uf_msp::packets::MAX_BUILD_OPTIONS;
    use uf_msp::packets::MspBuildInfo;

    assert_eq!(
        MspBuildInfo::from_bytes(&[0; 25]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_BUILD_INFO,
            required: 26,
            actual: 25,
        })
    );

    let options = [0x1234; MAX_BUILD_OPTIONS + 1];
    let mut build = MspBuildInfo::new(*b"Dec  5 2026", *b"12:34:56", *b"a1b2c3d");
    build
        .set_build_options(&options[..MAX_BUILD_OPTIONS])
        .unwrap();
    assert_eq!(
        build.set_build_options(&[0; MAX_BUILD_OPTIONS + 1]),
        Err(CapacityError::new(MAX_BUILD_OPTIONS, options.len()))
    );
    assert_eq!(build.build_options(), &options[..MAX_BUILD_OPTIONS]);

    let mut payload = b"Dec  5 202612:34:56a1b2c3d".to_vec();
    payload.extend_from_slice(options.map(u16::to_le_bytes).as_flattened());
    for version in VERSIONS {
        let bytes = wire(version, b'>', MSP_BUILD_INFO, &payload);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        assert_eq!(
            MspBuildInfo::decode_frame(frame),
            Some(Err(MspDecodeError::CapacityExceeded {
                command_id: MSP_BUILD_INFO,
                capacity: MAX_BUILD_OPTIONS,
                requested: options.len(),
            }))
        );
    }
}

#[test]
fn betaflight_status_ex_fills_missing_extended_fields() {
    use uf_msp::commands::MSP_STATUS_EX;
    use uf_msp::packets::MspStatus;
    use uf_msp::packets::MspStatusEx;

    let legacy = MspStatus {
        cycle_time_us: 125,
        i2c_error_count: 2,
        sensors: 0x27,
        flight_mode_flags: 3,
        current_pid_profile_index: 1,
        extended: None,
    };
    let status = MspStatusEx::from_status(legacy, 3, 2);
    let bytes =
        b"\x7d\x00\x02\x00\x27\x00\x03\x00\x00\x00\x01\x00\x00\x03\x02\x00\x00\x00\x00\x00\x00\x00";
    assert_packet_roundtrip(&VERSIONS, &status, bytes);
    assert_eq!(
        MspStatusEx::from_bytes(&bytes[..21]),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_STATUS_EX,
            required: 22,
            actual: 21,
        })
    );

    let debug = format!("{status:?}");
    assert!(debug.contains("pid_profile_count: 3"));
    assert!(debug.contains("current_control_rate_profile_index: 2"));
}

#[test]
fn motor_config_wire_layouts() {
    use uf_msp::commands::MSP_MOTOR_CONFIG;
    use uf_msp::packets::MspMotorConfig;
    use uf_msp::packets::MspMotorConfigExtended;

    let wire = [0x1a, 0x04, 0xd0, 0x07, 0xe8, 0x03, 8, 14, 1, 0, 0x60, 0x09];
    let mut config = MspMotorConfig {
        min_throttle: 1050,
        max_throttle: 2000,
        min_command: 1000,
        extended: None,
    };
    assert_packet_roundtrip(&VERSIONS, &MspRequest::<MSP_MOTOR_CONFIG>, &[]);
    assert_packet_roundtrip(&VERSIONS, &config, &wire[..6]);

    let mut extended = MspMotorConfigExtended {
        motor_count: 8,
        motor_pole_count: 14,
        dshot_telemetry_enabled: true,
        esc_sensor_enabled: false,
        motor_kv: None,
    };
    config.extended = Some(extended);
    assert_packet_roundtrip(&VERSIONS, &config, &wire[..10]);

    extended.motor_kv = Some(2400);
    config.extended = Some(extended);
    assert_packet_roundtrip(&VERSIONS, &config, &wire);
    for len in [5, 7, 8, 9, 11] {
        assert!(matches!(
            MspMotorConfig::try_from(&wire[..len]),
            Err(MspDecodeError::PayloadTooShort { .. })
        ));
    }
}

#[test]
fn motor_telemetry_owned_and_borrowed_wire_layouts() {
    use uf_msp::commands::MSP_MOTOR_TELEMETRY;
    use uf_msp::packets::MspMotorTelemetry;
    use uf_msp::packets::MspMotorTelemetryEntry;
    use uf_msp::packets::MspMotorTelemetryRef;

    let record = [0x20, 0xa1, 0x07, 0, 0xd2, 0x04, 42, 15, 0, 7, 0, 0x34, 0x12];
    let entry = MspMotorTelemetryEntry {
        rpm: 500_000,
        invalid_packet_centipercent: 1234,
        temperature_celsius: 42,
        voltage_raw: 15,
        current_raw: 7,
        consumption_mah: 0x1234,
    };
    let mut payload = vec![8];
    payload.extend(record.repeat(8));
    let owned = MspMotorTelemetry::new(&[entry; 8]).unwrap();
    assert_packet_roundtrip(&VERSIONS, &MspRequest::<MSP_MOTOR_TELEMETRY>, &[]);
    assert_packet_roundtrip(&VERSIONS, &owned, &payload);
    assert_packet_roundtrip(&VERSIONS, &MspMotorTelemetry::new(&[]).unwrap(), &[0]);

    for version in VERSIONS {
        let bytes = wire(version, b'>', MSP_MOTOR_TELEMETRY, &payload);
        let frame = MspFrame::try_from(bytes.as_slice()).unwrap();
        let view = MspMotorTelemetryRef::decode_frame(frame).unwrap().unwrap();
        assert!(view.motors().eq(owned.motors().iter().copied()));
    }

    payload.push(0);
    assert!(matches!(
        MspMotorTelemetry::try_from(payload.as_slice()),
        Err(MspDecodeError::InvalidPayload { .. })
    ));
    payload[0] = 9;
    assert!(matches!(
        MspMotorTelemetry::try_from(payload.as_slice()),
        Err(MspDecodeError::PayloadTooShort { .. })
    ));
    payload.pop();
    payload.extend(record);
    let view = MspMotorTelemetryRef::try_from(payload.as_slice()).unwrap();
    assert_eq!(view.motors().len(), 9);
    assert!(matches!(
        MspMotorTelemetry::try_from(payload.as_slice()),
        Err(MspDecodeError::CapacityExceeded { requested: 9, .. })
    ));
}
