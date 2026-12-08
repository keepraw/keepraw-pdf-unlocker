use qpdf::{QPdf, QPdfError, QPdfErrorCode};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum UnlockError {
    #[error("输入文件不存在：{0}")]
    InputMissing(PathBuf),
    #[error("输出文件已存在：{0}")]
    OutputExists(PathBuf),
    #[error("输入和输出不能是同一个文件")]
    SamePath,
    #[error("这个 PDF 没有加密，无需处理")]
    NotEncrypted,
    #[error("密码不正确；如果文件有打开密码，需要提供正确的打开密码或所有者密码")]
    InvalidPassword,
    #[error("PDF 文件损坏或格式不受支持：{0}")]
    DamagedPdf(String),
    #[error("QPDF 处理失败：{0}")]
    Qpdf(String),
    #[error("文件写入失败：{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub fn default_output_path(input: &Path, output_dir: Option<&Path>) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_string());
    let dir = output_dir
        .map(Path::to_path_buf)
        .or_else(|| input.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    dir.join(format!("{stem}.unlocked.pdf"))
}

pub fn unlock_pdf(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    password: Option<&str>,
    overwrite: bool,
) -> Result<(), UnlockError> {
    let input = input.as_ref();
    let output = output.as_ref();

    if !input.is_file() {
        return Err(UnlockError::InputMissing(input.to_path_buf()));
    }
    if paths_equal(input, output) {
        return Err(UnlockError::SamePath);
    }
    if output.exists() && !overwrite {
        return Err(UnlockError::OutputExists(output.to_path_buf()));
    }

    let password = password.filter(|p| !p.is_empty());
    // 批量处理时同一个密码会用于所有文件；密码不匹配时再按空打开密码试一次
    let pdf = match password {
        Some(password) => QPdf::read_encrypted(input, password).or_else(|err| {
            if err.error_code() == QPdfErrorCode::InvalidPassword {
                QPdf::read(input)
            } else {
                Err(err)
            }
        }),
        None => QPdf::read(input),
    }
    .map_err(map_qpdf_error)?;

    if !pdf.is_encrypted() {
        return Err(UnlockError::NotEncrypted);
    }

    let temp_output = temporary_output_path(output);
    let mut writer = pdf.writer();
    writer.preserve_encryption(false);
    if let Err(err) = writer.write(&temp_output) {
        let _ = fs::remove_file(&temp_output);
        return Err(map_qpdf_error(err));
    }

    // rename 在 Windows 上会原子替换已存在的目标文件
    fs::rename(&temp_output, output).map_err(|source| {
        let _ = fs::remove_file(&temp_output);
        UnlockError::Io {
            path: output.to_path_buf(),
            source,
        }
    })
}

fn map_qpdf_error(err: QPdfError) -> UnlockError {
    match err.error_code() {
        QPdfErrorCode::InvalidPassword => UnlockError::InvalidPassword,
        QPdfErrorCode::DamagedPdf | QPdfErrorCode::Unsupported => {
            UnlockError::DamagedPdf(err.description().unwrap_or_default().to_string())
        }
        _ => UnlockError::Qpdf(err.to_string()),
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn temporary_output_path(output: &Path) -> PathBuf {
    let mut name = output
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output.pdf".to_string());
    name.push_str(&format!(".{}.tmp", std::process::id()));
    output.with_file_name(name)
}
