//! Links the extension the way Python loads it: on macOS its symbols come from the interpreter.

fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
