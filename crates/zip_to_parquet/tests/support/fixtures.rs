use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use arrow::record_batch::RecordBatch;
use mini_nube_zip_to_parquet::{ingest_directory, IngestSummary, ZipToParquetError};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const HEADER: &str = "datetime;mqtt_online;gw1_online;gw2_online;ups_power_ok;ups_battery_low;stop_button;bluetooth_enabled\n";
pub const ROW: &str = "2026-07-29 00:00:00;true;false;1;verdadero;0;falso;TRUE\n";
pub const SENSOR_HEADER: &str = "datetime;main_battery;internal_temp;wind_speed;wind_direction;wind_level;snow_level;irradiance;wind_alarm;gusty_wind_alarm;snow_alarm;snow_sensor_com_error\n";
pub const SENSOR_ROW: &str = "2026-07-29 00:00:00;12000;21.5;2.5;180.5;2;0.25;800;true;false;1;0\n";
pub const TCU_HEADER: &str = "datetime;main_state;backtracking;wind_from_east;active_security_position;angle;target_angle;soc;remaining_capacity;ps_voltage;ps_current;voltage;current;motor_voltage;motor_current;motor_current_peak;motor_state;motor_pwm;daily_motor_power_consumption;pcb_temp;battery_temp;alarms_1;alarms_2;hw_alarms;system_monitor_status;system_monitor_flags;power_section_alarms\n";
pub const TCU_ROW: &str = "2026-07-29 00:00:00;AUTO;true;false;1;2.5;3.5;4;5;6;7;8;9;10;11;12;OFF;13.5;14;15.5;16.5;17;18;19;20;21;22\n";

pub struct Fixture {
    pub temp: TempDir,
    pub input: PathBuf,
    pub output: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("input");
        let output = temp.path().join("output");
        fs::create_dir(&input).unwrap();
        fs::create_dir(&output).unwrap();
        Self {
            temp,
            input,
            output,
        }
    }

    pub fn zip(&self, name: &str, entries: &[(&str, &str)]) {
        write_zip(&self.input.join(name), entries);
    }

    pub fn run(&self) -> Result<IngestSummary, ZipToParquetError> {
        ingest_directory(&self.input, &self.output, "PLANTA", "NCU_1")
    }

    pub fn target(&self, kind: &str, date: &str) -> PathBuf {
        self.output
            .join(kind)
            .join("PLANTA")
            .join("NCU_1")
            .join(date.replace('-', "/"))
            .join("data.parquet")
    }
}

pub fn csv(rows: &str) -> String {
    format!("{HEADER}{rows}")
}

pub fn sensor_csv(rows: &str) -> String {
    format!("{SENSOR_HEADER}{rows}")
}

pub fn write_zip(path: &Path, entries: &[(&str, &str)]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

pub fn read_parquet(path: &Path) -> Vec<RecordBatch> {
    ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap())
        .unwrap()
        .with_batch_size(1024)
        .build()
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
