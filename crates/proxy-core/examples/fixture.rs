fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [name] = args.as_slice() {
        if let Some(config) = proxy_core::fixture(name, 10809, 10808) {
            println!("{config}");
            return;
        }
    }
    eprintln!("expected one M0 fixture name");
    std::process::exit(2);
}
