use uf_msp::MspDecodeError;
use uf_msp::MspDirection;
use uf_msp::MspEncodeError;
use uf_msp::MspFrame;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::packets::MspAltitude;
use uf_msp::packets::MspAttitude;
use uf_msp::packets::MspRawImu;
use uf_msp::write_packet_to_buffer;

use super::support::wire;

#[test]
fn public_command_constants_match_wire_ids() {
    use uf_msp::commands::*;

    assert_eq!(MSP_API_VERSION, 1);
    assert_eq!(MSP_FC_VARIANT, 2);
    assert_eq!(MSP_FC_VERSION, 3);
    assert_eq!(MSP_BOARD_INFO, 4);
    assert_eq!(MSP_BUILD_INFO, 5);
    assert_eq!(MSP_NAME, 10);
    assert_eq!(MSP_SET_NAME, 11);
    assert_eq!(MSP_BATTERY_CONFIG, 32);
    assert_eq!(MSP_SET_BATTERY_CONFIG, 33);
    assert_eq!(MSP_MODE_RANGES, 34);
    assert_eq!(MSP_RX_CONFIG, 44);
    assert_eq!(MSP_CF_SERIAL_CONFIG, 54);
    assert_eq!(MSP_ARMING_CONFIG, 61);
    assert_eq!(MSP_SET_ARMING_CONFIG, 62);
    assert_eq!(MSP_RX_MAP, 64);
    assert_eq!(MSP_REBOOT, 68);
    assert_eq!(MSP_DATAFLASH_SUMMARY, 70);
    assert_eq!(MSP_DATAFLASH_READ, 71);
    assert_eq!(MSP_FAILSAFE_CONFIG, 75);
    assert_eq!(MSP_RXFAIL_CONFIG, 77);
    assert_eq!(MSP_SDCARD_SUMMARY, 79);
    assert_eq!(MSP_BLACKBOX_CONFIG, 80);
    assert_eq!(MSP_VTX_CONFIG, 88);
    assert_eq!(MSP_SET_VTX_CONFIG, 89);
    assert_eq!(MSP_ADVANCED_CONFIG, 90);
    assert_eq!(MSP_SET_ARMING_DISABLED, 99);
    assert_eq!(MSP_STATUS, 101);
    assert_eq!(MSP_RAW_IMU, 102);
    assert_eq!(MSP_SERVO, 103);
    assert_eq!(MSP_MOTOR, 104);
    assert_eq!(MSP_RC, 105);
    assert_eq!(MSP_RAW_GPS, 106);
    assert_eq!(MSP_COMP_GPS, 107);
    assert_eq!(MSP_ATTITUDE, 108);
    assert_eq!(MSP_ALTITUDE, 109);
    assert_eq!(MSP_ANALOG, 110);
    assert_eq!(MSP_RC_TUNING, 111);
    assert_eq!(MSP_PID, 112);
    assert_eq!(MSP_BOXNAMES, 116);
    assert_eq!(MSP_PIDNAMES, 117);
    assert_eq!(MSP_WP, 118);
    assert_eq!(MSP_BOXIDS, 119);
    assert_eq!(MSP_BATTERY_STATE, 130);
    assert_eq!(MSP_MOTOR_TELEMETRY, 139);
    assert_eq!(MSP_SIMPLIFIED_TUNING, 140);
    assert_eq!(MSP_VALIDATE_SIMPLIFIED_TUNING, 145);
    assert_eq!(MSP_STATUS_EX, 150);
    assert_eq!(MSP_UID, 160);
    assert_eq!(MSP_ATTITUDE_QUATERNION, 167);
    assert_eq!(MSP_PITOT, 170);
    assert_eq!(MSP_OSD_VIDEO_CONFIG, 180);
    assert_eq!(MSP_DISPLAYPORT, 182);
    assert_eq!(MSP_SET_OSD_CANVAS, 188);
    assert_eq!(MSP_OSD_CANVAS, 189);
    assert_eq!(MSP_SET_RAW_RC, 200);
    assert_eq!(MSP_SET_PID, 202);
    assert_eq!(MSP_ACC_CALIBRATION, 205);
    assert_eq!(MSP_MAG_CALIBRATION, 206);
    assert_eq!(MSP_RESET_CONF, 208);
    assert_eq!(MSP_SET_MOTOR, 214);
    assert_eq!(MSP_SET_VTXTABLE_POWERLEVEL, 228);
    assert_eq!(MSP_MULTIPLE_MSP, 230);
    assert_eq!(MSP_MODE_RANGES_EXTRA, 238);
    assert_eq!(MSP_EEPROM_WRITE, 250);
    assert_eq!(MSP_DEBUGMSG, 253);
    assert_eq!(MSP_DEBUG, 254);
    assert_eq!(MSP_V2_FRAME, 255);

    assert_eq!(MSP_ELRS_BACKPACK_SET_RECORDING_STATE, 0x0305);
    assert_eq!(MSP_ELRS_BACKPACK_SET_HEAD_TRACKING, 0x030D);
    assert_eq!(MSP_ELRS_BACKPACK_SET_PTR, 0x0383);
    assert_eq!(MSP2_COMMON_SERIAL_CONFIG, 0x1009);
    assert_eq!(MSP2_SENSOR_RANGEFINDER_LIDARMT, 0x1F01);
    assert_eq!(MSP2_SENSOR_OPTICALFLOW_MT, 0x1F02);
    assert_eq!(MSP2_SENSOR_GPS, 0x1F03);
    assert_eq!(MSP2_BETAFLIGHT_BIND, 0x3000);
    assert_eq!(MSP2_CLI_SETTING, 0x3010);
    assert_eq!(MSP2_CLI_SETTING_INFO, 0x3011);
    assert_eq!(MSP2_CLI_COMMAND, 0x3012);

    assert_eq!(
        uf_msp::packets::MspCliSettingRequest::COMMAND_ID,
        MSP2_CLI_SETTING
    );
    assert_eq!(
        uf_msp::packets::MspCliSettingInfoRequest::COMMAND_ID,
        MSP2_CLI_SETTING_INFO
    );
    assert_eq!(
        uf_msp::packets::MspCliCommandRequest::COMMAND_ID,
        MSP2_CLI_COMMAND
    );

    assert_eq!(MspRawImu::COMMAND_ID, MSP_RAW_IMU);
    assert_eq!(MspAttitude::COMMAND_ID, MSP_ATTITUDE);
    assert_eq!(MspAltitude::COMMAND_ID, MSP_ALTITUDE);
    assert_eq!(MspRawImu::MIN_PAYLOAD_SIZE, 18);
    assert_eq!(MspAttitude::MIN_PAYLOAD_SIZE, 6);
    assert_eq!(MspAltitude::MIN_PAYLOAD_SIZE, 6);
}

#[cfg(feature = "defmt")]
#[test]
fn public_types_implement_defmt_format() {
    use uf_msp::MspParser;
    use uf_msp::commands::MSP_ATTITUDE;
    use uf_msp::packets::MspAck;
    use uf_msp::packets::MspRequest;

    fn assert_defmt_format<T: defmt::Format>() {}

    assert_defmt_format::<MspVersion>();
    assert_defmt_format::<MspDirection>();
    assert_defmt_format::<uf_msp::MspFrameError>();
    assert_defmt_format::<MspFrame<'_>>();
    assert_defmt_format::<MspParser<16>>();
    assert_defmt_format::<MspAttitude>();
    assert_defmt_format::<MspRawImu>();
    assert_defmt_format::<MspAltitude>();
    assert_defmt_format::<uf_msp::packets::MspDisplayPort>();
    assert_defmt_format::<uf_msp::packets::MspDisplayPortWriteString>();
    assert_defmt_format::<uf_msp::packets::MspDisplayPortWriteStringRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspSetOsdCanvas>();
    assert_defmt_format::<uf_msp::packets::MspOsdCanvas>();
    assert_defmt_format::<uf_msp::packets::MspAltitudeWithBarometer>();
    assert_defmt_format::<uf_msp::packets::MspPx4RawGps>();
    assert_defmt_format::<uf_msp::packets::MspPx4Status>();
    assert_defmt_format::<MspRequest<MSP_ATTITUDE>>();
    assert_defmt_format::<MspAck<MSP_ATTITUDE>>();
    assert_defmt_format::<MspDecodeError>();
    assert_defmt_format::<MspEncodeError>();
    assert_defmt_format::<uf_msp::CapacityError>();
    assert_defmt_format::<uf_msp::MspError>();
    assert_defmt_format::<uf_msp::packets::MspApiVersion>();
    assert_defmt_format::<uf_msp::packets::MspBuildInfo>();
    assert_defmt_format::<uf_msp::packets::MspFcVariant>();
    assert_defmt_format::<uf_msp::packets::MspFcVersion>();
    assert_defmt_format::<uf_msp::packets::MspName>();
    assert_defmt_format::<uf_msp::packets::MspSetName>();
    assert_defmt_format::<uf_msp::packets::MspStatus>();
    assert_defmt_format::<uf_msp::packets::MspStatusEx>();
    assert_defmt_format::<uf_msp::packets::MspStatusExtended>();
    assert_defmt_format::<uf_msp::packets::MspStatusTail>();
    assert_defmt_format::<uf_msp::packets::MspRebootRequest>();
    assert_defmt_format::<uf_msp::packets::MspRebootResponse>();
    assert_defmt_format::<uf_msp::packets::MspSetPassthroughRequest>();
    assert_defmt_format::<uf_msp::packets::MspSetPassthroughResponse>();
    assert_defmt_format::<uf_msp::packets::MspSensorGps>();
    assert_defmt_format::<uf_msp::packets::MspSensorOpticalFlow>();
    assert_defmt_format::<uf_msp::packets::MspSensorRangefinder>();
    assert_defmt_format::<uf_msp::packets::MspCliCommandRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspCliCommandRequest>();
    assert_defmt_format::<uf_msp::packets::MspCliSettingInfoRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspCliSettingInfoRequest>();
    assert_defmt_format::<uf_msp::packets::MspCliSettingRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspCliSettingRequest>();
    assert_defmt_format::<uf_msp::packets::MspSerialConfigRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspSerialPortConfig>();
    assert_defmt_format::<uf_msp::packets::MspBoxIdsRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspBoxNamesRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspModeRangesRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspModeRangesExtraRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspModeRange>();
    assert_defmt_format::<uf_msp::packets::MspModeRangeExtra>();
    assert_defmt_format::<uf_msp::packets::MspOsdConfig>();
    assert_defmt_format::<uf_msp::packets::MspOsdConfigExtended>();
    assert_defmt_format::<uf_msp::packets::MspOsdConfigTail>();
    assert_defmt_format::<uf_msp::packets::MspSetOsdConfig>();
    assert_defmt_format::<uf_msp::packets::MspSetOsdGeneralConfig>();
    assert_defmt_format::<uf_msp::packets::MspSetOsdGeneralTail>();
    assert_defmt_format::<uf_msp::packets::MspSetVtxConfig>();
    assert_defmt_format::<uf_msp::packets::MspSetVtxTail>();
    assert_defmt_format::<uf_msp::packets::MspVtxConfig>();
    assert_defmt_format::<uf_msp::packets::MspInavVtxConfig>();
    assert_defmt_format::<uf_msp::packets::MspInavVtxDeviceConfig>();
    assert_defmt_format::<uf_msp::packets::MspBackpackSetHeadTracking>();
    assert_defmt_format::<uf_msp::packets::MspBackpackSetPtr>();
    assert_defmt_format::<uf_msp::packets::MspBackpackSetRecordingState>();
    assert_defmt_format::<uf_msp::packets::MspRc>();
    assert_defmt_format::<uf_msp::packets::MspRxConfig>();
    assert_defmt_format::<uf_msp::packets::MspBlackboxConfig>();
    assert_defmt_format::<uf_msp::packets::MspBlackboxConfigTail>();
    assert_defmt_format::<uf_msp::packets::MspDataflashReadRequest>();
    assert_defmt_format::<uf_msp::packets::MspDataflashReadReplyFormat>();
    assert_defmt_format::<uf_msp::packets::MspDataflashReadReplyRef<'static>>();
    assert_defmt_format::<uf_msp::packets::MspDataflashSummary>();
    assert_defmt_format::<uf_msp::packets::MspSdCardSummary>();
    assert_defmt_format::<uf_msp::packets::MspFailsafeConfig>();
    assert_defmt_format::<uf_msp::packets::MspRxFailsafeConfig>();
    assert_defmt_format::<uf_msp::packets::MspSetRawRc>();
}

#[test]
fn errors_implement_display_and_error_trait() {
    use std::error::Error;
    let errors = [
        (
            MspDecodeError::UnsupportedCommand { command_id: 42 },
            "unsupported MSP command 42",
        ),
        (
            MspDecodeError::RemoteError { command_id: 108 },
            "remote MSP error for command 108",
        ),
        (
            MspDecodeError::PayloadTooShort {
                command_id: 108,
                required: 6,
                actual: 5,
            },
            "MSP command 108 payload too short: need 6 bytes, got 5",
        ),
        (
            MspDecodeError::InvalidUtf8 { command_id: 10 },
            "invalid UTF-8 in MSP payload for command 10",
        ),
        (
            MspDecodeError::CapacityExceeded {
                command_id: 10,
                capacity: 16,
                requested: 17,
            },
            "MSP command 10 payload exceeds capacity: capacity 16, requested 17",
        ),
        (
            MspDecodeError::InvalidPayload { command_id: 105 },
            "invalid MSP payload for command 105",
        ),
    ];
    for (error, expected) in errors {
        assert_eq!(error.to_string(), expected);
        assert!(error.source().is_none());
    }

    let encode_errors = [
        (
            MspEncodeError::BufferTooSmall {
                required: 18,
                actual: 12,
            },
            "MSP buffer too small: need 18 bytes, got 12",
        ),
        (
            MspEncodeError::InvalidV1Command { command_id: 255 },
            "MSP command 255 cannot be encoded as raw MSP v1 (must be < 255)",
        ),
        (
            MspEncodeError::PayloadTooLarge {
                max: 65_529,
                actual: 65_530,
            },
            "MSP payload too large: maximum 65529 bytes, got 65530",
        ),
    ];
    for (error, expected) in encode_errors {
        assert_eq!(error.to_string(), expected);
        assert!(error.source().is_none());
    }

    let capacity_err = uf_msp::CapacityError::new(16, 20);
    assert_eq!(
        capacity_err.to_string(),
        "MSP fixed container capacity exceeded: capacity 16, requested 20"
    );
    assert!(capacity_err.source().is_none());

    let frame_err = uf_msp::MspFrameError::InvalidPreamble;
    let decode_err = MspDecodeError::UnsupportedCommand { command_id: 99 };
    let encode_err = MspEncodeError::InvalidV1Command { command_id: 255 };

    let top_errors = [
        (uf_msp::MspError::from(frame_err), frame_err.to_string()),
        (uf_msp::MspError::from(decode_err), decode_err.to_string()),
        (uf_msp::MspError::from(encode_err), encode_err.to_string()),
        (
            uf_msp::MspError::from(capacity_err),
            capacity_err.to_string(),
        ),
    ];
    for (error, expected) in top_errors {
        assert_eq!(error.to_string(), expected);
        assert_eq!(error.source().unwrap().to_string(), expected);
    }
}

#[test]
fn error_accessors_predicates_and_unified_question_mark_ergonomics() {
    use uf_msp::CapacityError;
    use uf_msp::MspError;
    use uf_msp::MspFrameError;
    use uf_msp::commands::MSP_NAME;
    use uf_msp::packets::MspName;

    // End-to-end helper using uf_msp::Result and `?` across CapacityError,
    // MspEncodeError, MspFrameError, and MspDecodeError without manual mapping.
    fn decode_craft_name(bytes: &[u8]) -> uf_msp::Result<MspName> {
        let frame = MspFrame::try_from(bytes)?;
        Ok(MspName::try_from(frame.payload())?)
    }

    fn roundtrip_craft_name(raw_name: &str, buf: &mut [u8]) -> uf_msp::Result<MspName> {
        let payload = MspName::new(raw_name)?;
        let len = write_packet_to_buffer(buf, MspVersion::V2, MspDirection::Response, 0, &payload)?;
        decode_craft_name(buf.get(..len).unwrap())
    }

    let unsupported = MspDecodeError::UnsupportedCommand { command_id: 42 };
    assert_eq!(unsupported.command_id(), 42);
    assert!(unsupported.is_unsupported());
    assert!(!unsupported.is_remote_error());
    assert_eq!(unsupported.capacity_error(), None);

    let remote = MspDecodeError::RemoteError { command_id: 108 };
    assert_eq!(remote.command_id(), 108);
    assert!(!remote.is_unsupported());
    assert!(remote.is_remote_error());

    let short = MspDecodeError::PayloadTooShort {
        command_id: 109,
        required: 6,
        actual: 2,
    };
    assert_eq!(short.command_id(), 109);

    let utf8 = MspDecodeError::InvalidUtf8 { command_id: 10 };
    assert_eq!(utf8.command_id(), 10);

    let cap = MspDecodeError::CapacityExceeded {
        command_id: 10,
        capacity: 16,
        requested: 20,
    };
    assert_eq!(cap.command_id(), 10);
    assert_eq!(cap.capacity_error(), Some(CapacityError::new(16, 20)));

    let invalid = MspDecodeError::InvalidPayload { command_id: 105 };
    assert_eq!(invalid.command_id(), 105);

    assert!(
        MspFrameError::Incomplete {
            required: 9,
            actual: 3
        }
        .is_incomplete()
    );
    assert!(!MspFrameError::InvalidPreamble.is_incomplete());

    let mut buf = [0u8; 32];
    let packet = roundtrip_craft_name("uflight", &mut buf).unwrap();
    assert_eq!(packet, MspName::new("uflight").unwrap());

    assert_eq!(
        roundtrip_craft_name("0123456789abcdefX", &mut buf),
        Err(MspError::Capacity(CapacityError::new(16, 17)))
    );

    let mut tiny_buf = [0u8; 4];
    assert_eq!(
        roundtrip_craft_name("uflight", &mut tiny_buf),
        Err(MspError::Encode(MspEncodeError::BufferTooSmall {
            required: 16,
            actual: 4,
        }))
    );

    assert_eq!(
        decode_craft_name(b"$Y"),
        Err(MspError::Frame(MspFrameError::InvalidPreamble))
    );

    let bad_utf8_frame = wire(MspVersion::V2, b'>', MSP_NAME, &[0xff, 0xfe]);
    assert_eq!(
        decode_craft_name(&bad_utf8_frame),
        Err(MspError::Decode(MspDecodeError::InvalidUtf8 {
            command_id: MSP_NAME,
        }))
    );
}
