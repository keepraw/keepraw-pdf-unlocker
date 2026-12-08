use clap::Parser;
use keepraw_pdf_unlocker::{default_output_path, unlock_pdf};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "keepraw-pdf-unlocker")]
#[command(about = "解除 PDF 所有者密码限制；有打开密码时需要提供正确密码")]
struct Args {
    /// 输入 PDF，可一次传入多个
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// 输出 PDF；只能和单个输入一起使用
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// 批量输出目录；默认写到输入文件所在目录
    #[arg(short = 'd', long)]
    output_dir: Option<PathBuf>,

    /// 打开密码或所有者密码；空打开密码的限制文件可直接处理
    #[arg(short, long)]
    password: Option<String>,

    /// 覆盖已存在的输出文件
    #[arg(short, long)]
    force: bool,
}

fn main() {
    let args = Args::parse();

    if args.output.is_some() && args.inputs.len() != 1 {
        eprintln!("--output 只能和单个输入文件一起使用");
        std::process::exit(2);
    }

    let mut failed = 0usize;
    for input in &args.inputs {
        let output = args
            .output
            .clone()
            .unwrap_or_else(|| default_output_path(input, args.output_dir.as_deref()));

        match unlock_pdf(input, &output, args.password.as_deref(), args.force) {
            Ok(()) => println!("成功：{} -> {}", input.display(), output.display()),
            Err(err) => {
                failed += 1;
                eprintln!("失败：{}: {err}", input.display());
            }
        }
    }

    if failed > 0 {
        std::process::exit(1);
    }
}
