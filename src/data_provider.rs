use crate::data::{parse_data, DataSnapshot, MAX_DATA_BYTES};
use std::error::Error;
use std::fs;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;

/// Supplies one JSON document for a render/update operation.
pub trait DataProvider {
    fn provide_json(&self) -> AppResult<Option<String>>;
}

/// Reads the configured JSON file each time the provider is called.
pub struct JsonFileProvider<'a> {
    path: &'a Path,
}

impl<'a> JsonFileProvider<'a> {
    pub fn new(path: &'a Path) -> Self {
        Self { path }
    }
}

impl DataProvider for JsonFileProvider<'_> {
    fn provide_json(&self) -> AppResult<Option<String>> {
        let metadata = fs::metadata(self.path)
            .map_err(|error| format!("cannot read {}: {error}", self.path.display()))?;
        if metadata.len() > MAX_DATA_BYTES {
            return Err(format!(
                "{} exceeds the {} byte JSON input limit",
                self.path.display(),
                MAX_DATA_BYTES
            )
            .into());
        }
        let json = fs::read_to_string(self.path)
            .map_err(|error| format!("cannot read {}: {error}", self.path.display()))?;
        Ok(Some(json))
    }
}

/// Represents an invocation that has no data document configured.
pub struct EmptyDataProvider;

impl DataProvider for EmptyDataProvider {
    fn provide_json(&self) -> AppResult<Option<String>> {
        Ok(None)
    }
}

/// Applies the shared JSON reader to the document returned by any provider.
pub fn read_snapshot(provider: &impl DataProvider) -> AppResult<Option<DataSnapshot>> {
    provider
        .provide_json()?
        .map(|json| parse_data(&json))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::{read_snapshot, DataProvider, EmptyDataProvider, JsonFileProvider};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_path(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "wallpaper-dashboard-provider-{}-{label}-{nonce}.json",
            std::process::id()
        ))
    }

    #[test]
    fn empty_provider_returns_no_snapshot() {
        let snapshot = read_snapshot(&EmptyDataProvider).unwrap();
        assert!(snapshot.is_none());
    }

    #[test]
    fn file_provider_reads_the_current_contents_each_time() {
        let path = temporary_path("reload");
        fs::write(&path, "first").unwrap();
        let provider = JsonFileProvider::new(&path);
        assert_eq!(provider.provide_json().unwrap().as_deref(), Some("first"));

        fs::write(&path, "second").unwrap();
        assert_eq!(provider.provide_json().unwrap().as_deref(), Some("second"));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn file_provider_reports_a_missing_path() {
        let path = temporary_path("missing");
        let error = JsonFileProvider::new(&path).provide_json().unwrap_err();
        assert!(error.to_string().contains(&path.display().to_string()));
    }

    #[test]
    fn snapshot_reader_rejects_invalid_document_from_provider() {
        struct InvalidJsonProvider;
        impl DataProvider for InvalidJsonProvider {
            fn provide_json(&self) -> Result<Option<String>, Box<dyn std::error::Error>> {
                Ok(Some("{".to_owned()))
            }
        }

        assert!(read_snapshot(&InvalidJsonProvider).is_err());
    }
}
