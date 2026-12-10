use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_MOTOR_CONFIG;
use crate::commands::MSP_MOTOR_TELEMETRY;

/// Motor configuration reported by Betaflight and AM32 ESCSim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspMotorConfig {
    /// Legacy minimum throttle. Newer Betaflight versions send zero here.
    pub min_throttle: u16,
    pub max_throttle: u16,
    pub min_command: u16,
    pub extended: Option<MspMotorConfigExtended>,
}

/// Motor count and telemetry settings added in Betaflight MSP API 1.42.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspMotorConfigExtended {
    pub motor_count: u8,
    pub motor_pole_count: u8,
    pub dshot_telemetry_enabled: bool,
    pub esc_sensor_enabled: bool,
    /// Motor KV field added in API 1.49, as transmitted.
    pub motor_kv: Option<u16>,
}

impl MspPayload for MspMotorConfig {
    const COMMAND_ID: u16 = MSP_MOTOR_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 6;

    fn payload_size(&self) -> usize {
        match self.extended {
            None => 6,
            Some(MspMotorConfigExtended { motor_kv: None, .. }) => 10,
            Some(_) => 12,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let min_throttle = reader.read_u16()?;
        let max_throttle = reader.read_u16()?;
        let min_command = reader.read_u16()?;
        let extended = if reader.remaining_len() == 0 {
            None
        } else {
            Some(MspMotorConfigExtended {
                motor_count: reader.read_u8()?,
                motor_pole_count: reader.read_u8()?,
                dshot_telemetry_enabled: reader.read_bool()?,
                esc_sensor_enabled: reader.read_bool()?,
                motor_kv: (reader.remaining_len() > 0)
                    .then(|| reader.read_u16())
                    .transpose()?,
            })
        };

        Ok(Self {
            min_throttle,
            max_throttle,
            min_command,
            extended,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u16(self.min_throttle)?;
        writer.write_u16(self.max_throttle)?;
        writer.write_u16(self.min_command)?;
        if let Some(extended) = self.extended {
            writer.write_u8(extended.motor_count)?;
            writer.write_u8(extended.motor_pole_count)?;
            writer.write_bool(extended.dshot_telemetry_enabled)?;
            writer.write_bool(extended.esc_sensor_enabled)?;
            if let Some(motor_kv) = extended.motor_kv {
                writer.write_u16(motor_kv)?;
            }
        }
        Ok(writer.written())
    }
}

/// A per-motor telemetry record from Betaflight or AM32 ESCSim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspMotorTelemetryEntry {
    pub rpm: u32,
    /// Invalid packet percentage in hundredths of a percent.
    pub invalid_packet_centipercent: u16,
    pub temperature_celsius: u8,
    /// Raw ESC voltage field. Its scale depends on the firmware and telemetry source.
    pub voltage_raw: u16,
    /// Raw ESC current field. Its scale depends on the firmware and telemetry source.
    pub current_raw: u16,
    pub consumption_mah: u16,
}

const MOTOR_TELEMETRY_ENTRY_SIZE: usize = 13;

/// Borrowed motor telemetry with support for the full wire motor count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspMotorTelemetryRef<'a> {
    records: &'a [u8],
}

impl<'a> MspMotorTelemetryRef<'a> {
    /// Selects motor telemetry replies and reports remote or payload errors.
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        if frame.command_id() != MSP_MOTOR_TELEMETRY {
            return None;
        }
        match frame.direction() {
            MspDirection::Request => None,
            MspDirection::Response => Some(Self::try_from(frame.payload())),
            MspDirection::Error => Some(Err(MspDecodeError::RemoteError {
                command_id: MSP_MOTOR_TELEMETRY,
            })),
        }
    }

    /// Iterates over telemetry records in motor order.
    pub fn motors(
        &self,
    ) -> impl ExactSizeIterator<Item = MspMotorTelemetryEntry> + DoubleEndedIterator + 'a {
        let (records, _) = self.records.as_chunks::<MOTOR_TELEMETRY_ENTRY_SIZE>();
        records.iter().map(
            |&[r0, r1, r2, r3, i0, i1, temperature, v0, v1, c0, c1, m0, m1]| {
                MspMotorTelemetryEntry {
                    rpm: u32::from_le_bytes([r0, r1, r2, r3]),
                    invalid_packet_centipercent: u16::from_le_bytes([i0, i1]),
                    temperature_celsius: temperature,
                    voltage_raw: u16::from_le_bytes([v0, v1]),
                    current_raw: u16::from_le_bytes([c0, c1]),
                    consumption_mah: u16::from_le_bytes([m0, m1]),
                }
            },
        )
    }
}

impl<'a> TryFrom<&'a [u8]> for MspMotorTelemetryRef<'a> {
    type Error = MspDecodeError;

    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let mut reader = PayloadReader::new(MSP_MOTOR_TELEMETRY, payload);
        let count = usize::from(reader.read_u8()?);
        let records = reader.read_bytes(count * MOTOR_TELEMETRY_ENTRY_SIZE)?;
        if reader.remaining_len() != 0 {
            return Err(MspDecodeError::InvalidPayload {
                command_id: MSP_MOTOR_TELEMETRY,
            });
        }
        Ok(Self { records })
    }
}

/// Capacity of the owned motor telemetry type, matching AM32 ESCSim and
/// standard Betaflight targets.
pub const MAX_MOTOR_TELEMETRY_ENTRIES: usize = 8;

/// Owned motor telemetry for typed parsing, storage, and encoding.
///
/// Use [`MspMotorTelemetryRef`] to iterate over the reply directly from a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspMotorTelemetry {
    motors: heapless::Vec<MspMotorTelemetryEntry, MAX_MOTOR_TELEMETRY_ENTRIES, u8>,
}

impl MspMotorTelemetry {
    /// Copies telemetry records in motor order.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the slice exceeds [`MAX_MOTOR_TELEMETRY_ENTRIES`].
    pub fn new(motors: &[MspMotorTelemetryEntry]) -> Result<Self, CapacityError> {
        Ok(Self {
            motors: heapless::Vec::from_slice(motors).map_err(|_capacity_error| {
                CapacityError::new(MAX_MOTOR_TELEMETRY_ENTRIES, motors.len())
            })?,
        })
    }

    /// Returns telemetry records in motor order.
    #[must_use]
    pub fn motors(&self) -> &[MspMotorTelemetryEntry] {
        self.motors.as_slice()
    }
}

impl MspPayload for MspMotorTelemetry {
    const COMMAND_ID: u16 = MSP_MOTOR_TELEMETRY;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        Self::MIN_PAYLOAD_SIZE
            .saturating_add(self.motors.len().saturating_mul(MOTOR_TELEMETRY_ENTRY_SIZE))
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let view = MspMotorTelemetryRef::try_from(data)?;
        let entries = view.motors();
        let count = entries.len();
        if count > MAX_MOTOR_TELEMETRY_ENTRIES {
            return Err(MspDecodeError::CapacityExceeded {
                command_id: Self::COMMAND_ID,
                capacity: MAX_MOTOR_TELEMETRY_ENTRIES,
                requested: count,
            });
        }
        Ok(Self {
            motors: entries.collect(),
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        let count = self.motors.len();
        writer.write_u8(u8::try_from(count).map_err(|_length_conversion_error| {
            MspEncodeError::PayloadTooLarge {
                max: usize::from(u8::MAX),
                actual: count,
            }
        })?)?;
        for motor in &self.motors {
            writer.write_u32(motor.rpm)?;
            writer.write_u16(motor.invalid_packet_centipercent)?;
            writer.write_u8(motor.temperature_celsius)?;
            writer.write_u16(motor.voltage_raw)?;
            writer.write_u16(motor.current_raw)?;
            writer.write_u16(motor.consumption_mah)?;
        }
        Ok(writer.written())
    }
}
