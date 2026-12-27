fn main() {
    use plato_runtime_kernel::*;

    let mut baton = Baton::new("watchdog", "/rooms/engine_room");
    baton.set_data("coolant_threshold", "95");
    baton.advance_to("/rooms/wheelhouse");

    let spec = "## 🛑 Constraints\n* output must contain OK";
    let result = validate_payload("Status: OK", &extract_assertions(spec));
    assert!(result.passed);
}
