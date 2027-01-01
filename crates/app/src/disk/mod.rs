use std::io;
use std::path::{Path, PathBuf};

#[cfg(target_arch = "wasm32")]
mod indexed_db;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::read(path.as_ref())
    }
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    let bytes = read(path)?;
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, bytes)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::write(path.as_ref(), bytes.as_ref())
    }
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::create_dir_all(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::create_dir_all(path.as_ref());
        Ok(())
    }
}

pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::remove_file(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::remove_file(path.as_ref())
    }
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::rename(from, to)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::rename(from.as_ref(), to.as_ref())
    }
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::remove_dir_all(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::remove_dir_all(path.as_ref())
    }
}

pub fn exists(path: impl AsRef<Path>) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        path.as_ref().exists()
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::exists(path.as_ref())
    }
}

pub fn list(path: impl AsRef<Path>) -> io::Result<Vec<PathBuf>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(path)? {
            paths.push(entry?.path());
        }
        Ok(paths)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::list(path.as_ref())
    }
}

pub fn sync() {
    #[cfg(target_arch = "wasm32")]
    wasm::sync();
}

pub fn take_error() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm::take_error()
    }
}

#[cfg(target_arch = "wasm32")]
pub async fn hydrate() -> Result<(), String> {
    wasm::hydrate().await
}

#[cfg(target_arch = "wasm32")]
pub fn note_error(error: String) {
    wasm::note_error(error);
}
