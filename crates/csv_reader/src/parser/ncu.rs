use csv::StringRecord;

use super::{column_index, parse_bool, parse_timestamp};
use crate::error::CsvError;
use mini_nube_data_models::NcuRecord;

pub(crate) struct NcuParser {
    datetime: usize,
    mqtt_online: usize,
    gw1_online: usize,
    gw2_online: usize,
    ups_power_ok: usize,
    ups_battery_low: usize,
    stop_button: usize,
    bluetooth_enabled: usize,
}

impl NcuParser {
    pub(crate) fn new(headers: &StringRecord) -> Result<Self, CsvError> {
        Ok(Self {
            datetime: column_index(headers, "datetime")?,
            mqtt_online: column_index(headers, "mqtt_online")?,
            gw1_online: column_index(headers, "gw1_online")?,
            gw2_online: column_index(headers, "gw2_online")?,
            ups_power_ok: column_index(headers, "ups_power_ok")?,
            ups_battery_low: column_index(headers, "ups_battery_low")?,
            stop_button: column_index(headers, "stop_button")?,
            bluetooth_enabled: column_index(headers, "bluetooth_enabled")?,
        })
    }

    pub(crate) fn parse(&self, record: &StringRecord) -> Result<NcuRecord, CsvError> {
        Ok(NcuRecord {
            timestamp: parse_timestamp(record.get(self.datetime).unwrap_or_default())?,
            mqtt_online: parse_bool(record.get(self.mqtt_online).unwrap_or_default())?,
            gw1_online: parse_bool(record.get(self.gw1_online).unwrap_or_default())?,
            gw2_online: parse_bool(record.get(self.gw2_online).unwrap_or_default())?,
            ups_power_ok: parse_bool(record.get(self.ups_power_ok).unwrap_or_default())?,
            ups_battery_low: parse_bool(record.get(self.ups_battery_low).unwrap_or_default())?,
            stop_button: parse_bool(record.get(self.stop_button).unwrap_or_default())?,
            bluetooth_enabled: parse_bool(record.get(self.bluetooth_enabled).unwrap_or_default())?,
        })
    }
}
