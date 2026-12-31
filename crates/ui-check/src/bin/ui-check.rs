use std::io::{self, Write};
use std::process::ExitCode;

fn run(
    mut args: impl Iterator<Item = String>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> ExitCode {
    let Some(path) = args.next() else {
        let _ = writeln!(err, "usage: ui-check <image.png>");
        return ExitCode::from(2);
    };
    let image = match pudduscroll_ui_check::Image::load_png(std::path::Path::new(&path)) {
        Ok(image) => image,
        Err(error) => {
            let _ = writeln!(err, "{error}");
            return ExitCode::from(2);
        }
    };
    let report = pudduscroll_ui_check::standard().run(&image);
    for finding in &report.findings {
        let _ = writeln!(
            out,
            "{}: {} ({}x{} at {},{})",
            finding.check,
            finding.message,
            finding.bounds.w,
            finding.bounds.h,
            finding.bounds.x,
            finding.bounds.y
        );
    }
    let _ = writeln!(
        out,
        "{} items, {} findings",
        report.items,
        report.findings.len()
    );
    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    run(std::env::args().skip(1), &mut stdout, &mut stderr)
}
