#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
fn main() {
    #[cfg(unix)]
    if let Some(result) =
        rela::platform::unix::helper_entry(&std::env::args_os().skip(1).collect::<Vec<_>>())
    {
        if let Err(error) = result {
            eprintln!("{}", error.message);
            std::process::exit(1);
        }
        return;
    }
    #[cfg(windows)]
    if let Some(result) =
        rela::platform::windows::helper_entry(&std::env::args_os().skip(1).collect::<Vec<_>>())
    {
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }
    rela::run();
}
