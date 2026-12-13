use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP2_SENSOR_GPS;
use crate::commands::MSP2_SENSOR_OPTICALFLOW_MT;
use crate::commands::MSP2_SENSOR_RANGEFINDER_LIDARMT;

/// MSPv2 rangefinder sample sent by a sensor to a flight controller (`0x1F01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_SENSOR_RANGEFINDER_LIDARMT")]
pub struct MspSensorRangefinder {
    /// Measurement quality on the wire, from 0 to 255.
    pub quality: u8,
    /// Distance in millimeters. Negative values indicate an out-of-range reading.
    pub distance_mm: i32,
}

impl MspPayload for MspSensorRangefinder {
    const COMMAND_ID: u16 = MSP2_SENSOR_RANGEFINDER_LIDARMT;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 5;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            quality: reader.read_u8()?,
            distance_mm: reader.read_i32()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.quality)?;
        writer.write_i32(self.distance_mm)?;
        Ok(writer.written())
    }
}

/// MSPv2 optical-flow sample sent by a sensor to a flight controller (`0x1F02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_SENSOR_OPTICALFLOW_MT")]
pub struct MspSensorOpticalFlow {
    /// Measurement quality on the wire, from 0 to 255.
    pub quality: u8,
    /// Signed X-axis motion in the sensor's wire units.
    pub motion_x: i32,
    /// Signed Y-axis motion in the sensor's wire units.
    pub motion_y: i32,
}

impl MspPayload for MspSensorOpticalFlow {
    const COMMAND_ID: u16 = MSP2_SENSOR_OPTICALFLOW_MT;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 9;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            quality: reader.read_u8()?,
            motion_x: reader.read_i32()?,
            motion_y: reader.read_i32()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.quality)?;
        writer.write_i32(self.motion_x)?;
        writer.write_i32(self.motion_y)?;
        Ok(writer.written())
    }
}

/// MSPv2 GPS sample sent by a sensor to a flight controller (`0x1F03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_SENSOR_GPS")]
pub struct MspSensorGps {
    /// Sensor instance number.
    pub instance: u8,
    /// GPS week number, or `0xFFFF` when unavailable.
    pub gps_week: u16,
    /// Milliseconds since the start of the GPS week.
    pub time_of_week_ms: u32,
    /// Receiver fix type as reported on the wire.
    pub fix_type: u8,
    pub satellites_in_view: u8,
    pub horizontal_position_accuracy_cm: u16,
    pub vertical_position_accuracy_cm: u16,
    pub horizontal_velocity_accuracy_cm_s: u16,
    /// Horizontal dilution of precision multiplied by 100.
    pub hdop_centi: u16,
    /// Longitude in degrees multiplied by 10⁷.
    pub longitude_e7: i32,
    /// Latitude in degrees multiplied by 10⁷.
    pub latitude_e7: i32,
    /// Altitude above mean sea level in centimeters.
    pub msl_altitude_cm: i32,
    pub velocity_north_cm_s: i32,
    pub velocity_east_cm_s: i32,
    pub velocity_down_cm_s: i32,
    /// Course over ground in centidegrees.
    pub ground_course_centidegrees: u16,
    /// True yaw in centidegrees, or `0xFFFF` when unavailable.
    pub true_yaw_centidegrees: u16,
    /// Calendar year as reported by the sensor.
    pub year: u16,
    /// Calendar month as reported by the sensor.
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl MspPayload for MspSensorGps {
    const COMMAND_ID: u16 = MSP2_SENSOR_GPS;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 52;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            instance: reader.read_u8()?,
            gps_week: reader.read_u16()?,
            time_of_week_ms: reader.read_u32()?,
            fix_type: reader.read_u8()?,
            satellites_in_view: reader.read_u8()?,
            horizontal_position_accuracy_cm: reader.read_u16()?,
            vertical_position_accuracy_cm: reader.read_u16()?,
            horizontal_velocity_accuracy_cm_s: reader.read_u16()?,
            hdop_centi: reader.read_u16()?,
            longitude_e7: reader.read_i32()?,
            latitude_e7: reader.read_i32()?,
            msl_altitude_cm: reader.read_i32()?,
            velocity_north_cm_s: reader.read_i32()?,
            velocity_east_cm_s: reader.read_i32()?,
            velocity_down_cm_s: reader.read_i32()?,
            ground_course_centidegrees: reader.read_u16()?,
            true_yaw_centidegrees: reader.read_u16()?,
            year: reader.read_u16()?,
            month: reader.read_u8()?,
            day: reader.read_u8()?,
            hour: reader.read_u8()?,
            minute: reader.read_u8()?,
            second: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.instance)?;
        writer.write_u16(self.gps_week)?;
        writer.write_u32(self.time_of_week_ms)?;
        writer.write_u8(self.fix_type)?;
        writer.write_u8(self.satellites_in_view)?;
        writer.write_u16(self.horizontal_position_accuracy_cm)?;
        writer.write_u16(self.vertical_position_accuracy_cm)?;
        writer.write_u16(self.horizontal_velocity_accuracy_cm_s)?;
        writer.write_u16(self.hdop_centi)?;
        writer.write_i32(self.longitude_e7)?;
        writer.write_i32(self.latitude_e7)?;
        writer.write_i32(self.msl_altitude_cm)?;
        writer.write_i32(self.velocity_north_cm_s)?;
        writer.write_i32(self.velocity_east_cm_s)?;
        writer.write_i32(self.velocity_down_cm_s)?;
        writer.write_u16(self.ground_course_centidegrees)?;
        writer.write_u16(self.true_yaw_centidegrees)?;
        writer.write_u16(self.year)?;
        writer.write_u8(self.month)?;
        writer.write_u8(self.day)?;
        writer.write_u8(self.hour)?;
        writer.write_u8(self.minute)?;
        writer.write_u8(self.second)?;
        Ok(writer.written())
    }
}
