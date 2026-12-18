use core::fmt;

use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_FAILSAFE_CONFIG;
use crate::commands::MSP_RX_CONFIG;
use crate::commands::MSP_RXFAIL_CONFIG;

use super::rc::MAX_RC_CHANNELS;

/// Betaflight `MSP_RX_CONFIG` response for the layouts introduced in MSP API
/// 1.41, 1.42, 1.44, 1.45, and 1.47.
///
/// Some fields were repurposed between API versions. Use the controller's
/// reported API version to interpret those raw values. Decoding ignores bytes
/// appended after the last known field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_RX_CONFIG")]
pub struct MspRxConfig {
    pub serial_rx_provider: u8,
    pub max_check_us: u16,
    pub mid_rc_us: u16,
    pub min_check_us: u16,
    pub spektrum_sat_bind: u8,
    pub rx_min_us: u16,
    pub rx_max_us: u16,
    /// Legacy RC interpolation mode, reserved since API 1.44.
    pub interpolation: u8,
    /// Legacy RC interpolation interval in milliseconds, reserved since API 1.44.
    pub interpolation_interval_ms: u8,
    /// Airmode activation threshold on the wire's 1000–2000 scale.
    pub airmode_activate_threshold: u16,
    pub spi_protocol: u8,
    pub spi_id: u32,
    pub spi_rf_channel_count: u8,
    pub fpv_camera_angle_degrees: u8,
    /// Legacy interpolation or smoothing channel selection, reserved since API 1.44.
    pub smoothing_channels: u8,
    /// Legacy RC smoothing type, reserved since API 1.44.
    pub smoothing_type: u8,
    /// Legacy input cutoff through API 1.43, then setpoint cutoff.
    pub smoothing_input_or_setpoint_cutoff_hz: u8,
    /// Derivative, feedforward, or throttle cutoff, depending on API version.
    pub smoothing_secondary_cutoff_hz: u8,
    /// Legacy input type through API 1.43, later used for the throttle auto factor.
    pub smoothing_input_type_or_throttle_auto_factor: u8,
    /// Legacy RC smoothing derivative type, reserved since API 1.44.
    pub smoothing_derivative_type: u8,
    pub usb_hid_type: u8,
    pub tail: Option<MspRxConfigTail>,
}

/// Receiver configuration fields appended in MSP API 1.42.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspRxConfigTail {
    /// Smoothing auto factor for roll, pitch, and yaw (the general auto factor on older firmware).
    pub smoothing_auto_factor: u8,
    pub smoothing: Option<MspRxSmoothingExtension>,
}

/// Receiver configuration fields appended in MSP API 1.44.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspRxSmoothingExtension {
    pub mode: u8,
    pub expresslrs: Option<MspRxExpressLrsConfig>,
}

/// ExpressLRS SPI fields appended in MSP API 1.45.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspRxExpressLrsConfig {
    pub uid: [u8; 6],
    /// Model ID byte appended in MSP API 1.47.
    pub model_id: Option<u8>,
}

impl MspRxConfigTail {
    fn read(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        Ok(Self {
            smoothing_auto_factor: reader.read_u8()?,
            smoothing: reader.read_if_remaining(1, |reader| {
                Ok(MspRxSmoothingExtension {
                    mode: reader.read_u8()?,
                    expresslrs: reader.read_if_remaining(1, |reader| {
                        Ok(MspRxExpressLrsConfig {
                            uid: reader.read_array()?,
                            model_id: reader.read_if_remaining(1, PayloadReader::read_u8)?,
                        })
                    })?,
                })
            })?,
        })
    }

    fn write(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        writer.write_u8(self.smoothing_auto_factor)?;
        if let Some(smoothing) = self.smoothing {
            writer.write_u8(smoothing.mode)?;
            if let Some(expresslrs) = smoothing.expresslrs {
                writer.write_bytes(&expresslrs.uid)?;
                if let Some(model_id) = expresslrs.model_id {
                    writer.write_u8(model_id)?;
                }
            }
        }
        Ok(())
    }
}

impl MspPayload for MspRxConfig {
    const COMMAND_ID: u16 = MSP_RX_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 30;

    fn payload_size(&self) -> usize {
        let Some(tail) = self.tail else {
            return Self::MIN_PAYLOAD_SIZE;
        };
        let Some(smoothing) = tail.smoothing else {
            return 31;
        };
        match smoothing.expresslrs {
            None => 32,
            Some(MspRxExpressLrsConfig { model_id: None, .. }) => 38,
            Some(_) => 39,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            serial_rx_provider: reader.read_u8()?,
            max_check_us: reader.read_u16()?,
            mid_rc_us: reader.read_u16()?,
            min_check_us: reader.read_u16()?,
            spektrum_sat_bind: reader.read_u8()?,
            rx_min_us: reader.read_u16()?,
            rx_max_us: reader.read_u16()?,
            interpolation: reader.read_u8()?,
            interpolation_interval_ms: reader.read_u8()?,
            airmode_activate_threshold: reader.read_u16()?,
            spi_protocol: reader.read_u8()?,
            spi_id: reader.read_u32()?,
            spi_rf_channel_count: reader.read_u8()?,
            fpv_camera_angle_degrees: reader.read_u8()?,
            smoothing_channels: reader.read_u8()?,
            smoothing_type: reader.read_u8()?,
            smoothing_input_or_setpoint_cutoff_hz: reader.read_u8()?,
            smoothing_secondary_cutoff_hz: reader.read_u8()?,
            smoothing_input_type_or_throttle_auto_factor: reader.read_u8()?,
            smoothing_derivative_type: reader.read_u8()?,
            usb_hid_type: reader.read_u8()?,
            tail: reader.read_if_remaining(1, MspRxConfigTail::read)?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.serial_rx_provider)?;
        writer.write_u16(self.max_check_us)?;
        writer.write_u16(self.mid_rc_us)?;
        writer.write_u16(self.min_check_us)?;
        writer.write_u8(self.spektrum_sat_bind)?;
        writer.write_u16(self.rx_min_us)?;
        writer.write_u16(self.rx_max_us)?;
        writer.write_u8(self.interpolation)?;
        writer.write_u8(self.interpolation_interval_ms)?;
        writer.write_u16(self.airmode_activate_threshold)?;
        writer.write_u8(self.spi_protocol)?;
        writer.write_u32(self.spi_id)?;
        writer.write_u8(self.spi_rf_channel_count)?;
        writer.write_u8(self.fpv_camera_angle_degrees)?;
        writer.write_u8(self.smoothing_channels)?;
        writer.write_u8(self.smoothing_type)?;
        writer.write_u8(self.smoothing_input_or_setpoint_cutoff_hz)?;
        writer.write_u8(self.smoothing_secondary_cutoff_hz)?;
        writer.write_u8(self.smoothing_input_type_or_throttle_auto_factor)?;
        writer.write_u8(self.smoothing_derivative_type)?;
        writer.write_u8(self.usb_hid_type)?;
        if let Some(tail) = self.tail {
            tail.write(&mut writer)?;
        }
        Ok(writer.written())
    }
}

/// Betaflight `MSP_FAILSAFE_CONFIG` response.
/// Decoding ignores bytes appended after the last known field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_FAILSAFE_CONFIG")]
pub struct MspFailsafeConfig {
    /// Delay before stage 2 failsafe, in tenths of a second.
    pub delay_deciseconds: u8,
    /// Landing time in seconds on firmware that reports `failsafe_landing_time`,
    /// or tenths of a second on older firmware that reports `failsafe_off_delay`.
    pub landing_time: u8,
    /// Throttle value for the landing procedure, in microseconds.
    pub throttle_us: u16,
    /// Raw firmware switch mode.
    pub switch_mode: u8,
    /// Low-throttle delay in tenths of a second.
    pub throttle_low_delay_deciseconds: u16,
    /// Raw firmware procedure.
    pub procedure: u8,
}

impl MspPayload for MspFailsafeConfig {
    const COMMAND_ID: u16 = MSP_FAILSAFE_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 8;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            delay_deciseconds: reader.read_u8()?,
            landing_time: reader.read_u8()?,
            throttle_us: reader.read_u16()?,
            switch_mode: reader.read_u8()?,
            throttle_low_delay_deciseconds: reader.read_u16()?,
            procedure: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.delay_deciseconds)?;
        writer.write_u8(self.landing_time)?;
        writer.write_u16(self.throttle_us)?;
        writer.write_u8(self.switch_mode)?;
        writer.write_u16(self.throttle_low_delay_deciseconds)?;
        writer.write_u8(self.procedure)?;
        Ok(writer.written())
    }
}

/// One Betaflight receiver failsafe channel record.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MspRxFailsafeChannel {
    /// Raw firmware fallback mode.
    pub mode: u8,
    // Keeping the pulse as bytes avoids per-record padding in the packet enum.
    value_le: [u8; 2],
}

impl MspRxFailsafeChannel {
    #[must_use]
    pub const fn new(mode: u8, value_us: u16) -> Self {
        Self {
            mode,
            value_le: value_us.to_le_bytes(),
        }
    }

    /// Returns the configured fallback pulse width in microseconds.
    #[must_use]
    pub const fn value_us(&self) -> u16 {
        u16::from_le_bytes(self.value_le)
    }

    /// Sets the configured fallback pulse width in microseconds.
    pub const fn set_value_us(&mut self, value_us: u16) {
        self.value_le = value_us.to_le_bytes();
    }
}

impl fmt::Debug for MspRxFailsafeChannel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MspRxFailsafeChannel")
            .field("mode", &self.mode)
            .field("value_us", &self.value_us())
            .finish()
    }
}

#[cfg(feature = "defmt")]
impl defmt::Format for MspRxFailsafeChannel {
    fn format(&self, formatter: defmt::Formatter<'_>) {
        defmt::write!(
            formatter,
            "MspRxFailsafeChannel {{ mode: {=u8}, value_us: {=u16} }}",
            self.mode,
            self.value_us()
        );
    }
}

const RXFAIL_RECORD_SIZE: usize = 3;

/// Betaflight `MSP_RXFAIL_CONFIG` response, with up to [`MAX_RC_CHANNELS`] records.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_RXFAIL_CONFIG")]
pub struct MspRxFailsafeConfig {
    channels: heapless::Vec<MspRxFailsafeChannel, MAX_RC_CHANNELS, u8>,
}

impl MspRxFailsafeConfig {
    /// Copies failsafe channel records in receiver channel order.
    ///
    /// # Errors
    /// Returns a capacity error if there are more than [`MAX_RC_CHANNELS`] records.
    pub fn new(channels: &[MspRxFailsafeChannel]) -> Result<Self, CapacityError> {
        let channels = heapless::Vec::from_slice(channels)
            .map_err(|_capacity_error| CapacityError::new(MAX_RC_CHANNELS, channels.len()))?;
        Ok(Self { channels })
    }

    /// Returns failsafe settings in receiver channel order.
    #[must_use]
    pub fn channels(&self) -> &[MspRxFailsafeChannel] {
        self.channels.as_slice()
    }
}

impl MspPayload for MspRxFailsafeConfig {
    const COMMAND_ID: u16 = MSP_RXFAIL_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        self.channels.len().saturating_mul(RXFAIL_RECORD_SIZE)
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let (records, remainder) = data.as_chunks::<RXFAIL_RECORD_SIZE>();
        if !remainder.is_empty() {
            return Err(MspDecodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            });
        }
        if records.len() > MAX_RC_CHANNELS {
            return Err(MspDecodeError::CapacityExceeded {
                command_id: Self::COMMAND_ID,
                capacity: MAX_RC_CHANNELS,
                requested: records.len(),
            });
        }
        Ok(Self {
            channels: records
                .iter()
                .map(|&[mode, low, high]| MspRxFailsafeChannel {
                    mode,
                    value_le: [low, high],
                })
                .collect(),
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        for channel in self.channels() {
            writer.write_u8(channel.mode)?;
            writer.write_bytes(&channel.value_le)?;
        }
        Ok(writer.written())
    }
}
