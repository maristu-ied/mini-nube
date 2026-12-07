use csv::StringRecord;

use super::{column_index, parse_bool, parse_float, parse_int, parse_timestamp};
use crate::error::CsvError;
use mini_nube_data_models::SensorRecord;

pub(crate) struct SensorParser {
    datetime: usize,
    main_battery: usize,
    internal_temp: usize,
    wind_speed: usize,
    wind_direction: usize,
    wind_level: usize,
    snow_level: usize,
    irradiance: usize,
    wind_alarm: usize,
    gusty_wind_alarm: usize,
    snow_alarm: usize,
    snow_sensor_com_error: usize,
}

impl SensorParser {
    pub(crate) fn new(headers: &StringRecord) -> Result<Self, CsvError> {
        Ok(Self {
            datetime: column_index(headers, "datetime")?,
            main_battery: column_index(headers, "main_battery")?,
            internal_temp: column_index(headers, "internal_temp")?,
            wind_speed: column_index(headers, "wind_speed")?,
            wind_direction: column_index(headers, "wind_direction")?,
            wind_level: column_index(headers, "wind_level")?,
            snow_level: column_index(headers, "snow_level")?,
            irradiance: column_index(headers, "irradiance")?,
            wind_alarm: column_index(headers, "wind_alarm")?,
            gusty_wind_alarm: column_index(headers, "gusty_wind_alarm")?,
            snow_alarm: column_index(headers, "snow_alarm")?,
            snow_sensor_com_error: column_index(headers, "snow_sensor_com_error")?,
        })
    }

    pub(crate) fn parse(&self, record: &StringRecord) -> Result<SensorRecord, CsvError> {
        Ok(SensorRecord {
            timestamp: parse_timestamp(record.get(self.datetime).unwrap_or_default())?,
            main_battery: parse_int(record.get(self.main_battery).unwrap_or_default())?,
            internal_temp: parse_float(record.get(self.internal_temp).unwrap_or_default())?,
            wind_speed: parse_float(record.get(self.wind_speed).unwrap_or_default())?,
            wind_direction: parse_float(record.get(self.wind_direction).unwrap_or_default())?,
            wind_level: parse_int(record.get(self.wind_level).unwrap_or_default())?,
            snow_level: parse_float(record.get(self.snow_level).unwrap_or_default())?,
            irradiance: parse_int(record.get(self.irradiance).unwrap_or_default())?,
            wind_alarm: parse_bool(record.get(self.wind_alarm).unwrap_or_default())?,
            gusty_wind_alarm: parse_bool(record.get(self.gusty_wind_alarm).unwrap_or_default())?,
            snow_alarm: parse_bool(record.get(self.snow_alarm).unwrap_or_default())?,
            snow_sensor_com_error: parse_bool(
                record.get(self.snow_sensor_com_error).unwrap_or_default(),
            )?,
        })
    }
}
