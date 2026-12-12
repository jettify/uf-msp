mod backpack;
mod displayport;
mod empty;
mod info;
mod motor;
mod osd;
mod passthrough;
mod power;
mod rc;
mod sensors;
mod telemetry;
mod vtx;

pub use backpack::MAX_BACKPACK_HEAD_TRACKING_CHANNELS;
pub use backpack::MspBackpackSetHeadTracking;
pub use backpack::MspBackpackSetPtr;
pub use backpack::MspBackpackSetRecordingState;
pub use displayport::MAX_DISPLAYPORT_GLYPHS;
pub use displayport::MspDisplayPort;
pub use displayport::MspDisplayPortWriteString;
pub use displayport::MspDisplayPortWriteStringRef;
pub use displayport::MspOsdCanvas;
pub use displayport::MspSetOsdCanvas;
pub use empty::MspAck;
pub use empty::MspRequest;
pub use info::MAX_BUILD_OPTIONS;
pub use info::MAX_CRAFT_NAME_LEN;
pub use info::MAX_FLIGHT_MODE_EXT_BYTES;
pub use info::MspApiVersion;
pub use info::MspBoardInfo;
pub use info::MspBuildInfo;
pub use info::MspFcVariant;
pub use info::MspFcVersion;
pub use info::MspFeatureConfig;
pub use info::MspName;
pub use info::MspPx4Status;
pub use info::MspRebootRequest;
pub use info::MspRebootResponse;
pub use info::MspSetName;
pub use info::MspStatus;
pub use info::MspStatusEx;
pub use info::MspStatusExtended;
pub use info::MspStatusTail;
pub use info::MspUid;
pub use motor::MAX_MOTOR_TELEMETRY_ENTRIES;
pub use motor::MspMotorConfig;
pub use motor::MspMotorConfigExtended;
pub use motor::MspMotorTelemetry;
pub use motor::MspMotorTelemetryEntry;
pub use motor::MspMotorTelemetryRef;
pub use osd::MAX_OSD_ITEMS;
pub use osd::MAX_OSD_STATS;
pub use osd::MAX_OSD_TIMERS;
pub use osd::MspOsdConfig;
pub use osd::MspOsdConfigExtended;
pub use osd::MspSetOsdConfig;
pub use osd::MspSetOsdGeneralConfig;
pub use passthrough::MspSetPassthroughRequest;
pub use passthrough::MspSetPassthroughResponse;
pub use power::MspAnalog;
pub use power::MspBatteryProfile;
pub use power::MspBatteryProfileRequest;
pub use power::MspBatteryState;
pub use rc::MAX_RC_CHANNELS;
pub use rc::MspRc;
pub use rc::MspRxMap;
pub use rc::MspSetRawRc;
pub use sensors::MspSensorGps;
pub use sensors::MspSensorOpticalFlow;
pub use sensors::MspSensorRangefinder;
pub use telemetry::MspAltitude;
pub use telemetry::MspAltitudeWithBarometer;
pub use telemetry::MspAttitude;
pub use telemetry::MspCompGps;
pub use telemetry::MspPx4RawGps;
pub use telemetry::MspRawGps;
pub use telemetry::MspRawGpsDop;
pub use telemetry::MspRawGpsExtended;
pub use telemetry::MspRawImu;
pub use vtx::MspSetVtxConfig;
pub use vtx::MspSetVtxDisarm;
pub use vtx::MspSetVtxPitMode;
pub use vtx::MspSetVtxPower;
pub use vtx::MspSetVtxTable;
pub use vtx::MspSetVtxTuning;
pub use vtx::MspVtxConfig;
pub use vtx::MspVtxConfigExtension;
pub use vtx::MspVtxTableDimensions;

use crate::MspDecode;
use crate::MspDecodeError;
use crate::MspParser;
use crate::MspPayload;

// Generates `TryFrom<&[u8]>` delegating to `MspPayload::from_bytes`.
macro_rules! impl_try_from_bytes {
    ($( $ty:ty ),* $(,)?) => {
        $(
            impl TryFrom<&[u8]> for $ty {
                type Error = MspDecodeError;

                fn try_from(payload: &[u8]) -> Result<Self, Self::Error> {
                    <$ty as MspPayload>::from_bytes(payload)
                }
            }
        )*
    };
}

impl_try_from_bytes!(
    MspAltitude,
    MspAltitudeWithBarometer,
    MspAnalog,
    MspApiVersion,
    MspAttitude,
    MspBackpackSetHeadTracking,
    MspBackpackSetPtr,
    MspBackpackSetRecordingState,
    MspBatteryProfile,
    MspBatteryProfileRequest,
    MspBatteryState,
    MspBoardInfo,
    MspBuildInfo,
    MspCompGps,
    MspDisplayPort,
    MspFcVariant,
    MspFcVersion,
    MspFeatureConfig,
    MspMotorConfig,
    MspMotorTelemetry,
    MspName,
    MspOsdCanvas,
    MspOsdConfig,
    MspPx4RawGps,
    MspPx4Status,
    MspRawGps,
    MspRawImu,
    MspRc,
    MspRebootRequest,
    MspRebootResponse,
    MspRxMap,
    MspSensorGps,
    MspSensorOpticalFlow,
    MspSensorRangefinder,
    MspSetName,
    MspSetOsdCanvas,
    MspSetOsdConfig,
    MspSetPassthroughRequest,
    MspSetPassthroughResponse,
    MspSetRawRc,
    MspSetVtxConfig,
    MspStatus,
    MspStatusEx,
    MspUid,
    MspVtxConfig,
);

impl<const N: usize> MspParser<N> {
    /// Decodes matching frames and skips unrelated frames.
    ///
    /// Matching payload errors and remote error replies are yielded as `Err`.
    /// The iterator can continue after an error. Incomplete input is buffered
    /// according to [`Self::next`]; create a new iterator for the next chunk.
    /// Dropping the iterator early leaves the input cursor at the first
    /// unconsumed byte.
    pub fn decode_matching<T: MspDecode>(
        &mut self,
        input: &mut &[u8],
    ) -> impl core::iter::FusedIterator<Item = Result<T, MspDecodeError>> {
        core::iter::from_fn(move || {
            while let Some(frame) = self.next(input) {
                if let Some(result) = T::decode_frame(frame) {
                    return Some(result);
                }
            }
            None
        })
        .fuse()
    }
}

pub mod __private {
    /// Rejects repeated `(command ID, direction)` pairs in `msp_packet_enum!`.
    pub const fn assert_unique_variants(mut variants: &[(u16, u8)]) {
        while let Some((&(command, direction), remaining)) = variants.split_first() {
            let mut others = remaining;
            while let Some((&(other_command, other_direction), rest)) = others.split_first() {
                assert!(
                    command != other_command || direction != other_direction,
                    "msp_packet_enum!: duplicate command and direction",
                );
                others = rest;
            }
            variants = remaining;
        }
    }
}

/// Defines an enum and implements [`MspDecode`] for its payload variants.
///
/// Each variant wraps one [`MspPayload`]. Variants may share a command ID
/// when their directions differ. Variants can have doc comments and attributes.
/// Apply conditional compilation attributes to the macro invocation to gate
/// the enum and its implementation together.
///
/// ```compile_fail
/// uf_msp::msp_packet_enum! {
///     enum DuplicatePackets {
///         First(uf_msp::MspAttitude),
///         Second(uf_msp::MspAttitude),
///     }
/// }
/// ```
#[macro_export]
macro_rules! msp_packet_enum {
    (
        $(#[$attr:meta])*
        $vis:vis enum $name:ident {
            $($(#[$variant_attr:meta])* $variant:ident($payload:ty)),+ $(,)?
        }
    ) => {
        $(#[$attr])*
        $vis enum $name {
            $($(#[$variant_attr])* $variant($payload)),+
        }

        const _: () = $crate::__private::assert_unique_variants(&[
            $((
                <$payload as $crate::MspPayload>::COMMAND_ID,
                <$payload as $crate::MspPayload>::DIRECTION as u8,
            )),+
        ]);

        impl $crate::MspDecode for $name {
            fn decode_frame(
                frame: $crate::MspFrame<'_>,
            ) -> ::core::option::Option<::core::result::Result<Self, $crate::MspDecodeError>> {
                $(
                    if let ::core::option::Option::Some(result) =
                        <$payload as $crate::MspDecode>::decode_frame(frame)
                    {
                        return ::core::option::Option::Some(result.map(Self::$variant));
                    }
                )+
                ::core::option::Option::None
            }
        }
    };
}
