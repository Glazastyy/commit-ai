use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const MODEL_REVISION: &str = "8c9e234f2068fa6a6f3ed171926b367e65cef160";

#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub id: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

pub const MODEL_CATALOG: [Model; 3] = [
    Model {
        id: "qwen-0.8b",
        label: "Qwen3.5 0.8B · 1.2 GB · recommended",
        filename: "Qwen3.5-0.8B-Q8_0.llamafile",
        bytes: 1_229_603_934,
        sha256: "d97ed2e8729437dd3d044405ba5035f352d253a0987f19e610eb538b0951a805",
    },
    Model {
        id: "bonsai-1.7b",
        label: "Bonsai 1.7B · 292 MB · compact",
        filename: "Bonsai-1.7B.llamafile",
        bytes: 292_242_025,
        sha256: "5a05fc2c47ecf2bc2ca44b87477f0e454076a90e03e0e38fdf12a290a81a924a",
    },
    Model {
        id: "qwen-2b",
        label: "Qwen3.5 2B · 2.9 GB · higher quality",
        filename: "Qwen3.5-2B-Q8_0.llamafile",
        bytes: 2_893_825_114,
        sha256: "e4ac37318fffd222d802373a5e0c2ec7f78aa3af3744f01eec75a3750e130386",
    },
];

pub fn select_model(value: &str) -> Option<&'static Model> {
    let choice = if value.is_empty() { "1" } else { value };
    if let Ok(index) = choice.parse::<usize>() {
        return index
            .checked_sub(1)
            .and_then(|index| MODEL_CATALOG.get(index));
    }
    MODEL_CATALOG.iter().find(|model| model.id == choice)
}

pub fn data_dir() -> Result<PathBuf> {
    let base = if let Some(value) = std::env::var_os("XDG_DATA_HOME") {
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err("XDG_DATA_HOME must be absolute".into());
        }
        path
    } else {
        PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share")
    };
    Ok(base.join("commit-ai/models"))
}

fn verify_model(path: &Path, model: &Model) -> Result<bool> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || metadata.len() != model.bytes {
        return Ok(false);
    }
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let actual: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(actual == model.sha256)
}

pub fn download_model(model: &Model) -> Result<PathBuf> {
    download_with(model, &data_dir()?, Path::new("curl"))
}

fn download_with(model: &Model, directory: &Path, curl: &Path) -> Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let destination = directory.join(model.filename);
    if verify_model(&destination, model)? {
        println!("Using verified model: {}", destination.display());
        return Ok(destination);
    }
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temporary = directory.join(format!(
        ".{}.{}.{nonce}.part",
        model.filename,
        std::process::id()
    ));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| -> Result<()> {
        let url = format!(
            "https://huggingface.co/mozilla-ai/llamafile_0.10/resolve/{MODEL_REVISION}/{}",
            model.filename
        );
        println!("Downloading {}", model.label);
        let status = Command::new(curl)
            .args([
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-redirs",
                "5",
                "--connect-timeout",
                "15",
                "--max-time",
                "1800",
                "--speed-time",
                "30",
                "--speed-limit",
                "1024",
                "--max-filesize",
                &model.bytes.to_string(),
                "--progress-bar",
                "--output",
                temporary.to_str().ok_or("model path is not valid UTF-8")?,
                &url,
            ])
            .status()?;
        if !status.success() {
            return Err("model download failed".into());
        }
        if !verify_model(&temporary, model)? {
            return Err("downloaded model failed size or SHA-256 verification".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o700))?;
        }
        fs::rename(&temporary, &destination)?;
        Ok(())
    })();
    if let Err(error) = result {
        if let Err(cleanup) = fs::remove_file(&temporary) {
            return Err(format!("{error}; could not remove partial download: {cleanup}").into());
        }
        return Err(error);
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::{Model, download_with, verify_model};
    use std::fs;
    use std::path::Path;

    #[test]
    fn verifies_download_and_rejects_corrupt_cached_file() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "commit-ai-model-test-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        let curl = directory.join("curl");
        fs::write(&curl, "#!/bin/sh\nwhile [ \"$1\" != '--output' ]; do shift; done\nshift\nprintf hello > \"$1\"\n").unwrap();
        let status = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&curl)
            .status()
            .unwrap();
        assert!(status.success());
        let model = Model {
            id: "fixture",
            label: "fixture",
            filename: "fixture.llamafile",
            bytes: 5,
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        };
        let file = download_with(&model, &directory, &curl).unwrap();
        assert!(verify_model(&file, &model).unwrap());
        fs::write(&file, "wrong").unwrap();
        assert!(!verify_model(&file, &model).unwrap());
        let file = download_with(&model, &directory, &curl).unwrap();
        assert!(verify_model(&file, &model).unwrap());
        assert!(Path::new(&file).exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rejects_bad_download_without_installing_model() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "commit-ai-model-bad-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        let curl = directory.join("curl");
        fs::write(&curl, "#!/bin/sh\nwhile [ \"$1\" != '--output' ]; do shift; done\nshift\nprintf wrong > \"$1\"\n").unwrap();
        let status = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&curl)
            .status()
            .unwrap();
        assert!(status.success());
        let model = Model {
            id: "fixture",
            label: "fixture",
            filename: "fixture.llamafile",
            bytes: 5,
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        };
        assert!(download_with(&model, &directory, &curl).is_err());
        assert!(!directory.join(model.filename).exists());
        assert!(!fs::read_dir(&directory).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".part")
        }));
        fs::remove_dir_all(directory).unwrap();
    }
}
