use emd_core::{build_export_model, export_pptx, parse_history_json};
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process;

fn print_err_exit(msg: &str) -> ! {
    eprintln!("{msg}");
    process::exit(1);
}

fn main() {
    let mut output_path: Option<PathBuf> = None;
    let mut input_path: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        match s.as_ref() {
            "-o" | "--output" => {
                output_path = Some(PathBuf::from(
                    args.next()
                        .unwrap_or_else(|| print_err_exit("--output requires a path")),
                ));
            }
            "-i" | "--input" => {
                input_path = Some(PathBuf::from(
                    args.next()
                        .unwrap_or_else(|| print_err_exit("--input requires a path")),
                ));
            }
            _ => {
                print_err_exit(&format!("Unknown argument: {s}"));
            }
        }
    }

    let out = output_path.unwrap_or_else(|| print_err_exit("--output <path> is required"));
    let json_input = match input_path {
        Some(p) => fs::read_to_string(&p)
            .unwrap_or_else(|e| print_err_exit(&format!("Failed reading {}: {e}", p.display()))),
        None => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .unwrap_or_else(|e| print_err_exit(&format!("Failed reading stdin: {e}")));
            buf
        }
    };

    let history = parse_history_json(&json_input)
        .unwrap_or_else(|e| print_err_exit(&format!("Invalid events/history JSON: {e}")));
    let log = history.active_log();
    let state = log.current_state();
    let model = build_export_model(state);
    let width_px = model.total_w.max(640);
    let height_px = model.total_h.max(360);
    let bytes = export_pptx(&model);

    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| print_err_exit(&format!("Failed creating dir: {e}")));
    }
    fs::write(&out, &bytes)
        .unwrap_or_else(|e| print_err_exit(&format!("Failed writing {}: {e}", out.display())));

    let abs_out = fs::canonicalize(&out).unwrap_or(out);
    let out_json = serde_json::json!({
        "ok": true,
        "outputPath": abs_out.to_string_lossy(),
        "bytes": bytes.len(),
        "widthPx": width_px,
        "heightPx": height_px,
    });
    println!("{out_json}");
}
