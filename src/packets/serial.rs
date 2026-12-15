use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspFrame;
use crate::codec::PayloadReader;
use crate::commands::MSP_CF_SERIAL_CONFIG;
use crate::commands::MSP2_COMMON_SERIAL_CONFIG;

const LEGACY_PORT_SIZE: usize = 7;
const V2_PORT_SIZE: usize = 9;

/// One serial port reported by Betaflight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSerialPortConfig {
    /// Firmware's numeric serial port identifier.
    pub identifier: u8,
    /// Reported port functions. The legacy reply supplies only the low 16 bits.
    /// Some Betaflight builds return zero for every port.
    pub function_mask: u32,
    /// Index into the firmware's baud rate table.
    pub msp_baud_index: u8,
    pub gps_baud_index: u8,
    pub telemetry_baud_index: u8,
    pub blackbox_baud_index: u8,
}

/// Borrowed Betaflight serial-port configuration from either MSP query.
///
/// Send an empty request using the corresponding command ID. Decode the response
/// with [`Self::decode_frame`] and iterate over its port records without allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_CF_SERIAL_CONFIG")]
#[doc(alias = "MSP2_COMMON_SERIAL_CONFIG")]
pub struct MspSerialConfigRef<'a> {
    records: SerialConfigRecords<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum SerialConfigRecords<'a> {
    Legacy(&'a [[u8; LEGACY_PORT_SIZE]]),
    V2(&'a [[u8; V2_PORT_SIZE]]),
}

impl<'a> MspSerialConfigRef<'a> {
    /// Selects serial configuration replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        let command_id = frame.command_id();
        if !matches!(command_id, MSP_CF_SERIAL_CONFIG | MSP2_COMMON_SERIAL_CONFIG) {
            return None;
        }
        match frame.direction() {
            MspDirection::Request => None,
            MspDirection::Response => Some(Self::from_bytes(command_id, frame.payload())),
            MspDirection::Error => Some(Err(MspDecodeError::RemoteError { command_id })),
        }
    }

    /// Validates a legacy or MSPv2 serial configuration response payload.
    ///
    /// # Errors
    ///
    /// Returns [`MspDecodeError::UnsupportedCommand`] for an unrelated command,
    /// [`MspDecodeError::PayloadTooShort`] if an MSPv2 reply is missing its count
    /// or has fewer bytes than the count requires, or
    /// [`MspDecodeError::InvalidPayload`] for an incomplete legacy record or
    /// extra bytes after the MSPv2 records.
    pub fn from_bytes(command_id: u16, payload: &'a [u8]) -> Result<Self, MspDecodeError> {
        let records = match command_id {
            MSP_CF_SERIAL_CONFIG => {
                let (records, remainder) = payload.as_chunks::<LEGACY_PORT_SIZE>();
                if !remainder.is_empty() {
                    return Err(MspDecodeError::InvalidPayload { command_id });
                }
                SerialConfigRecords::Legacy(records)
            }
            MSP2_COMMON_SERIAL_CONFIG => {
                let mut reader = PayloadReader::new(command_id, payload);
                let count = usize::from(reader.read_u8()?);
                let bytes = reader.read_bytes(count * V2_PORT_SIZE)?;
                if reader.remaining_len() != 0 {
                    return Err(MspDecodeError::InvalidPayload { command_id });
                }
                let (records, _) = bytes.as_chunks::<V2_PORT_SIZE>();
                SerialConfigRecords::V2(records)
            }
            _ => return Err(MspDecodeError::UnsupportedCommand { command_id }),
        };
        Ok(Self { records })
    }

    /// Returns the command ID that selected the wire layout.
    ///
    /// The legacy command carries 16-bit function masks. The MSPv2 command
    /// carries 32-bit function masks.
    #[must_use]
    pub const fn command_id(&self) -> u16 {
        match self.records {
            SerialConfigRecords::Legacy(_) => MSP_CF_SERIAL_CONFIG,
            SerialConfigRecords::V2(_) => MSP2_COMMON_SERIAL_CONFIG,
        }
    }

    /// Iterates over the ports in the order reported by the controller.
    pub fn ports(&self) -> impl DoubleEndedIterator<Item = MspSerialPortConfig> + 'a {
        let (legacy, v2) = match self.records {
            SerialConfigRecords::Legacy(records) => (records, &[] as &[_]),
            SerialConfigRecords::V2(records) => (&[] as &[_], records),
        };
        let legacy = legacy
            .iter()
            .map(
                |&[identifier, m0, m1, msp, gps, telemetry, blackbox]| MspSerialPortConfig {
                    identifier,
                    function_mask: u32::from(u16::from_le_bytes([m0, m1])),
                    msp_baud_index: msp,
                    gps_baud_index: gps,
                    telemetry_baud_index: telemetry,
                    blackbox_baud_index: blackbox,
                },
            );
        let v2 = v2.iter().map(
            |&[identifier, m0, m1, m2, m3, msp, gps, telemetry, blackbox]| MspSerialPortConfig {
                identifier,
                function_mask: u32::from_le_bytes([m0, m1, m2, m3]),
                msp_baud_index: msp,
                gps_baud_index: gps,
                telemetry_baud_index: telemetry,
                blackbox_baud_index: blackbox,
            },
        );
        legacy.chain(v2)
    }
}
