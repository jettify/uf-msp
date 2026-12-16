use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspFrame;
use crate::codec::PayloadReader;
use crate::commands::MSP_BOXIDS;
use crate::commands::MSP_BOXNAMES;
use crate::commands::MSP_MODE_RANGES;
use crate::commands::MSP_MODE_RANGES_EXTRA;

/// Borrowed permanent mode IDs from one Betaflight `MSP_BOXIDS` reply.
///
/// The IDs follow the order of the names in [`MspBoxNamesRef`] for the same
/// request page. Send an empty request for the first page or a single byte
/// containing the zero-based page number on firmware that supports paging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_BOXIDS")]
pub struct MspBoxIdsRef<'a> {
    ids: &'a [u8],
}

impl<'a> MspBoxIdsRef<'a> {
    /// Selects box ID replies and reports remote errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP_BOXIDS, |payload| Ok(Self::from_bytes(payload)))
    }

    /// Borrows a reply payload. Each byte is a permanent mode ID.
    #[must_use]
    pub const fn from_bytes(payload: &'a [u8]) -> Self {
        Self { ids: payload }
    }

    /// Returns the permanent IDs in wire order.
    #[must_use]
    pub const fn ids(&self) -> &'a [u8] {
        self.ids
    }
}

impl<'a> From<&'a [u8]> for MspBoxIdsRef<'a> {
    fn from(payload: &'a [u8]) -> Self {
        Self::from_bytes(payload)
    }
}

/// Borrowed Betaflight mode names from one `MSP_BOXNAMES` reply.
///
/// The names follow the order of the IDs in [`MspBoxIdsRef`] for the same
/// request page. Send an empty request for the first page or a single byte
/// containing the zero-based page number on firmware that supports paging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_BOXNAMES")]
pub struct MspBoxNamesRef<'a> {
    names: &'a str,
}

impl<'a> MspBoxNamesRef<'a> {
    /// Selects box name replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP_BOXNAMES, Self::try_from)
    }

    /// Iterates over the names in wire order.
    pub fn names(&self) -> impl DoubleEndedIterator<Item = &'a str> + 'a {
        self.names.split_terminator(';')
    }
}

impl<'a> TryFrom<&'a [u8]> for MspBoxNamesRef<'a> {
    type Error = MspDecodeError;

    /// Borrows a UTF-8 reply with semicolon-terminated names.
    ///
    /// # Errors
    ///
    /// Returns [`MspDecodeError::InvalidUtf8`] for invalid text or
    /// [`MspDecodeError::InvalidPayload`] if a nonempty reply lacks its final separator.
    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let names = PayloadReader::new(MSP_BOXNAMES, payload).read_remaining_str()?;
        if !names.is_empty() && !names.ends_with(';') {
            return Err(MspDecodeError::InvalidPayload {
                command_id: MSP_BOXNAMES,
            });
        }
        Ok(Self { names })
    }
}

const MODE_RANGE_SIZE: usize = 4;
const MODE_RANGE_EXTRA_SIZE: usize = 3;

/// One slot from a Betaflight mode range table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspModeRange {
    pub permanent_id: u8,
    /// Zero-based AUX channel index (`0` is AUX1).
    pub aux_channel_index: u8,
    /// Start of the activation range in steps of 25 µs from 900 µs.
    pub start_step: u8,
    /// End of the activation range in steps of 25 µs from 900 µs.
    pub end_step: u8,
}

/// Borrowed Betaflight `MSP_MODE_RANGES` table, with one record per slot.
///
/// Send an empty request to retrieve the table. All slots are kept in wire
/// order, including unused slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_MODE_RANGES")]
pub struct MspModeRangesRef<'a> {
    records: &'a [[u8; MODE_RANGE_SIZE]],
}

impl<'a> MspModeRangesRef<'a> {
    /// Selects mode range replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP_MODE_RANGES, Self::try_from)
    }

    /// Iterates over mode range records in slot order.
    pub fn ranges(&self) -> impl ExactSizeIterator<Item = MspModeRange> + DoubleEndedIterator + 'a {
        self.records
            .iter()
            .map(
                |&[permanent_id, aux_channel_index, start_step, end_step]| MspModeRange {
                    permanent_id,
                    aux_channel_index,
                    start_step,
                    end_step,
                },
            )
    }
}

impl<'a> TryFrom<&'a [u8]> for MspModeRangesRef<'a> {
    type Error = MspDecodeError;

    /// Borrows a reply consisting of complete four-byte records.
    ///
    /// # Errors
    ///
    /// Returns [`MspDecodeError::InvalidPayload`] for a partial record.
    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let (records, remainder) = payload.as_chunks::<MODE_RANGE_SIZE>();
        if !remainder.is_empty() {
            return Err(MspDecodeError::InvalidPayload {
                command_id: MSP_MODE_RANGES,
            });
        }
        Ok(Self { records })
    }
}

/// Supplemental logic and link fields for a Betaflight mode range slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspModeRangeExtra {
    pub permanent_id: u8,
    /// Raw firmware logic value (`0` is AND and `1` is OR).
    pub mode_logic: u8,
    /// Raw permanent ID for the linked mode.
    pub linked_to: u8,
}

/// Borrowed Betaflight `MSP_MODE_RANGES_EXTRA` table.
///
/// Send an empty request to retrieve the table. Pair entries with
/// [`MspModeRangesRef`] by slot index, since several slots can share a mode ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_MODE_RANGES_EXTRA")]
pub struct MspModeRangesExtraRef<'a> {
    records: &'a [[u8; MODE_RANGE_EXTRA_SIZE]],
}

impl<'a> MspModeRangesExtraRef<'a> {
    /// Selects supplemental mode range replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP_MODE_RANGES_EXTRA, Self::try_from)
    }

    /// Iterates over supplemental mode range records in slot order.
    pub fn ranges(
        &self,
    ) -> impl ExactSizeIterator<Item = MspModeRangeExtra> + DoubleEndedIterator + 'a {
        self.records
            .iter()
            .map(|&[permanent_id, mode_logic, linked_to]| MspModeRangeExtra {
                permanent_id,
                mode_logic,
                linked_to,
            })
    }
}

impl<'a> TryFrom<&'a [u8]> for MspModeRangesExtraRef<'a> {
    type Error = MspDecodeError;

    /// Borrows a reply with a one-byte count and that many three-byte records.
    ///
    /// # Errors
    ///
    /// Returns [`MspDecodeError::PayloadTooShort`] for a missing count or
    /// truncated table, or [`MspDecodeError::InvalidPayload`] for trailing bytes.
    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let mut reader = PayloadReader::new(MSP_MODE_RANGES_EXTRA, payload);
        let count = usize::from(reader.read_u8()?);
        let bytes = reader.read_bytes(count * MODE_RANGE_EXTRA_SIZE)?;
        if reader.remaining_len() != 0 {
            return Err(MspDecodeError::InvalidPayload {
                command_id: MSP_MODE_RANGES_EXTRA,
            });
        }
        let (records, _) = bytes.as_chunks::<MODE_RANGE_EXTRA_SIZE>();
        Ok(Self { records })
    }
}

fn decode_reply<'a, T>(
    frame: MspFrame<'a>,
    command_id: u16,
    decode: impl FnOnce(&'a [u8]) -> Result<T, MspDecodeError>,
) -> Option<Result<T, MspDecodeError>> {
    if frame.command_id() != command_id {
        return None;
    }
    match frame.direction() {
        MspDirection::Request => None,
        MspDirection::Response => Some(decode(frame.payload())),
        MspDirection::Error => Some(Err(MspDecodeError::RemoteError { command_id })),
    }
}
