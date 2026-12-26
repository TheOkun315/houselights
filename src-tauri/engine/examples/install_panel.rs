//! Runs the in-app panel install from Terminal, to see its errors: cargo run --example install_panel -- <device> <board>
struct Stderr;
impl log::Log for Stderr {
    fn enabled(&self, _: &log::Metadata) -> bool { true }
    fn log(&self, r: &log::Record) { eprintln!("[{}] {}", r.level(), r.args()); }
    fn flush(&self) {}
}

fn main() {
    log::set_logger(&Stderr).unwrap();
    log::set_max_level(log::LevelFilter::Debug);
    let args: Vec<String> = std::env::args().collect();
    let (device, board) = (&args[1], &args[2]);
    let program = houselights_engine::install::Program::for_board(board).expect("unknown board");
    let result = houselights_engine::install::install(device, program, &mut |p| eprint!("\r{p}%  "));
    eprintln!();
    println!("{result:?}");
}
