use uf_msp::CapacityError;
use uf_msp::MspDecodeError;
use uf_msp::MspPayload;
use uf_msp::commands::MSP_FAILSAFE_CONFIG;
use uf_msp::commands::MSP_RX_CONFIG;
use uf_msp::commands::MSP_RXFAIL_CONFIG;
use uf_msp::packets::MAX_RC_CHANNELS;
use uf_msp::packets::MspFailsafeConfig;
use uf_msp::packets::MspRxConfig;
use uf_msp::packets::MspRxConfigTail;
use uf_msp::packets::MspRxExpressLrsConfig;
use uf_msp::packets::MspRxFailsafeChannel;
use uf_msp::packets::MspRxFailsafeConfig;
use uf_msp::packets::MspRxSmoothingExtension;

use super::support::FrameFixture;
use super::support::VERSIONS;
use super::support::assert_packet_roundtrip;
use super::support::decode_chunks;

const RX_CONFIG: [u8; 39] = [
    9, 0x6c, 0x07, 0xdc, 0x05, 0x4c, 0x04, 5, 0x75, 0x03, 0x43, 0x08, 2, 3, 0x14, 0x05, 6, 0x78,
    0x56, 0x34, 0x12, 8, 15, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25, 26,
];

#[test]
fn receiver_config_roundtrips_all_known_suffixes() {
    let mut config = MspRxConfig {
        serial_rx_provider: 9,
        max_check_us: 1900,
        mid_rc_us: 1500,
        min_check_us: 1100,
        spektrum_sat_bind: 5,
        rx_min_us: 885,
        rx_max_us: 2115,
        interpolation: 2,
        interpolation_interval_ms: 3,
        airmode_activate_threshold: 1300,
        spi_protocol: 6,
        spi_id: 0x12345678,
        spi_rf_channel_count: 8,
        fpv_camera_angle_degrees: 15,
        smoothing_channels: 10,
        smoothing_type: 11,
        smoothing_input_or_setpoint_cutoff_hz: 12,
        smoothing_secondary_cutoff_hz: 13,
        smoothing_input_type_or_throttle_auto_factor: 14,
        smoothing_derivative_type: 15,
        usb_hid_type: 16,
        tail: None,
    };
    let expresslrs = MspRxExpressLrsConfig {
        uid: [20, 21, 22, 23, 24, 25],
        model_id: None,
    };
    assert_packet_roundtrip(&VERSIONS, &config, RX_CONFIG.get(..30).unwrap());
    for (size, smoothing) in [
        (31, None),
        (32, Some(None)),
        (38, Some(Some(expresslrs))),
        (
            39,
            Some(Some(MspRxExpressLrsConfig {
                model_id: Some(26),
                ..expresslrs
            })),
        ),
    ] {
        config.tail = Some(MspRxConfigTail {
            smoothing_auto_factor: 17,
            smoothing: smoothing.map(|expresslrs| MspRxSmoothingExtension {
                mode: 18,
                expresslrs,
            }),
        });
        assert_eq!(config.payload_size(), size);
        assert_packet_roundtrip(&VERSIONS, &config, RX_CONFIG.get(..size).unwrap());
    }
}

#[test]
fn receiver_config_requires_complete_known_fields_and_accepts_extensions() {
    for (actual, required) in [(0, 30), (29, 30), (33, 38), (37, 38)] {
        assert_eq!(
            MspRxConfig::try_from(RX_CONFIG.get(..actual).unwrap()),
            Err(MspDecodeError::PayloadTooShort {
                command_id: MSP_RX_CONFIG,
                required,
                actual,
            })
        );
    }
    let mut extended = RX_CONFIG.to_vec();
    extended.extend_from_slice(&[0xa5, 0x5a]);
    assert_eq!(
        MspRxConfig::try_from(extended.as_slice()).unwrap(),
        MspRxConfig::try_from(RX_CONFIG.as_slice()).unwrap()
    );
}

#[test]
fn failsafe_config_roundtrips_fixed_layout() {
    let config = MspFailsafeConfig {
        delay_deciseconds: 15,
        landing_time: 60,
        throttle_us: 1300,
        switch_mode: 2,
        throttle_low_delay_deciseconds: 300,
        procedure: 1,
    };
    assert_packet_roundtrip(&VERSIONS, &config, &[15, 60, 0x14, 5, 2, 0x2c, 1, 1]);
    assert_eq!(
        MspFailsafeConfig::try_from([0; 7].as_slice()),
        Err(MspDecodeError::PayloadTooShort {
            command_id: MSP_FAILSAFE_CONFIG,
            required: 8,
            actual: 7,
        })
    );
    assert_eq!(
        MspFailsafeConfig::try_from([15, 60, 0x14, 5, 2, 0x2c, 1, 1, 0xa5].as_slice()),
        Ok(config)
    );
}

#[test]
fn receiver_failsafe_config_roundtrips_channel_records() {
    assert_packet_roundtrip(&VERSIONS, &MspRxFailsafeConfig::default(), &[]);
    let mut channels = [MspRxFailsafeChannel::new(0, 1500); MAX_RC_CHANNELS];
    let mut last = MspRxFailsafeChannel::new(2, 1500);
    last.set_value_us(2100);
    assert_eq!(
        format!("{last:?}"),
        "MspRxFailsafeChannel { mode: 2, value_us: 2100 }"
    );
    *channels.last_mut().unwrap() = last;
    let config = MspRxFailsafeConfig::new(&channels).unwrap();
    let mut payload = [0, 0xdc, 0x05].repeat(MAX_RC_CHANNELS - 1);
    payload.extend_from_slice(&[2, 0x34, 0x08]);
    assert_packet_roundtrip(&VERSIONS, &config, &payload);
    let decoded = MspRxFailsafeConfig::try_from(payload.as_slice()).unwrap();
    assert_eq!(decoded.channels(), channels);
    assert_eq!(decoded.channels().last().unwrap().value_us(), 2100);

    payload.push(0);
    assert_eq!(
        MspRxFailsafeConfig::try_from(payload.as_slice()),
        Err(MspDecodeError::InvalidPayload {
            command_id: MSP_RXFAIL_CONFIG,
        })
    );
    payload.extend_from_slice(&[0, 0]);
    assert_eq!(
        MspRxFailsafeConfig::try_from(payload.as_slice()),
        Err(MspDecodeError::CapacityExceeded {
            command_id: MSP_RXFAIL_CONFIG,
            capacity: MAX_RC_CHANNELS,
            requested: MAX_RC_CHANNELS + 1,
        })
    );
    assert_eq!(
        MspRxFailsafeConfig::new(&[last; MAX_RC_CHANNELS + 1]),
        Err(CapacityError::new(MAX_RC_CHANNELS, MAX_RC_CHANNELS + 1))
    );
}

uf_msp::msp_packet_enum! {
    #[derive(Debug, PartialEq, Eq)]
    enum ReceiverPacket {
        Rx(MspRxConfig),
        Failsafe(MspFailsafeConfig),
        ChannelFailsafe(MspRxFailsafeConfig),
    }
}

const _: () = assert!(core::mem::size_of::<ReceiverPacket>() <= 64);

#[test]
fn receiver_packets_support_selected_stream_decoding() {
    let request = FrameFixture::V1.wire(b'<', MSP_RX_CONFIG, &[]);
    let rx = FrameFixture::V1.wire(b'>', MSP_RX_CONFIG, &RX_CONFIG);
    let failsafe = FrameFixture::V1.wire(b'>', MSP_FAILSAFE_CONFIG, &[0; 8]);
    let rx_failsafe = FrameFixture::V1.wire(b'>', MSP_RXFAIL_CONFIG, &[2, 0x34, 0x08]);
    let remote_error = FrameFixture::V1.wire(b'!', MSP_RXFAIL_CONFIG, &[]);
    let packets = decode_chunks::<ReceiverPacket, 64>([
        request.as_slice(),
        &rx,
        &failsafe,
        &rx_failsafe,
        &remote_error,
    ]);
    assert!(matches!(
        packets.as_slice(),
        [
            Ok(ReceiverPacket::Rx(_)),
            Ok(ReceiverPacket::Failsafe(_)),
            Ok(ReceiverPacket::ChannelFailsafe(_)),
            Err(MspDecodeError::RemoteError {
                command_id: MSP_RXFAIL_CONFIG
            }),
        ]
    ));
}
